#![cfg_attr(not(test), no_std)]

extern crate alloc;

mod bytes;
mod device;
mod dir;
mod error;
mod inode;
mod superblock;

pub use device::{BLOCK_SIZE, BlockDevice, MemDisk};
pub use dir::{DIR_ENTRY_SIZE, DirEntry, ENTRIES_PER_BLOCK, MAX_NAME_LEN};
pub use error::FsError;
pub use inode::{
    DIRECT_BLOCKS, INODE_SIZE, INODES_PER_BLOCK, Inode, InodeKind, read_inode, write_inode,
};
pub use superblock::{MAGIC, Superblock, VERSION};
