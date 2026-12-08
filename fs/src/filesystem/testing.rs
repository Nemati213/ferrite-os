use super::FileSystem;
use crate::inode;
use crate::{
    BLOCK_SIZE, BlockDevice, DirEntry, Inode, InodeKind, MemDisk, ROOT_INODE, Superblock, format,
};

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

pub(super) fn make_dir(fs: &mut FileSystem<MemDisk>, parent: u32, name: &str) -> u32 {
    let number = fs.allocate_inode(InodeKind::Dir).unwrap();
    let block = fs.allocate_block().unwrap();
    let mut buffer = [0; BLOCK_SIZE];
    DirEntry::new(number, ".")
        .unwrap()
        .write_slot(&mut buffer, 0);
    DirEntry::new(parent, "..")
        .unwrap()
        .write_slot(&mut buffer, 1);
    fs.dev.write_block(block, &buffer).unwrap();

    let mut dir = Inode::empty();
    dir.kind = InodeKind::Dir;
    dir.size = 64;
    dir.block_count = 1;
    dir.direct[0] = block;
    fs.write_inode(number, &dir).unwrap();
    fs.add_entry(parent, name, number).unwrap();
    number
}

pub(super) fn make_file(fs: &mut FileSystem<MemDisk>, parent: u32, name: &str) -> u32 {
    let number = fs.allocate_inode(InodeKind::File).unwrap();
    fs.add_entry(parent, name, number).unwrap();
    number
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
    let a = make_dir(&mut fs, ROOT_INODE, "a");
    let b = make_dir(&mut fs, a, "b");
    let f = make_file(&mut fs, a, "f");
    let g = make_file(&mut fs, ROOT_INODE, "g");
    Tree { fs, a, b, f, g }
}

pub(super) fn remount(fs: FileSystem<MemDisk>) -> FileSystem<MemDisk> {
    FileSystem::mount(fs.unmount()).unwrap()
}
