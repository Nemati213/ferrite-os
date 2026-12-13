use crate::{BLOCK_SIZE, BlockDevice, FsError};

pub const BITS_PER_BLOCK: u32 = (BLOCK_SIZE * 8) as u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bitmap {
    start: u32,
    bits: u32,
}

impl Bitmap {
    pub fn new(start: u32, bits: u32) -> Bitmap {
        Bitmap { start, bits }
    }

    pub fn block_count(&self) -> u32 {
        self.bits.div_ceil(BITS_PER_BLOCK)
    }

    fn locate(&self, bit: u32) -> Result<(u32, usize, u8), FsError> {
        if bit >= self.bits {
            return Err(FsError::Corrupted);
        }
        let block = self.start + bit / BITS_PER_BLOCK;
        let bit_in_block = bit % BITS_PER_BLOCK;
        let byte = (bit_in_block / 8) as usize;
        let mask = 1u8 << (bit_in_block % 8);
        Ok((block, byte, mask))
    }

    pub fn is_used<D: BlockDevice>(&self, dev: &mut D, bit: u32) -> Result<bool, FsError> {
        let (block, byte, mask) = self.locate(bit)?;
        let mut buffer = [0; BLOCK_SIZE];
        dev.read_block(block, &mut buffer)?;
        Ok((buffer[byte] & mask) != 0)
    }

    pub fn mark_used<D: BlockDevice>(&self, dev: &mut D, bit: u32) -> Result<(), FsError> {
        self.change(dev, bit, true)
    }

    pub fn free<D: BlockDevice>(&self, dev: &mut D, bit: u32) -> Result<(), FsError> {
        self.change(dev, bit, false)
    }

    pub fn allocate<D: BlockDevice>(&self, dev: &mut D) -> Result<u32, FsError> {
        let bit = self.find_free(dev)?;
        self.mark_used(dev, bit)?;
        Ok(bit)
    }

    pub fn count_used<D: BlockDevice>(&self, dev: &mut D) -> Result<u32, FsError> {
        let mut used = 0;
        let mut buffer = [0; BLOCK_SIZE];
        for block_index in 0..self.block_count() {
            dev.read_block(self.start + block_index, &mut buffer)?;
            for bit_in_block in 0..BITS_PER_BLOCK {
                let bit = block_index * BITS_PER_BLOCK + bit_in_block;
                if bit >= self.bits {
                    break;
                }
                let byte = buffer[(bit_in_block / 8) as usize];
                if (byte & (1u8 << (bit_in_block % 8))) != 0 {
                    used += 1;
                }
            }
        }
        Ok(used)
    }

    fn change<D: BlockDevice>(&self, dev: &mut D, bit: u32, used: bool) -> Result<(), FsError> {
        let (block, byte, mask) = self.locate(bit)?;
        let mut buffer = [0; BLOCK_SIZE];
        dev.read_block(block, &mut buffer)?;
        if used {
            buffer[byte] |= mask;
        } else {
            buffer[byte] &= !mask;
        }
        dev.write_block(block, &buffer)
    }

