use super::FileSystem;
use crate::inode;
use crate::{DirEntry, Inode, InodeKind, MemDisk, ROOT_INODE, Superblock, format};

pub(super) fn root_entries() -> Vec<DirEntry> {
    vec![
        DirEntry::new(ROOT_INODE, ".").unwrap(),
        DirEntry::new(ROOT_INODE, "..").unwrap(),
    ]
}

pub(super) fn disk_with_inode(number: u32, inode: Inode) -> MemDisk {
    let mut disk = formatted_disk();
    let sb = Superblock::new(512).unwrap();
    inode::write_inode(&mut disk, &sb, number, &inode).unwrap();
    disk
}

pub(super) fn formatted_disk() -> MemDisk {
    let mut disk = MemDisk::new(512);
    format(&mut disk).unwrap();
    disk
}

pub(super) fn mounted() -> FileSystem<MemDisk> {
    FileSystem::mount(formatted_disk()).unwrap()
}

pub(super) fn sample_file() -> Inode {
    let mut file = Inode::empty();
    file.kind = InodeKind::File;
    file.size = 10;
    file.block_count = 1;
    file.direct[0] = 6;
    file
}

pub(super) fn mounted_with_file() -> (FileSystem<MemDisk>, u32) {
    let mut fs = mounted();
    let number = fs.allocate_inode(InodeKind::File).unwrap();
    (fs, number)
}

pub(super) struct Tree {
    pub(super) fs: FileSystem<MemDisk>,
    pub(super) a: u32,
    pub(super) b: u32,
    pub(super) f: u32,
    pub(super) g: u32,
}

pub(super) fn tree() -> Tree {
    let mut fs = mounted();
    let a = fs.mkdir(ROOT_INODE, "/a").unwrap();
    let b = fs.mkdir(ROOT_INODE, "/a/b").unwrap();
    let f = fs.create_file(ROOT_INODE, "/a/f").unwrap();
    let g = fs.create_file(ROOT_INODE, "/g").unwrap();
    Tree { fs, a, b, f, g }
}

pub(super) fn entry(inode: u32, name: &str) -> DirEntry {
    DirEntry::new(inode, name).unwrap()
}

pub(super) fn remount(fs: FileSystem<MemDisk>) -> FileSystem<MemDisk> {
    FileSystem::mount(fs.unmount()).unwrap()
}
