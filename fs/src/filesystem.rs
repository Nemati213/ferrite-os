use crate::inode;
use crate::{BLOCK_SIZE, BlockDevice, FsError, Inode, InodeKind, MAGIC, Superblock};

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

    pub fn read_inode(&mut self, number: u32) -> Result<Inode, FsError> {
        inode::read_inode(&mut self.dev, &self.sb, number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MemDisk, VERSION, format};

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
