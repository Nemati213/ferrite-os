use crate::{
    BLOCK_SIZE, BlockDevice, DIR_ENTRY_SIZE, DirEntry, FsError, Inode, InodeKind, Superblock,
    write_inode,
};

pub fn format<D: BlockDevice>(dev: &mut D) -> Result<Superblock, FsError> {
    let sb = Superblock::new(dev.block_count())?;

    let zero = [0; BLOCK_SIZE];
    for block in 0..sb.data_start {
        dev.write_block(block, &zero)?;
    }

    let block_bitmap = sb.block_bitmap();
    for block in 0..sb.data_start {
        block_bitmap.mark_used(dev, block)?;
    }

    sb.inode_bitmap().mark_used(dev, sb.root_inode)?;
    let root_block = block_bitmap.allocate(dev)?;

    let dot = DirEntry::new(sb.root_inode, ".")?;
    let dot_dot = DirEntry::new(sb.root_inode, "..")?;
    let mut buffer = [0; BLOCK_SIZE];
    buffer[0..DIR_ENTRY_SIZE].copy_from_slice(&dot.to_bytes());
    buffer[DIR_ENTRY_SIZE..2 * DIR_ENTRY_SIZE].copy_from_slice(&dot_dot.to_bytes());
    dev.write_block(root_block, &buffer)?;

    let mut root = Inode::empty();
    root.kind = InodeKind::Dir;
    root.size = 2 * DIR_ENTRY_SIZE as u32;
    root.block_count = 1;
    root.direct[0] = root_block;
    write_inode(dev, &sb, sb.root_inode, &root)?;

    dev.write_block(0, &sb.to_bytes())?;
    Ok(sb)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MAGIC, MemDisk, read_inode};

    fn entry_at(block: &[u8; BLOCK_SIZE], slot: usize) -> DirEntry {
        let start = slot * DIR_ENTRY_SIZE;
        let mut raw = [0; DIR_ENTRY_SIZE];
        raw.copy_from_slice(&block[start..start + DIR_ENTRY_SIZE]);
        DirEntry::from_bytes(&raw).unwrap()
    }

    #[test]
    fn superblock_is_written() {
        let mut disk = MemDisk::new(8192);
        let sb = format(&mut disk).unwrap();
        assert_eq!(sb, Superblock::new(8192).unwrap());

        let mut block = [0; BLOCK_SIZE];
        disk.read_block(0, &mut block).unwrap();
        assert_eq!(&block[0..8], &MAGIC);
        assert_eq!(Superblock::from_bytes(&block), sb);
    }

    #[test]
    fn service_blocks_and_root_are_used() {
        let mut disk = MemDisk::new(8192);
        let sb = format(&mut disk).unwrap();
        let blocks = sb.block_bitmap();
        for block in 0..sb.data_start {
            assert_eq!(blocks.is_used(&mut disk, block), Ok(true));
        }
        assert_eq!(blocks.is_used(&mut disk, sb.data_start), Ok(true));
        assert_eq!(blocks.is_used(&mut disk, sb.data_start + 1), Ok(false));
        assert_eq!(blocks.allocate(&mut disk), Ok(sb.data_start + 1));

        let inodes = sb.inode_bitmap();
        assert_eq!(inodes.is_used(&mut disk, 0), Ok(true));
        assert_eq!(inodes.allocate(&mut disk), Ok(1));
    }

    #[test]
    fn root_directory() {
        let mut disk = MemDisk::new(8192);
        let sb = format(&mut disk).unwrap();

        let root = read_inode(&mut disk, &sb, sb.root_inode).unwrap();
        assert_eq!(root.kind, InodeKind::Dir);
        assert_eq!(root.size, 64);
        assert_eq!(root.block_count, 1);
        assert_eq!(root.direct[0], sb.data_start);
        assert_eq!(root.direct[1], 0);

        let mut block = [0; BLOCK_SIZE];
        disk.read_block(root.direct[0], &mut block).unwrap();
        assert_eq!(entry_at(&block, 0), DirEntry::new(0, ".").unwrap());
        assert_eq!(entry_at(&block, 1), DirEntry::new(0, "..").unwrap());
        assert!(entry_at(&block, 2).is_free());
        assert!(entry_at(&block, 15).is_free());
    }

    #[test]
    fn old_data_is_cleared() {
        let mut disk = MemDisk::new(512);
        for block in 0..512 {
            disk.write_block(block, &[0xFF; BLOCK_SIZE]).unwrap();
        }
        let sb = format(&mut disk).unwrap();

        assert_eq!(read_inode(&mut disk, &sb, 5), Ok(Inode::empty()));
        assert_eq!(sb.inode_bitmap().is_used(&mut disk, 5), Ok(false));
        assert_eq!(sb.block_bitmap().is_used(&mut disk, 100), Ok(false));

        let root = read_inode(&mut disk, &sb, sb.root_inode).unwrap();
        let mut block = [0; BLOCK_SIZE];
        disk.read_block(root.direct[0], &mut block).unwrap();
        assert!(entry_at(&block, 2).is_free());
    }

    #[test]
    fn too_small_disk() {
        let mut disk = MemDisk::new(16);
        assert_eq!(format(&mut disk), Err(FsError::NoSpace));
    }
}
