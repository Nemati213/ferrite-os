use crate::inode;
use crate::{BLOCK_SIZE, BlockDevice, DIRECT_BLOCKS, FsError, Inode, InodeKind, MAGIC, Superblock};

mod directory;
mod file;
mod ops;
mod path;
#[cfg(test)]
mod testing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stat {
    pub inode: u32,
    pub kind: InodeKind,
    pub size: u32,
    pub block_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    pub total_blocks: u32,
    pub used_blocks: u32,
    pub total_inodes: u32,
    pub used_inodes: u32,
}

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

        let mut fs = FileSystem { dev, sb };
        let root = fs.read_inode(sb.root_inode)?;
        if root.kind != InodeKind::Dir {
            return Err(FsError::Corrupted);
        }
        Ok(fs)
    }

    pub fn superblock(&self) -> &Superblock {
        &self.sb
    }

    pub fn unmount(self) -> D {
        self.dev
    }

    pub fn usage(&mut self) -> Result<Usage, FsError> {
        let used_blocks = self.sb.block_bitmap().count_used(&mut self.dev)?;
        let used_inodes = self.sb.inode_bitmap().count_used(&mut self.dev)?;
        Ok(Usage {
            total_blocks: self.sb.total_blocks,
            used_blocks,
            total_inodes: self.sb.inode_count,
            used_inodes,
        })
    }

    pub fn read_inode(&mut self, number: u32) -> Result<Inode, FsError> {
        let inode = inode::read_inode(&mut self.dev, &self.sb, number)?;
        self.check_inode(&inode)?;
        Ok(inode)
    }

    pub fn write_inode(&mut self, number: u32, inode: &Inode) -> Result<(), FsError> {
        inode::write_inode(&mut self.dev, &self.sb, number, inode)
    }

    pub fn allocate_inode(&mut self, kind: InodeKind) -> Result<u32, FsError> {
        let number = self.sb.inode_bitmap().allocate(&mut self.dev)?;
        let old = inode::read_inode(&mut self.dev, &self.sb, number)?;
        if old.kind != InodeKind::Free {
            return Err(FsError::Corrupted);
        }
        let mut inode = Inode::empty();
        inode.kind = kind;
        self.write_inode(number, &inode)?;
        Ok(number)
    }

    pub fn free_inode(&mut self, number: u32) -> Result<(), FsError> {
        self.write_inode(number, &Inode::empty())?;
        self.sb.inode_bitmap().free(&mut self.dev, number)
    }

    pub fn allocate_block(&mut self) -> Result<u32, FsError> {
        let block = self.sb.block_bitmap().allocate(&mut self.dev)?;
        if !self.is_data_block(block) {
            return Err(FsError::Corrupted);
        }
        self.dev.write_block(block, &[0; BLOCK_SIZE])?;
        Ok(block)
    }

    pub fn free_block(&mut self, block: u32) -> Result<(), FsError> {
        if !self.is_data_block(block) {
            return Err(FsError::Corrupted);
        }
        self.sb.block_bitmap().free(&mut self.dev, block)
    }

    fn is_data_block(&self, block: u32) -> bool {
        block >= self.sb.data_start && block < self.sb.total_blocks
    }

    fn check_inode(&self, inode: &Inode) -> Result<(), FsError> {
        let count = inode.block_count as usize;
        if count > DIRECT_BLOCKS {
            return Err(FsError::Corrupted);
        }
        if inode.size > inode.block_count * BLOCK_SIZE as u32 {
            return Err(FsError::Corrupted);
        }
        for block in &inode.direct[..count] {
            if !self.is_data_block(*block) {
                return Err(FsError::Corrupted);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
    use crate::{MemDisk, ROOT_INODE, VERSION, format};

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

    fn usage_of(fs: &mut FileSystem<MemDisk>) -> (u32, u32) {
        let usage = fs.usage().unwrap();
        (usage.used_blocks, usage.used_inodes)
    }

    #[test]
    fn usage_after_format() {
        let mut fs = mounted();
        let expected = Usage {
            total_blocks: 512,
            used_blocks: 6,
            total_inodes: 16,
            used_inodes: 1,
        };
        assert_eq!(fs.usage(), Ok(expected));
    }

    #[test]
    fn usage_follows_operations() {
        let mut fs = mounted();
        let dir = fs.mkdir(ROOT_INODE, "/docs").unwrap();
        assert_eq!(usage_of(&mut fs), (7, 2));
        let file = fs.create_file(dir, "notes").unwrap();
        fs.write_file(file, &[1; 600]).unwrap();
        assert_eq!(usage_of(&mut fs), (9, 3));

        let mut fs = remount(fs);
        assert_eq!(usage_of(&mut fs), (9, 3));

        fs.remove_file(ROOT_INODE, "/docs/notes").unwrap();
        fs.remove_dir(ROOT_INODE, "/docs").unwrap();
        assert_eq!(usage_of(&mut fs), (6, 1));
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

    #[test]
    fn written_inode_survives_remount() {
        let mut fs = mounted();
        fs.write_inode(3, &sample_file()).unwrap();
        let mut fs = FileSystem::mount(fs.unmount()).unwrap();
        assert_eq!(fs.read_inode(3), Ok(sample_file()));
        assert_eq!(fs.read_inode(4), Ok(Inode::empty()));
    }

    #[test]
    fn corrupted_inodes_are_rejected() {
        let mut fs = mounted();

        let mut file = sample_file();
        file.block_count = 13;
        fs.write_inode(1, &file).unwrap();
        assert_eq!(fs.read_inode(1), Err(FsError::Corrupted));

        let mut file = sample_file();
        file.direct[0] = 4;
        fs.write_inode(1, &file).unwrap();
        assert_eq!(fs.read_inode(1), Err(FsError::Corrupted));

        file.direct[0] = 512;
        fs.write_inode(1, &file).unwrap();
        assert_eq!(fs.read_inode(1), Err(FsError::Corrupted));

        let mut file = sample_file();
        file.size = 513;
        fs.write_inode(1, &file).unwrap();
        assert_eq!(fs.read_inode(1), Err(FsError::Corrupted));

        file.size = 512;
        fs.write_inode(1, &file).unwrap();
        assert_eq!(fs.read_inode(1), Ok(file));
    }

    #[test]
    fn allocate_and_free_inodes() {
        let mut fs = mounted();
        assert_eq!(fs.allocate_inode(InodeKind::File), Ok(1));
        assert_eq!(fs.allocate_inode(InodeKind::Dir), Ok(2));
        assert_eq!(fs.read_inode(2).unwrap().kind, InodeKind::Dir);

        fs.free_inode(1).unwrap();
        assert_eq!(fs.read_inode(1), Ok(Inode::empty()));
        assert_eq!(fs.allocate_inode(InodeKind::File), Ok(1));
        assert_eq!(fs.allocate_inode(InodeKind::File), Ok(3));
    }

    #[test]
    fn inodes_run_out() {
        let mut fs = mounted();
        for expected in 1..16 {
            assert_eq!(fs.allocate_inode(InodeKind::File), Ok(expected));
        }
        assert_eq!(fs.allocate_inode(InodeKind::File), Err(FsError::NoSpace));
    }

    #[test]
    fn allocated_block_is_zeroed() {
        let mut disk = formatted_disk();
        disk.write_block(6, &[0xFF; BLOCK_SIZE]).unwrap();
        let mut fs = FileSystem::mount(disk).unwrap();
        assert_eq!(fs.allocate_block(), Ok(6));

        let mut disk = fs.unmount();
        let mut buffer = [0xAA; BLOCK_SIZE];
        disk.read_block(6, &mut buffer).unwrap();
        assert_eq!(buffer, [0; BLOCK_SIZE]);
    }

    #[test]
    fn freed_block_is_reused() {
        let mut fs = mounted();
        assert_eq!(fs.allocate_block(), Ok(6));
        assert_eq!(fs.allocate_block(), Ok(7));
        fs.free_block(6).unwrap();
        assert_eq!(fs.allocate_block(), Ok(6));
        assert_eq!(fs.allocate_block(), Ok(8));
    }

    #[test]
    fn service_blocks_cannot_be_freed() {
        let mut fs = mounted();
        assert_eq!(fs.free_block(0), Err(FsError::Corrupted));
        assert_eq!(fs.free_block(4), Err(FsError::Corrupted));
        assert_eq!(fs.free_block(512), Err(FsError::Corrupted));
    }

    #[test]
    fn broken_bitmaps_do_not_overwrite_used_space() {
        let mut disk = formatted_disk();
        disk.write_block(1, &[0; BLOCK_SIZE]).unwrap();
        disk.write_block(2, &[0; BLOCK_SIZE]).unwrap();
        let mut fs = FileSystem::mount(disk).unwrap();

        assert_eq!(fs.allocate_inode(InodeKind::File), Err(FsError::Corrupted));
        assert_eq!(fs.allocate_block(), Err(FsError::Corrupted));
        let mut fs = remount(fs);
        assert_eq!(fs.read_dir(ROOT_INODE), Ok(root_entries()));
    }

    fn exercise(mut fs: FileSystem<MemDisk>) {
        for number in 0..17 {
            let _ = fs.read_inode(number);
            let _ = fs.stat(number);
            let _ = fs.read_file(number);
            let _ = fs.read_dir(number);
            let _ = fs.path_of(number);
        }
        let _ = fs.usage();
        let paths = ["/", "/a", "/a/b", "/a/f", "/g", "/a/b/..", "x"];
        for path in paths {
            let _ = fs.resolve(ROOT_INODE, path);
            let _ = fs.resolve_parent(ROOT_INODE, path);
        }
        let _ = fs.write_file(4, &[2; 1000]);
        let _ = fs.append_file(3, b"more");
        let _ = fs.create_file(ROOT_INODE, "/a/new");
        let _ = fs.mkdir(ROOT_INODE, "/a/b/d");
        let _ = fs.rename(ROOT_INODE, "/g", "/a/b/g");
        let _ = fs.rename(ROOT_INODE, "/a/b", "/b");
        let _ = fs.remove_file(ROOT_INODE, "/a/f");
        let _ = fs.remove_dir(ROOT_INODE, "/b");
        let _ = fs.remove_dir(ROOT_INODE, "/a");
    }

    #[test]
    fn damaged_disk_never_panics() {
        let mut disk = MemDisk::new(256);
        format(&mut disk).unwrap();
        let mut fs = FileSystem::mount(disk).unwrap();
        fs.mkdir(ROOT_INODE, "/a").unwrap();
        fs.mkdir(ROOT_INODE, "/a/b").unwrap();
        fs.create_file(ROOT_INODE, "/a/f").unwrap();
        let g = fs.create_file(ROOT_INODE, "/g").unwrap();
        fs.write_file(g, &[1; 700]).unwrap();
        let base = fs.unmount();

        for block in 1..7 {
            for offset in 0..BLOCK_SIZE {
                for change in 0..3 {
                    let mut disk = base.clone();
                    let mut buffer = [0; BLOCK_SIZE];
                    disk.read_block(block, &mut buffer).unwrap();
                    match change {
                        0 => buffer[offset] ^= 0x01,
                        1 => buffer[offset] ^= 0xFF,
                        _ => buffer[offset] = 0,
                    }
                    disk.write_block(block, &buffer).unwrap();
                    if let Ok(fs) = FileSystem::mount(disk) {
                        exercise(fs);
                    }
                }
            }
        }
    }
}
