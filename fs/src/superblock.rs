use crate::BLOCK_SIZE;
use crate::bytes::{read_u32, write_u32};

pub const MAGIC: [u8; 8] = *b"FERRITE1";
pub const VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Superblock {
    pub magic: [u8; 8],
    pub version: u32,
    pub block_size: u32,
    pub total_blocks: u32,
    pub inode_count: u32,
    pub inode_bitmap_start: u32,
    pub inode_bitmap_blocks: u32,
    pub block_bitmap_start: u32,
    pub block_bitmap_blocks: u32,
    pub inode_table_start: u32,
    pub inode_table_blocks: u32,
    pub data_start: u32,
    pub root_inode: u32,
}

impl Superblock {
    pub fn to_bytes(&self) -> [u8; BLOCK_SIZE] {
        let mut bytes = [0; BLOCK_SIZE];
        bytes[0..8].copy_from_slice(&self.magic);
        write_u32(&mut bytes, 8, self.version);
        write_u32(&mut bytes, 12, self.block_size);
        write_u32(&mut bytes, 16, self.total_blocks);
        write_u32(&mut bytes, 20, self.inode_count);
        write_u32(&mut bytes, 24, self.inode_bitmap_start);
        write_u32(&mut bytes, 28, self.inode_bitmap_blocks);
        write_u32(&mut bytes, 32, self.block_bitmap_start);
        write_u32(&mut bytes, 36, self.block_bitmap_blocks);
        write_u32(&mut bytes, 40, self.inode_table_start);
        write_u32(&mut bytes, 44, self.inode_table_blocks);
        write_u32(&mut bytes, 48, self.data_start);
        write_u32(&mut bytes, 52, self.root_inode);
        bytes
    }

    pub fn from_bytes(bytes: &[u8; BLOCK_SIZE]) -> Superblock {
        let mut magic = [0; 8];
        magic.copy_from_slice(&bytes[0..8]);
        Superblock {
            magic,
            version: read_u32(bytes, 8),
            block_size: read_u32(bytes, 12),
            total_blocks: read_u32(bytes, 16),
            inode_count: read_u32(bytes, 20),
            inode_bitmap_start: read_u32(bytes, 24),
            inode_bitmap_blocks: read_u32(bytes, 28),
            block_bitmap_start: read_u32(bytes, 32),
            block_bitmap_blocks: read_u32(bytes, 36),
            inode_table_start: read_u32(bytes, 40),
            inode_table_blocks: read_u32(bytes, 44),
            data_start: read_u32(bytes, 48),
            root_inode: read_u32(bytes, 52),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Superblock {
        Superblock {
            magic: MAGIC,
            version: VERSION,
            block_size: BLOCK_SIZE as u32,
            total_blocks: 8192,
            inode_count: 256,
            inode_bitmap_start: 1,
            inode_bitmap_blocks: 1,
            block_bitmap_start: 2,
            block_bitmap_blocks: 2,
            inode_table_start: 4,
            inode_table_blocks: 32,
            data_start: 36,
            root_inode: 0,
        }
    }

    #[test]
    fn round_trip() {
        let sb = sample();
        let bytes = sb.to_bytes();
        assert_eq!(Superblock::from_bytes(&bytes), sb);
    }

    #[test]
    fn layout_on_disk() {
        let bytes = sample().to_bytes();
        assert_eq!(&bytes[0..8], b"FERRITE1");
        assert_eq!(&bytes[8..12], &[1, 0, 0, 0]);
        assert_eq!(&bytes[12..16], &[0x00, 0x02, 0, 0]);
        assert_eq!(&bytes[16..20], &[0x00, 0x20, 0, 0]);
        assert_eq!(&bytes[56..], &[0; BLOCK_SIZE - 56][..]);
    }

    #[test]
    fn zeroed_block_has_no_magic() {
        let sb = Superblock::from_bytes(&[0; BLOCK_SIZE]);
        assert_ne!(sb.magic, MAGIC);
        assert_eq!(sb.version, 0);
    }
}
