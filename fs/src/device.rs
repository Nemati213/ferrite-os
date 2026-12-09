use alloc::vec;
use alloc::vec::Vec;

use crate::FsError;

pub const BLOCK_SIZE: usize = 512;

pub trait BlockDevice {
    fn block_count(&self) -> u32;
    fn read_block(&mut self, index: u32, buffer: &mut [u8; BLOCK_SIZE]) -> Result<(), FsError>;
    fn write_block(&mut self, index: u32, buffer: &[u8; BLOCK_SIZE]) -> Result<(), FsError>;
}

#[derive(Clone)]
pub struct MemDisk {
    blocks: Vec<[u8; BLOCK_SIZE]>,
}

impl MemDisk {
    pub fn new(block_count: u32) -> MemDisk {
        MemDisk {
            blocks: vec![[0; BLOCK_SIZE]; block_count as usize],
        }
    }
}

impl BlockDevice for MemDisk {
    fn block_count(&self) -> u32 {
        self.blocks.len() as u32
    }

    fn read_block(&mut self, index: u32, buffer: &mut [u8; BLOCK_SIZE]) -> Result<(), FsError> {
        match self.blocks.get(index as usize) {
            Some(block) => {
                *buffer = *block;
                Ok(())
            }
            None => Err(FsError::Disk),
        }
    }

    fn write_block(&mut self, index: u32, buffer: &[u8; BLOCK_SIZE]) -> Result<(), FsError> {
        match self.blocks.get_mut(index as usize) {
            Some(block) => {
                *block = *buffer;
                Ok(())
            }
            None => Err(FsError::Disk),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_disk_is_zeroed() {
        let mut disk = MemDisk::new(4);
        let mut buffer = [0xAA; BLOCK_SIZE];
        assert_eq!(disk.block_count(), 4);
        assert_eq!(disk.read_block(3, &mut buffer), Ok(()));
        assert_eq!(buffer, [0; BLOCK_SIZE]);
    }

    #[test]
    fn write_then_read() {
        let mut disk = MemDisk::new(8);
        let mut data = [0; BLOCK_SIZE];
        data[0] = 0x12;
        data[100] = 0x34;
        data[BLOCK_SIZE - 1] = 0x56;
        assert_eq!(disk.write_block(5, &data), Ok(()));

        let mut buffer = [0; BLOCK_SIZE];
        assert_eq!(disk.read_block(5, &mut buffer), Ok(()));
        assert_eq!(buffer, data);

        assert_eq!(disk.read_block(4, &mut buffer), Ok(()));
        assert_eq!(buffer, [0; BLOCK_SIZE]);
    }

    #[test]
    fn out_of_range() {
        let mut disk = MemDisk::new(8);
        let mut buffer = [0; BLOCK_SIZE];
        assert_eq!(disk.read_block(8, &mut buffer), Err(FsError::Disk));
        assert_eq!(disk.write_block(8, &buffer), Err(FsError::Disk));
    }
}
