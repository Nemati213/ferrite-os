pub fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

pub fn write_u32(bytes: &mut [u8], offset: usize, value: u32) {
    let le = value.to_le_bytes();
    bytes[offset..offset + 4].copy_from_slice(&le);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn little_endian() {
        let mut bytes = [0; 8];
        write_u32(&mut bytes, 2, 0x1234_5678);
        assert_eq!(bytes, [0, 0, 0x78, 0x56, 0x34, 0x12, 0, 0]);
        assert_eq!(read_u32(&bytes, 2), 0x1234_5678);
    }
}
