use alloc::vec::Vec;

use crate::inode;
use crate::{
    BLOCK_SIZE, BlockDevice, DIRECT_BLOCKS, DirEntry, ENTRIES_PER_BLOCK, FsError, Inode, InodeKind,
    MAGIC, Superblock,
};

pub struct FileSystem<D: BlockDevice> {
    dev: D,
    sb: Superblock,
}

impl<D: BlockDevice> FileSystem<D> {
    pub fn mount(mut dev: D) -> Result<FileSystem<D>, FsError> {
        let mut buffer = [0; BLOCK_SIZE];
        dev.read_block(0, &mut buffer)?;
        let sb = Superblock::from_bytes(&buffer);

        if sb.magic != MAGIC {
            return Err(FsError::NotFormatted);
        }
        if sb.total_blocks > dev.block_count() {
            return Err(FsError::Corrupted);
        }
        if Superblock::new(sb.total_blocks) != Ok(sb) {
            return Err(FsError::Corrupted);
        }

        let root = inode::read_inode(&mut dev, &sb, sb.root_inode)?;
        if root.kind != InodeKind::Dir {
            return Err(FsError::Corrupted);
        }

        Ok(FileSystem { dev, sb })
    }

    pub fn superblock(&self) -> &Superblock {
        &self.sb
    }

    pub fn unmount(self) -> D {
        self.dev
    }

    pub fn read_inode(&mut self, number: u32) -> Result<Inode, FsError> {
        inode::read_inode(&mut self.dev, &self.sb, number)
    }

    pub fn read_dir(&mut self, number: u32) -> Result<Vec<DirEntry>, FsError> {
        let dir = self.read_inode(number)?;
        if dir.kind != InodeKind::Dir {
            return Err(FsError::NotADirectory);
        }
        let count = dir.block_count as usize;
        if count > DIRECT_BLOCKS {
            return Err(FsError::Corrupted);
        }

        let mut entries = Vec::new();
        let mut buffer = [0; BLOCK_SIZE];
        for block in &dir.direct[..count] {
            if *block < self.sb.data_start || *block >= self.sb.total_blocks {
                return Err(FsError::Corrupted);
            }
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
    use crate::{MemDisk, ROOT_INODE, VERSION, format};

    fn root_entries() -> Vec<DirEntry> {
        vec![
            DirEntry::new(ROOT_INODE, ".").unwrap(),
            DirEntry::new(ROOT_INODE, "..").unwrap(),
        ]
    }

    fn disk_with_inode(number: u32, inode: Inode) -> MemDisk {
        let mut disk = formatted_disk();
        let sb = Superblock::new(512).unwrap();
        inode::write_inode(&mut disk, &sb, number, &inode).unwrap();
        disk
    }

    #[test]
    fn format_mount_root_is_empty() {
        let mut disk = MemDisk::new(8192);
        format(&mut disk).unwrap();
        let mut fs = FileSystem::mount(disk).unwrap();
        assert_eq!(fs.read_dir(ROOT_INODE), Ok(root_entries()));
    }

    #[test]
    fn data_survives_remount() {
        let mut disk = MemDisk::new(8192);
        format(&mut disk).unwrap();
        let fs = FileSystem::mount(disk).unwrap();
        let sb = *fs.superblock();
        let disk = fs.unmount();

        let mut fs = FileSystem::mount(disk).unwrap();
        assert_eq!(*fs.superblock(), sb);
        assert_eq!(fs.read_dir(ROOT_INODE), Ok(root_entries()));
    }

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

    fn formatted_disk() -> MemDisk {
        let mut disk = MemDisk::new(512);
        format(&mut disk).unwrap();
        disk
    }

    fn mount_error(disk: MemDisk) -> FsError {
        match FileSystem::mount(disk) {
            Ok(_) => panic!("mount should fail"),
            Err(error) => error,
        }
    }

    fn change_superblock(disk: &mut MemDisk, change: fn(&mut Superblock)) {
        let mut buffer = [0; BLOCK_SIZE];
        disk.read_block(0, &mut buffer).unwrap();
        let mut sb = Superblock::from_bytes(&buffer);
        change(&mut sb);
        disk.write_block(0, &sb.to_bytes()).unwrap();
    }

    #[test]
    fn mount_after_format() {
        let mut fs = FileSystem::mount(formatted_disk()).unwrap();
        assert_eq!(*fs.superblock(), Superblock::new(512).unwrap());

        let root = fs.read_inode(fs.superblock().root_inode).unwrap();
        assert_eq!(root.kind, InodeKind::Dir);
    }

    #[test]
    fn empty_disk_is_not_formatted() {
        assert_eq!(mount_error(MemDisk::new(512)), FsError::NotFormatted);
    }

    #[test]
    fn garbage_disk_is_not_formatted() {
        let mut disk = MemDisk::new(512);
        disk.write_block(0, &[0xFF; BLOCK_SIZE]).unwrap();
        assert_eq!(mount_error(disk), FsError::NotFormatted);
    }

    #[test]
    fn magic_with_garbage_is_corrupted() {
        let mut block = [0xFF; BLOCK_SIZE];
        block[0..8].copy_from_slice(&MAGIC);
        let mut disk = MemDisk::new(512);
        disk.write_block(0, &block).unwrap();
        assert_eq!(mount_error(disk), FsError::Corrupted);
    }

    #[test]
    fn wrong_version() {
        let mut disk = formatted_disk();
        change_superblock(&mut disk, |sb| sb.version = VERSION + 1);
        assert_eq!(mount_error(disk), FsError::Corrupted);
    }

    #[test]
    fn wrong_block_size() {
        let mut disk = formatted_disk();
        change_superblock(&mut disk, |sb| sb.block_size = 1024);
        assert_eq!(mount_error(disk), FsError::Corrupted);
    }

    #[test]
    fn inconsistent_layout() {
        let mut disk = formatted_disk();
        change_superblock(&mut disk, |sb| sb.data_start += 1);
        assert_eq!(mount_error(disk), FsError::Corrupted);

        let mut disk = formatted_disk();
        change_superblock(&mut disk, |sb| sb.inode_count = 1000);
        assert_eq!(mount_error(disk), FsError::Corrupted);
    }

    #[test]
    fn filesystem_larger_than_disk() {
        let mut disk = MemDisk::new(512);
        let sb = Superblock::new(8192).unwrap();
        disk.write_block(0, &sb.to_bytes()).unwrap();
        assert_eq!(mount_error(disk), FsError::Corrupted);
    }

    #[test]
    fn root_must_be_directory() {
        let mut disk = formatted_disk();
        let sb = Superblock::new(512).unwrap();
        inode::write_inode(&mut disk, &sb, sb.root_inode, &Inode::empty()).unwrap();
        assert_eq!(mount_error(disk), FsError::Corrupted);
    }

    #[test]
    fn disk_error_is_reported() {
        assert_eq!(mount_error(MemDisk::new(0)), FsError::Disk);
    }
}
