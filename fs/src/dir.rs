use alloc::string::String;

use crate::bytes::{read_u32, write_u32};
use crate::{BLOCK_SIZE, FsError};

pub const DIR_ENTRY_SIZE: usize = 32;
pub const MAX_NAME_LEN: usize = 27;
pub const ENTRIES_PER_BLOCK: usize = BLOCK_SIZE / DIR_ENTRY_SIZE;

const NAME_START: usize = 4;
const NAME_LEN_OFFSET: usize = 31;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    inode: u32,
    name: String,
}

impl DirEntry {
    pub fn new(inode: u32, name: &str) -> Result<DirEntry, FsError> {
        if name.is_empty() || name.contains('/') {
            return Err(FsError::InvalidName);
        }
        if name.len() > MAX_NAME_LEN {
            return Err(FsError::NameTooLong);
        }
        Ok(DirEntry {
            inode,
            name: String::from(name),
        })
    }

    pub fn free() -> DirEntry {
        DirEntry {
            inode: 0,
            name: String::new(),
        }
    }

    pub fn inode(&self) -> u32 {
        self.inode
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn is_free(&self) -> bool {
        self.name.is_empty()
    }

    pub fn to_bytes(&self) -> [u8; DIR_ENTRY_SIZE] {
        let mut bytes = [0; DIR_ENTRY_SIZE];
        write_u32(&mut bytes, 0, self.inode);
        let name = self.name.as_bytes();
        bytes[NAME_START..NAME_START + name.len()].copy_from_slice(name);
        bytes[NAME_LEN_OFFSET] = name.len() as u8;
        bytes
    }

    pub fn from_bytes(bytes: &[u8; DIR_ENTRY_SIZE]) -> Result<DirEntry, FsError> {
        let len = bytes[NAME_LEN_OFFSET] as usize;
        if len > MAX_NAME_LEN {
            return Err(FsError::Corrupted);
        }
        let name = match core::str::from_utf8(&bytes[NAME_START..NAME_START + len]) {
            Ok(name) => name,
            Err(_) => return Err(FsError::Corrupted),
        };
        Ok(DirEntry {
            inode: read_u32(bytes, 0),
            name: String::from(name),
        })
    }

    pub fn read_slot(block: &[u8; BLOCK_SIZE], slot: usize) -> Result<DirEntry, FsError> {
        let start = slot * DIR_ENTRY_SIZE;
        let mut raw = [0; DIR_ENTRY_SIZE];
        raw.copy_from_slice(&block[start..start + DIR_ENTRY_SIZE]);
        DirEntry::from_bytes(&raw)
    }

    pub fn write_slot(&self, block: &mut [u8; BLOCK_SIZE], slot: usize) {
        let start = slot * DIR_ENTRY_SIZE;
        block[start..start + DIR_ENTRY_SIZE].copy_from_slice(&self.to_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let entry = DirEntry::new(5, "notes.txt").unwrap();
        assert_eq!(DirEntry::from_bytes(&entry.to_bytes()), Ok(entry));
    }

    #[test]
    fn layout_on_disk() {
        let bytes = DirEntry::new(0x0102, "ab").unwrap().to_bytes();
        assert_eq!(&bytes[0..4], &[0x02, 0x01, 0, 0]);
        assert_eq!(&bytes[4..6], b"ab");
        assert_eq!(&bytes[6..31], &[0; 25]);
        assert_eq!(bytes[31], 2);
    }

    #[test]
    fn sixteen_entries_per_block() {
        assert_eq!(ENTRIES_PER_BLOCK, 16);
    }

    #[test]
    fn name_length_limit() {
        let longest = "a".repeat(MAX_NAME_LEN);
        let too_long = "a".repeat(MAX_NAME_LEN + 1);
        let entry = DirEntry::new(1, &longest).unwrap();
        assert_eq!(DirEntry::from_bytes(&entry.to_bytes()), Ok(entry));
        assert_eq!(DirEntry::new(1, &too_long), Err(FsError::NameTooLong));
    }

    #[test]
    fn limit_is_in_bytes_not_chars() {
        let entry = DirEntry::new(1, "файл").unwrap();
        assert_eq!(entry.to_bytes()[NAME_LEN_OFFSET], 8);
        assert_eq!(DirEntry::from_bytes(&entry.to_bytes()), Ok(entry));
        let too_long = "ф".repeat(14);
        assert_eq!(DirEntry::new(1, &too_long), Err(FsError::NameTooLong));
    }

    #[test]
    fn invalid_names() {
        assert_eq!(DirEntry::new(1, ""), Err(FsError::InvalidName));
        assert_eq!(DirEntry::new(1, "a/b"), Err(FsError::InvalidName));
        assert!(DirEntry::new(0, ".").is_ok());
        assert!(DirEntry::new(0, "..").is_ok());
    }

    #[test]
    fn zeroed_bytes_are_free_entry() {
        let entry = DirEntry::from_bytes(&[0; DIR_ENTRY_SIZE]).unwrap();
        assert!(entry.is_free());
        assert_eq!(entry, DirEntry::free());
        assert_eq!(DirEntry::free().to_bytes(), [0; DIR_ENTRY_SIZE]);
    }

    #[test]
    fn slots_in_block() {
        let mut block = [0; BLOCK_SIZE];
        DirEntry::new(3, "a").unwrap().write_slot(&mut block, 0);
        DirEntry::new(4, "b").unwrap().write_slot(&mut block, 15);
        assert_eq!(block[DIR_ENTRY_SIZE * 15], 4);
        assert_eq!(
            DirEntry::read_slot(&block, 0),
            Ok(DirEntry::new(3, "a").unwrap())
        );
        assert_eq!(
            DirEntry::read_slot(&block, 15),
            Ok(DirEntry::new(4, "b").unwrap())
        );
        assert_eq!(DirEntry::read_slot(&block, 1), Ok(DirEntry::free()));
    }

    #[test]
    fn corrupted_entries() {
        let mut bytes = [0; DIR_ENTRY_SIZE];
        bytes[NAME_LEN_OFFSET] = 28;
        assert_eq!(DirEntry::from_bytes(&bytes), Err(FsError::Corrupted));

        let mut bytes = [0; DIR_ENTRY_SIZE];
        bytes[NAME_START] = 0xFF;
        bytes[NAME_LEN_OFFSET] = 1;
        assert_eq!(DirEntry::from_bytes(&bytes), Err(FsError::Corrupted));
    }
}
