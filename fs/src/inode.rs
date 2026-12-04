use crate::bytes::{read_u32, write_u32};
use crate::{BLOCK_SIZE, BlockDevice, FsError, Superblock};

pub const INODE_SIZE: usize = 64;
pub const INODES_PER_BLOCK: u32 = (BLOCK_SIZE / INODE_SIZE) as u32;
pub const DIRECT_BLOCKS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InodeKind {
    Free,
    File,
    Dir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inode {
    pub kind: InodeKind,
    pub size: u32,
    pub block_count: u32,
    pub direct: [u32; DIRECT_BLOCKS],
}

impl Inode {
    pub fn empty() -> Inode {
        Inode {
            kind: InodeKind::Free,
            size: 0,
            block_count: 0,
            direct: [0; DIRECT_BLOCKS],
        }
    }

    pub fn to_bytes(&self) -> [u8; INODE_SIZE] {
        let mut bytes = [0; INODE_SIZE];
        let kind = match self.kind {
            InodeKind::Free => 0,
            InodeKind::File => 1,
            InodeKind::Dir => 2,
        };
        write_u32(&mut bytes, 0, kind);
        write_u32(&mut bytes, 4, self.size);
        write_u32(&mut bytes, 8, self.block_count);
        for (i, pointer) in self.direct.iter().enumerate() {
            write_u32(&mut bytes, 12 + i * 4, *pointer);
        }
        bytes
    }

    pub fn from_bytes(bytes: &[u8; INODE_SIZE]) -> Result<Inode, FsError> {
        let kind = match read_u32(bytes, 0) {
            0 => InodeKind::Free,
            1 => InodeKind::File,
            2 => InodeKind::Dir,
            _ => return Err(FsError::Corrupted),
        };
        let mut direct = [0; DIRECT_BLOCKS];
        for (i, pointer) in direct.iter_mut().enumerate() {
            *pointer = read_u32(bytes, 12 + i * 4);
        }
        Ok(Inode {
            kind,
            size: read_u32(bytes, 4),
            block_count: read_u32(bytes, 8),
            direct,
        })
    }
}

fn inode_location(sb: &Superblock, number: u32) -> Result<(u32, usize), FsError> {
    if number >= sb.inode_count {
        return Err(FsError::Corrupted);
    }
    let block = sb.inode_table_start + number / INODES_PER_BLOCK;
    let offset = (number % INODES_PER_BLOCK) as usize * INODE_SIZE;
    Ok((block, offset))
}

pub fn read_inode<D: BlockDevice>(
    dev: &mut D,
    sb: &Superblock,
    number: u32,
) -> Result<Inode, FsError> {
    let (block, offset) = inode_location(sb, number)?;
    let mut buffer = [0; BLOCK_SIZE];
    dev.read_block(block, &mut buffer)?;
    let mut raw = [0; INODE_SIZE];
    raw.copy_from_slice(&buffer[offset..offset + INODE_SIZE]);
    Inode::from_bytes(&raw)
}

pub fn write_inode<D: BlockDevice>(
    dev: &mut D,
    sb: &Superblock,
    number: u32,
    inode: &Inode,
) -> Result<(), FsError> {
    let (block, offset) = inode_location(sb, number)?;
    let mut buffer = [0; BLOCK_SIZE];
    dev.read_block(block, &mut buffer)?;
    buffer[offset..offset + INODE_SIZE].copy_from_slice(&inode.to_bytes());
    dev.write_block(block, &buffer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MAGIC, MemDisk, VERSION};

    fn sample_superblock() -> Superblock {
        Superblock {
            magic: MAGIC,
            version: VERSION,
            block_size: BLOCK_SIZE as u32,
            total_blocks: 64,
            inode_count: 16,
            inode_bitmap_start: 1,
            inode_bitmap_blocks: 1,
            block_bitmap_start: 2,
            block_bitmap_blocks: 1,
            inode_table_start: 3,
            inode_table_blocks: 2,
            data_start: 5,
            root_inode: 0,
        }
    }

    fn sample_file() -> Inode {
        let mut inode = Inode::empty();
        inode.kind = InodeKind::File;
        inode.size = 700;
        inode.block_count = 2;
        inode.direct[0] = 40;
        inode.direct[1] = 41;
        inode
    }

    #[test]
    fn round_trip() {
        let inode = sample_file();
        assert_eq!(Inode::from_bytes(&inode.to_bytes()), Ok(inode));
        assert_eq!(
            Inode::from_bytes(&Inode::empty().to_bytes()),
            Ok(Inode::empty())
        );
    }

    #[test]
    fn layout_on_disk() {
        let mut inode = sample_file();
        inode.kind = InodeKind::Dir;
        inode.direct[11] = 0x0102_0304;
        let bytes = inode.to_bytes();
        assert_eq!(&bytes[0..4], &[2, 0, 0, 0]);
        assert_eq!(&bytes[4..8], &[0xBC, 0x02, 0, 0]);
        assert_eq!(&bytes[12..16], &[40, 0, 0, 0]);
        assert_eq!(&bytes[56..60], &[4, 3, 2, 1]);
        assert_eq!(&bytes[60..64], &[0, 0, 0, 0]);
    }

    #[test]
    fn unknown_kind_is_corrupted() {
        let mut bytes = [0; INODE_SIZE];
        bytes[0] = 7;
        assert_eq!(Inode::from_bytes(&bytes), Err(FsError::Corrupted));
    }

    #[test]
    fn location() {
        let sb = sample_superblock();
        assert_eq!(inode_location(&sb, 0), Ok((3, 0)));
        assert_eq!(inode_location(&sb, 7), Ok((3, 448)));
        assert_eq!(inode_location(&sb, 8), Ok((4, 0)));
        assert_eq!(inode_location(&sb, 15), Ok((4, 448)));
        assert_eq!(inode_location(&sb, 16), Err(FsError::Corrupted));
    }

    #[test]
    fn write_then_read() {
        let sb = sample_superblock();
        let mut disk = MemDisk::new(sb.total_blocks);

        let first = sample_file();
        let mut second = sample_file();
        second.size = 5;
        let mut third = Inode::empty();
        third.kind = InodeKind::Dir;

        write_inode(&mut disk, &sb, 0, &first).unwrap();
        write_inode(&mut disk, &sb, 1, &second).unwrap();
        write_inode(&mut disk, &sb, 8, &third).unwrap();

        assert_eq!(read_inode(&mut disk, &sb, 0), Ok(first));
        assert_eq!(read_inode(&mut disk, &sb, 1), Ok(second));
        assert_eq!(read_inode(&mut disk, &sb, 8), Ok(third));
        assert_eq!(read_inode(&mut disk, &sb, 2), Ok(Inode::empty()));

        let mut block = [0; BLOCK_SIZE];
        disk.read_block(4, &mut block).unwrap();
        assert_eq!(&block[0..4], &[2, 0, 0, 0]);
    }

    #[test]
    fn out_of_range() {
        let sb = sample_superblock();
        let mut disk = MemDisk::new(sb.total_blocks);
        assert_eq!(read_inode(&mut disk, &sb, 16), Err(FsError::Corrupted));
        assert_eq!(
            write_inode(&mut disk, &sb, 16, &Inode::empty()),
            Err(FsError::Corrupted)
        );
    }
}
