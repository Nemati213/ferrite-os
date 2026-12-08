use alloc::vec::Vec;

use super::FileSystem;
use crate::{
    BLOCK_SIZE, BlockDevice, DIR_ENTRY_SIZE, DIRECT_BLOCKS, DirEntry, ENTRIES_PER_BLOCK, FsError,
    Inode, InodeKind,
};

impl<D: BlockDevice> FileSystem<D> {
    pub(super) fn read_dir_inode(&mut self, number: u32) -> Result<Inode, FsError> {
        let dir = self.read_inode(number)?;
        if dir.kind != InodeKind::Dir {
            return Err(FsError::NotADirectory);
        }
        Ok(dir)
    }

    pub fn find_entry(&mut self, dir: u32, name: &str) -> Result<u32, FsError> {
        for entry in self.read_dir(dir)? {
            if entry.name() == name {
                return Ok(entry.inode());
            }
        }
        Err(FsError::NotFound)
    }

    pub(super) fn check_new_name(&mut self, dir: u32, name: &str) -> Result<(), FsError> {
        if name == "." || name == ".." {
            return Err(FsError::InvalidName);
        }
        DirEntry::new(0, name)?;
        match self.find_entry(dir, name) {
            Ok(_) => Err(FsError::AlreadyExists),
            Err(FsError::NotFound) => Ok(()),
            Err(error) => Err(error),
        }
    }

    pub fn add_entry(&mut self, number: u32, name: &str, inode: u32) -> Result<(), FsError> {
        self.check_new_name(number, name)?;
        let entry = DirEntry::new(inode, name)?;
        let mut dir = self.read_dir_inode(number)?;

        let count = dir.block_count as usize;
        let blocks = dir.direct;
        let mut buffer = [0; BLOCK_SIZE];
        for block in &blocks[..count] {
            self.dev.read_block(*block, &mut buffer)?;
            for slot in 0..ENTRIES_PER_BLOCK {
                if DirEntry::read_slot(&buffer, slot)?.is_free() {
                    entry.write_slot(&mut buffer, slot);
                    self.dev.write_block(*block, &buffer)?;
                    dir.size += DIR_ENTRY_SIZE as u32;
                    return self.write_inode(number, &dir);
                }
            }
        }

        if count == DIRECT_BLOCKS {
            return Err(FsError::NoSpace);
        }
        let block = self.allocate_block()?;
        let mut buffer = [0; BLOCK_SIZE];
        entry.write_slot(&mut buffer, 0);
        self.dev.write_block(block, &buffer)?;
        dir.direct[count] = block;
        dir.block_count += 1;
        dir.size += DIR_ENTRY_SIZE as u32;
        self.write_inode(number, &dir)
    }

    pub fn remove_entry(&mut self, number: u32, name: &str) -> Result<u32, FsError> {
        if name == "." || name == ".." {
            return Err(FsError::InvalidName);
        }
        let mut dir = self.read_dir_inode(number)?;

        let count = dir.block_count as usize;
        let blocks = dir.direct;
        let mut buffer = [0; BLOCK_SIZE];
        for block in &blocks[..count] {
            self.dev.read_block(*block, &mut buffer)?;
            for slot in 0..ENTRIES_PER_BLOCK {
                let entry = DirEntry::read_slot(&buffer, slot)?;
                if entry.is_free() || entry.name() != name {
                    continue;
                }
                if dir.size < DIR_ENTRY_SIZE as u32 {
                    return Err(FsError::Corrupted);
                }
                DirEntry::free().write_slot(&mut buffer, slot);
                self.dev.write_block(*block, &buffer)?;
                dir.size -= DIR_ENTRY_SIZE as u32;
                self.write_inode(number, &dir)?;
                return Ok(entry.inode());
            }
        }
        Err(FsError::NotFound)
    }