    fn find_free<D: BlockDevice>(&self, dev: &mut D) -> Result<u32, FsError> {
        let mut buffer = [0; BLOCK_SIZE];
        for block_index in 0..self.block_count() {
            dev.read_block(self.start + block_index, &mut buffer)?;
            for (byte_index, byte) in buffer.iter().enumerate() {
                if *byte == 0xFF {
                    continue;
                }
                for bit_in_byte in 0..8 {
                    if (*byte & (1u8 << bit_in_byte)) == 0 {
                        let bit =
                            block_index * BITS_PER_BLOCK + byte_index as u32 * 8 + bit_in_byte;
                        if bit < self.bits {
                            return Ok(bit);
                        }
                        return Err(FsError::NoSpace);
                    }
                }
            }
        }
        Err(FsError::NoSpace)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemDisk;

    #[test]
    fn location_of_bits() {
        let bitmap = Bitmap::new(1, 5000);
        assert_eq!(bitmap.locate(0), Ok((1, 0, 0b0000_0001)));
        assert_eq!(bitmap.locate(7), Ok((1, 0, 0b1000_0000)));
        assert_eq!(bitmap.locate(9), Ok((1, 1, 0b0000_0010)));
        assert_eq!(bitmap.locate(4095), Ok((1, 511, 0b1000_0000)));
        assert_eq!(bitmap.locate(4096), Ok((2, 0, 0b0000_0001)));
        assert_eq!(bitmap.locate(5000), Err(FsError::Corrupted));
    }

    #[test]
    fn count_used_bits() {
        let mut disk = MemDisk::new(4);
        let bitmap = Bitmap::new(1, 5000);
        assert_eq!(bitmap.count_used(&mut disk), Ok(0));
        for bit in [0, 9, 4095, 4096, 4999] {
            bitmap.mark_used(&mut disk, bit).unwrap();
        }
        assert_eq!(bitmap.count_used(&mut disk), Ok(5));
        bitmap.free(&mut disk, 9).unwrap();
        assert_eq!(bitmap.count_used(&mut disk), Ok(4));
    }

    #[test]
    fn count_used_ignores_bits_past_the_end() {
        let mut disk = MemDisk::new(4);
        disk.write_block(1, &[0xFF; BLOCK_SIZE]).unwrap();
        assert_eq!(Bitmap::new(1, 100).count_used(&mut disk), Ok(100));
        assert_eq!(Bitmap::new(1, 4096).count_used(&mut disk), Ok(4096));
    }

    #[test]
    fn block_count_rounds_up() {
        assert_eq!(Bitmap::new(1, 1).block_count(), 1);
        assert_eq!(Bitmap::new(1, 4096).block_count(), 1);
        assert_eq!(Bitmap::new(1, 4097).block_count(), 2);
        assert_eq!(Bitmap::new(1, 8192).block_count(), 2);
    }

    #[test]
    fn allocate_in_order() {
        let mut disk = MemDisk::new(4);
        let bitmap = Bitmap::new(1, 100);
        assert_eq!(bitmap.allocate(&mut disk), Ok(0));
        assert_eq!(bitmap.allocate(&mut disk), Ok(1));
        assert_eq!(bitmap.allocate(&mut disk), Ok(2));
        assert_eq!(bitmap.is_used(&mut disk, 2), Ok(true));
        assert_eq!(bitmap.is_used(&mut disk, 3), Ok(false));
    }

    #[test]
    fn freed_bit_is_reused() {
        let mut disk = MemDisk::new(4);
        let bitmap = Bitmap::new(1, 100);
        for _ in 0..5 {
            bitmap.allocate(&mut disk).unwrap();
        }
        bitmap.free(&mut disk, 2).unwrap();
        assert_eq!(bitmap.is_used(&mut disk, 2), Ok(false));
        assert_eq!(bitmap.allocate(&mut disk), Ok(2));
        assert_eq!(bitmap.allocate(&mut disk), Ok(5));
    }

    #[test]
    fn bits_on_disk() {
        let mut disk = MemDisk::new(4);
        let bitmap = Bitmap::new(1, 100);
        bitmap.mark_used(&mut disk, 0).unwrap();
        bitmap.mark_used(&mut disk, 9).unwrap();
        bitmap.mark_used(&mut disk, 15).unwrap();

        let mut block = [0; BLOCK_SIZE];
        disk.read_block(1, &mut block).unwrap();
        assert_eq!(block[0], 0b0000_0001);
        assert_eq!(block[1], 0b1000_0010);

        disk.read_block(0, &mut block).unwrap();
        assert_eq!(block, [0; BLOCK_SIZE]);
        disk.read_block(2, &mut block).unwrap();
        assert_eq!(block, [0; BLOCK_SIZE]);
    }

    #[test]
    fn full_bitmap_gives_no_space() {
        let mut disk = MemDisk::new(4);
        let bitmap = Bitmap::new(1, 10);
        for expected in 0..10 {
            assert_eq!(bitmap.allocate(&mut disk), Ok(expected));
        }
        assert_eq!(bitmap.allocate(&mut disk), Err(FsError::NoSpace));
    }

    #[test]
    fn second_block_is_used() {
        let mut disk = MemDisk::new(4);
        let bitmap = Bitmap::new(1, 5000);
        disk.write_block(1, &[0xFF; BLOCK_SIZE]).unwrap();
        assert_eq!(bitmap.allocate(&mut disk), Ok(4096));

        let mut block = [0; BLOCK_SIZE];
        disk.read_block(2, &mut block).unwrap();
        assert_eq!(block[0], 0b0000_0001);
    }

    #[test]
    fn out_of_range_bits() {
        let mut disk = MemDisk::new(4);
        let bitmap = Bitmap::new(1, 10);
        assert_eq!(bitmap.mark_used(&mut disk, 10), Err(FsError::Corrupted));
        assert_eq!(bitmap.free(&mut disk, 10), Err(FsError::Corrupted));
        assert_eq!(bitmap.is_used(&mut disk, 10), Err(FsError::Corrupted));
    }
}
