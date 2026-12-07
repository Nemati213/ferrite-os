use alloc::vec::Vec;

use super::FileSystem;
use crate::{BLOCK_SIZE, BlockDevice, DirEntry, ENTRIES_PER_BLOCK, FsError, Inode, InodeKind};

impl<D: BlockDevice> FileSystem<D> {
    fn read_dir_inode(&mut self, number: u32) -> Result<Inode, FsError> {
        let dir = self.read_inode(number)?;
        if dir.kind != InodeKind::Dir {
            return Err(FsError::NotADirectory);
        }
        Ok(dir)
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
}