    pub fn read_dir(&mut self, number: u32) -> Result<Vec<DirEntry>, FsError> {
        let dir = self.read_dir_inode(number)?;

        let count = dir.block_count as usize;
        let mut entries = Vec::new();
        let mut buffer = [0; BLOCK_SIZE];
        for block in &dir.direct[..count] {
            self.dev.read_block(*block, &mut buffer)?;
            for slot in 0..ENTRIES_PER_BLOCK {
                let entry = DirEntry::read_slot(&buffer, slot)?;
                if !entry.is_free() {
                    entries.push(entry);
                }
            }
        }
        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ROOT_INODE;
    use crate::filesystem::testing::*;

    #[test]
    fn read_dir_of_file() {
        let mut file = Inode::empty();
        file.kind = InodeKind::File;
        let mut fs = FileSystem::mount(disk_with_inode(1, file)).unwrap();
        assert_eq!(fs.read_dir(1), Err(FsError::NotADirectory));
        assert_eq!(fs.read_dir(2), Err(FsError::NotADirectory));
    }

    #[test]
    fn read_dir_with_bad_pointers() {
        let mut dir = Inode::empty();
        dir.kind = InodeKind::Dir;
        dir.block_count = 1;
        dir.direct[0] = 3;
        let mut fs = FileSystem::mount(disk_with_inode(1, dir)).unwrap();
        assert_eq!(fs.read_dir(1), Err(FsError::Corrupted));

        dir.direct[0] = 512;
        let mut fs = FileSystem::mount(disk_with_inode(1, dir)).unwrap();
        assert_eq!(fs.read_dir(1), Err(FsError::Corrupted));

        dir.block_count = 13;
        let mut fs = FileSystem::mount(disk_with_inode(1, dir)).unwrap();
        assert_eq!(fs.read_dir(1), Err(FsError::Corrupted));
    }

    #[test]
    fn find_entry_in_root() {
        let mut fs = mounted();
        assert_eq!(fs.find_entry(ROOT_INODE, "."), Ok(ROOT_INODE));
        assert_eq!(fs.find_entry(ROOT_INODE, ".."), Ok(ROOT_INODE));
        assert_eq!(fs.find_entry(ROOT_INODE, "notes"), Err(FsError::NotFound));

        let (mut fs, file) = mounted_with_file();
        assert_eq!(fs.find_entry(file, "."), Err(FsError::NotADirectory));
    }

    #[test]
    fn added_entry_survives_remount() {
        let mut fs = mounted();
        fs.add_entry(ROOT_INODE, "notes", 3).unwrap();
        assert_eq!(fs.read_inode(ROOT_INODE).unwrap().size, 96);

        let mut fs = FileSystem::mount(fs.unmount()).unwrap();
        assert_eq!(fs.find_entry(ROOT_INODE, "notes"), Ok(3));
        let mut expected = root_entries();
        expected.push(DirEntry::new(3, "notes").unwrap());
        assert_eq!(fs.read_dir(ROOT_INODE), Ok(expected));
    }

    #[test]
    fn add_entry_errors() {
        let mut fs = mounted();
        fs.add_entry(ROOT_INODE, "notes", 3).unwrap();
        assert_eq!(
            fs.add_entry(ROOT_INODE, "notes", 4),
            Err(FsError::AlreadyExists)
        );
        assert_eq!(fs.add_entry(ROOT_INODE, ".", 4), Err(FsError::InvalidName));
        assert_eq!(fs.add_entry(ROOT_INODE, "..", 4), Err(FsError::InvalidName));
        assert_eq!(fs.add_entry(ROOT_INODE, "", 4), Err(FsError::InvalidName));
        assert_eq!(
            fs.add_entry(ROOT_INODE, "a/b", 4),
            Err(FsError::InvalidName)
        );
        assert_eq!(
            fs.add_entry(ROOT_INODE, &"x".repeat(28), 4),
            Err(FsError::NameTooLong)
        );
        assert_eq!(fs.add_entry(3, "notes", 4), Err(FsError::NotADirectory));
        assert_eq!(fs.read_inode(ROOT_INODE).unwrap().size, 96);
    }

    #[test]
    fn removed_entry_slot_is_reused() {
        let mut fs = mounted();
        fs.add_entry(ROOT_INODE, "a", 3).unwrap();
        fs.add_entry(ROOT_INODE, "b", 4).unwrap();
        assert_eq!(fs.remove_entry(ROOT_INODE, "a"), Ok(3));
        assert_eq!(fs.find_entry(ROOT_INODE, "a"), Err(FsError::NotFound));
        assert_eq!(fs.read_inode(ROOT_INODE).unwrap().size, 96);

        fs.add_entry(ROOT_INODE, "c", 5).unwrap();
        let mut fs = FileSystem::mount(fs.unmount()).unwrap();
        let mut expected = root_entries();
        expected.push(DirEntry::new(5, "c").unwrap());
        expected.push(DirEntry::new(4, "b").unwrap());
        assert_eq!(fs.read_dir(ROOT_INODE), Ok(expected));
    }

    #[test]
    fn remove_entry_errors() {
        let mut fs = mounted();
        assert_eq!(fs.remove_entry(ROOT_INODE, "a"), Err(FsError::NotFound));
        assert_eq!(fs.remove_entry(ROOT_INODE, "."), Err(FsError::InvalidName));
        assert_eq!(fs.remove_entry(ROOT_INODE, ".."), Err(FsError::InvalidName));
        assert_eq!(fs.remove_entry(3, "a"), Err(FsError::NotADirectory));
        assert_eq!(fs.read_dir(ROOT_INODE), Ok(root_entries()));
    }

    #[test]
    fn directory_grows_into_zeroed_block() {
        let mut disk = formatted_disk();
        disk.write_block(6, &[0xFF; BLOCK_SIZE]).unwrap();
        let mut fs = FileSystem::mount(disk).unwrap();

        for i in 0..15 {
            fs.add_entry(ROOT_INODE, &format!("f{}", i), 1).unwrap();
        }
        let root = fs.read_inode(ROOT_INODE).unwrap();
        assert_eq!(root.block_count, 2);
        assert_eq!(root.direct[1], 6);
        assert_eq!(root.size, 17 * 32);
        assert_eq!(fs.read_dir(ROOT_INODE).unwrap().len(), 17);
        assert_eq!(fs.find_entry(ROOT_INODE, "f14"), Ok(1));

        assert_eq!(fs.remove_entry(ROOT_INODE, "f14"), Ok(1));
        let root = fs.read_inode(ROOT_INODE).unwrap();
        assert_eq!(root.block_count, 2);
        assert_eq!(root.size, 16 * 32);
    }

    #[test]
    fn directory_is_full_after_192_entries() {
        let mut fs = mounted();
        for i in 0..190 {
            fs.add_entry(ROOT_INODE, &format!("f{}", i), 1).unwrap();
        }
        assert_eq!(fs.add_entry(ROOT_INODE, "extra", 1), Err(FsError::NoSpace));
        let root = fs.read_inode(ROOT_INODE).unwrap();
        assert_eq!(root.block_count, 12);
        assert_eq!(root.size, 192 * 32);

        fs.remove_entry(ROOT_INODE, "f100").unwrap();
        fs.add_entry(ROOT_INODE, "extra", 1).unwrap();
        assert_eq!(fs.read_inode(ROOT_INODE).unwrap().block_count, 12);
    }
}
