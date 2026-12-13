#![cfg_attr(not(test), no_std)]

extern crate alloc;

mod bitmap;
mod bytes;
mod device;
mod dir;
mod error;
mod filesystem;
mod format;
mod inode;
mod superblock;

pub use bitmap::{BITS_PER_BLOCK, Bitmap};
pub use device::{BLOCK_SIZE, BlockDevice, MemDisk};
pub use dir::{DIR_ENTRY_SIZE, DirEntry, ENTRIES_PER_BLOCK, MAX_NAME_LEN};
pub use error::FsError;
pub use filesystem::{FileSystem, Stat, Usage};
pub use format::format;
pub use inode::{
    DIRECT_BLOCKS, INODE_SIZE, INODES_PER_BLOCK, Inode, InodeKind, read_inode, write_inode,
};
pub use superblock::{BLOCKS_PER_INODE, MAGIC, ROOT_INODE, Superblock, VERSION};
