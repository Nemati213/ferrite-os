use super::{FileSystem, Stat};
use crate::{BLOCK_SIZE, BlockDevice, DIR_ENTRY_SIZE, DirEntry, FsError, Inode, InodeKind};

impl<D: BlockDevice> FileSystem<D> {
    pub fn create_file(&mut self, cwd: u32, path: &str) -> Result<u32, FsError> {
        let (parent, name) = self.resolve_parent(cwd, path)?;
        self.check_new_name(parent, name)?;

        let number = self.allocate_inode(InodeKind::File)?;
        if let Err(error) = self.add_entry(parent, name, number) {
            self.free_inode(number)?;
            return Err(error);
        }
        Ok(number)
    }

    pub fn mkdir(&mut self, cwd: u32, path: &str) -> Result<u32, FsError> {
        let (parent, name) = self.resolve_parent(cwd, path)?;
        self.check_new_name(parent, name)?;

        let number = self.allocate_inode(InodeKind::Dir)?;
        let block = match self.allocate_block() {
            Ok(block) => block,
            Err(error) => {
                self.free_inode(number)?;
                return Err(error);
            }
        };

        let mut buffer = [0; BLOCK_SIZE];
        DirEntry::new(number, ".")?.write_slot(&mut buffer, 0);
        DirEntry::new(parent, "..")?.write_slot(&mut buffer, 1);
        self.dev.write_block(block, &buffer)?;

        let mut dir = Inode::empty();
        dir.kind = InodeKind::Dir;
        dir.size = 2 * DIR_ENTRY_SIZE as u32;
        dir.block_count = 1;
        dir.direct[0] = block;
        self.write_inode(number, &dir)?;

        if let Err(error) = self.add_entry(parent, name, number) {
            self.free_block(block)?;
            self.free_inode(number)?;
            return Err(error);
        }
        Ok(number)
    }

    pub fn stat(&mut self, number: u32) -> Result<Stat, FsError> {
        let inode = self.read_inode(number)?;
        if inode.kind == InodeKind::Free {
            return Err(FsError::NotFound);
        }
        Ok(Stat {
            inode: number,
            kind: inode.kind,
            size: inode.size,
            block_count: inode.block_count,
        })
    }

    fn lookup_child(&mut self, parent: u32, name: &str) -> Result<(u32, Inode), FsError> {
        if name == "." || name == ".." {
            return Err(FsError::InvalidName);
        }
        let number = self.find_entry(parent, name)?;
        let inode = self.read_inode(number)?;
        if inode.kind == InodeKind::Free {
            return Err(FsError::Corrupted);
        }
        Ok((number, inode))
    }

    fn release(&mut self, number: u32, inode: &Inode) -> Result<(), FsError> {
        let count = inode.block_count as usize;
        for block in &inode.direct[..count] {
            self.free_block(*block)?;
        }
        self.free_inode(number)
    }

    pub fn remove_file(&mut self, cwd: u32, path: &str) -> Result<(), FsError> {
        let (parent, name) = self.resolve_parent(cwd, path)?;
        let (number, inode) = self.lookup_child(parent, name)?;
        if inode.kind == InodeKind::Dir {
            return Err(FsError::IsADirectory);
        }

        self.remove_entry(parent, name)?;
        self.release(number, &inode)
    }

    pub fn remove_dir(&mut self, cwd: u32, path: &str) -> Result<(), FsError> {
        let (parent, name) = self.resolve_parent(cwd, path)?;
        let (number, inode) = self.lookup_child(parent, name)?;
        if inode.kind != InodeKind::Dir {
            return Err(FsError::NotADirectory);
        }
        for entry in self.read_dir(number)? {
            if entry.name() != "." && entry.name() != ".." {
                return Err(FsError::DirectoryNotEmpty);
            }
        }

        self.remove_entry(parent, name)?;
        self.release(number, &inode)
    }

    pub fn rename(&mut self, cwd: u32, from: &str, to: &str) -> Result<(), FsError> {
        let (old_parent, old_name) = self.resolve_parent(cwd, from)?;
        let (number, inode) = self.lookup_child(old_parent, old_name)?;
        let (new_parent, new_name) = self.resolve_parent(cwd, to)?;
        let moved_dir = inode.kind == InodeKind::Dir && old_parent != new_parent;
        if moved_dir {
            self.check_not_inside(number, new_parent)?;
        }

        self.add_entry(new_parent, new_name, number)?;
        self.remove_entry(old_parent, old_name)?;
        if moved_dir {
            self.set_parent(number, new_parent)?;
        }
        Ok(())
    }

    fn check_not_inside(&mut self, dir: u32, target: u32) -> Result<(), FsError> {
        let mut current = target;
        for _ in 0..self.sb.inode_count {
            if current == dir {
                return Err(FsError::InvalidMove);
            }
            if current == self.sb.root_inode {
                return Ok(());
            }
            current = self.find_entry(current, "..")?;
        }
        Err(FsError::Corrupted)
    }

    pub(super) fn set_parent(&mut self, number: u32, parent: u32) -> Result<(), FsError> {
        let dir = self.read_dir_inode(number)?;
        if dir.block_count == 0 {
            return Err(FsError::Corrupted);
        }
        let mut buffer = [0; BLOCK_SIZE];
        self.dev.read_block(dir.direct[0], &mut buffer)?;
        if DirEntry::read_slot(&buffer, 1)?.name() != ".." {
            return Err(FsError::Corrupted);
        }
        DirEntry::new(parent, "..")?.write_slot(&mut buffer, 1);
        self.dev.write_block(dir.direct[0], &buffer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filesystem::testing::*;
    use crate::{MemDisk, ROOT_INODE, format};

    fn fill_root(fs: &mut FileSystem<MemDisk>) {
        for i in 0..190 {
            fs.add_entry(ROOT_INODE, &format!("f{}", i), 1).unwrap();
        }
    }

    #[test]
    fn created_file_survives_remount() {
        let mut fs = mounted();
        assert_eq!(fs.create_file(ROOT_INODE, "notes"), Ok(1));

        let mut fs = FileSystem::mount(fs.unmount()).unwrap();
        assert_eq!(fs.resolve(ROOT_INODE, "/notes"), Ok(1));
        let expected = Stat {
            inode: 1,
            kind: InodeKind::File,
            size: 0,
            block_count: 0,
        };
        assert_eq!(fs.stat(1), Ok(expected));
        assert_eq!(fs.read_file(1), Ok(Vec::new()));
    }

    #[test]
    fn create_file_by_relative_path() {
        let Tree { mut fs, a, b, .. } = tree();
        let new = fs.create_file(b, "../new").unwrap();
        assert_eq!(fs.resolve(ROOT_INODE, "/a/new"), Ok(new));
        assert_eq!(fs.find_entry(a, "new"), Ok(new));
    }

    #[test]
    fn create_errors_change_nothing() {
        let Tree { mut fs, a, .. } = tree();
        let long = "x".repeat(28);
        let cases = [
            ("/a/f", FsError::AlreadyExists),
            ("/a/b", FsError::AlreadyExists),
            ("/a/b/", FsError::AlreadyExists),
            ("/", FsError::InvalidName),
            ("/a/.", FsError::InvalidName),
            ("/a/..", FsError::InvalidName),
            ("/zzz/x", FsError::NotFound),
            ("/a/f/x", FsError::NotADirectory),
            (long.as_str(), FsError::NameTooLong),
        ];
        for (path, error) in cases {
            assert_eq!(fs.create_file(a, path), Err(error), "create_file {}", path);
            assert_eq!(fs.mkdir(a, path), Err(error), "mkdir {}", path);
        }
        assert_eq!(fs.allocate_inode(InodeKind::File), Ok(5));
        assert_eq!(fs.allocate_block(), Ok(8));
        assert_eq!(fs.read_dir(a).unwrap().len(), 4);
    }

    #[test]
    fn create_without_free_inodes() {
        let mut fs = mounted();
        while fs.allocate_inode(InodeKind::File).is_ok() {}
        assert_eq!(fs.create_file(ROOT_INODE, "x"), Err(FsError::NoSpace));
        assert_eq!(fs.mkdir(ROOT_INODE, "x"), Err(FsError::NoSpace));
        assert_eq!(fs.read_dir(ROOT_INODE), Ok(root_entries()));
    }

    #[test]
    fn create_in_full_directory_rolls_back() {
        let mut fs = mounted();
        fill_root(&mut fs);
        assert_eq!(fs.create_file(ROOT_INODE, "x"), Err(FsError::NoSpace));
        assert_eq!(fs.mkdir(ROOT_INODE, "x"), Err(FsError::NoSpace));
        assert_eq!(fs.allocate_inode(InodeKind::File), Ok(1));
        assert_eq!(fs.allocate_block(), Ok(17));
    }

    #[test]
    fn mkdir_without_free_blocks_rolls_back() {
        let mut fs = mounted();
        while fs.allocate_block().is_ok() {}
        assert_eq!(fs.mkdir(ROOT_INODE, "d"), Err(FsError::NoSpace));
        assert_eq!(fs.allocate_inode(InodeKind::File), Ok(1));
        assert_eq!(fs.read_dir(ROOT_INODE), Ok(root_entries()));
    }

    #[test]
    fn mkdir_writes_dot_entries() {
        let Tree { fs, a, b, f, .. } = tree();
        let mut fs = FileSystem::mount(fs.unmount()).unwrap();

        assert_eq!(fs.read_dir(b), Ok(vec![entry(b, "."), entry(a, "..")]));
        let expected = vec![
            entry(a, "."),
            entry(ROOT_INODE, ".."),
            entry(b, "b"),
            entry(f, "f"),
        ];
        let listed = fs.resolve(ROOT_INODE, "/a").unwrap();
        assert_eq!(fs.read_dir(listed), Ok(expected));
        assert_eq!(fs.resolve(b, "../../a/b/.."), Ok(a));

        let stat = fs.stat(b).unwrap();
        assert_eq!(stat.kind, InodeKind::Dir);
        assert_eq!(stat.size, 64);
        assert_eq!(stat.block_count, 1);
    }

    #[test]
    fn stat_sizes_and_errors() {
        let Tree { mut fs, a, g, .. } = tree();
        fs.write_file(g, &[1; 700]).unwrap();
        let expected = Stat {
            inode: g,
            kind: InodeKind::File,
            size: 700,
            block_count: 2,
        };
        assert_eq!(fs.stat(g), Ok(expected));
        assert_eq!(fs.stat(a).unwrap().size, 4 * 32);
        assert_eq!(fs.stat(ROOT_INODE).unwrap().size, 4 * 32);
        assert_eq!(fs.stat(10), Err(FsError::NotFound));
        assert_eq!(fs.stat(16), Err(FsError::Corrupted));
    }

    #[test]
    fn remove_file_frees_inode_and_blocks() {
        let Tree { mut fs, g, .. } = tree();
        fs.write_file(g, &[1; 700]).unwrap();
        assert_eq!(fs.stat(g).unwrap().block_count, 2);
        fs.remove_file(ROOT_INODE, "/g").unwrap();

        let mut fs = FileSystem::mount(fs.unmount()).unwrap();
        assert_eq!(fs.resolve(ROOT_INODE, "/g"), Err(FsError::NotFound));
        assert_eq!(fs.stat(ROOT_INODE).unwrap().size, 3 * 32);
        assert_eq!(fs.allocate_inode(InodeKind::File), Ok(g));
        assert_eq!(fs.allocate_block(), Ok(8));
        assert_eq!(fs.allocate_block(), Ok(9));
        assert_eq!(fs.allocate_block(), Ok(10));
    }

    #[test]
    fn remove_file_errors() {
        let Tree { mut fs, a, .. } = tree();
        let cases = [
            ("/a", FsError::IsADirectory),
            ("/zzz", FsError::NotFound),
            ("/a/f/x", FsError::NotADirectory),
            ("/", FsError::InvalidName),
            (".", FsError::InvalidName),
            ("..", FsError::InvalidName),
            ("/a/b/..", FsError::InvalidName),
        ];
        for (path, error) in cases {
            assert_eq!(fs.remove_file(a, path), Err(error), "{}", path);
        }
        assert_eq!(fs.read_dir(a).unwrap().len(), 4);
    }

    #[test]
    fn remove_empty_dir() {
        let Tree {
            mut fs, a, b, f, ..
        } = tree();
        fs.remove_dir(ROOT_INODE, "/a/b/").unwrap();
        assert_eq!(
            fs.read_dir(a),
            Ok(vec![entry(a, "."), entry(ROOT_INODE, ".."), entry(f, "f")])
        );
        assert_eq!(fs.stat(b), Err(FsError::NotFound));
        assert_eq!(fs.allocate_block(), Ok(7));
    }

    #[test]
    fn remove_dir_errors() {
        let Tree { mut fs, a, .. } = tree();
        let cases = [
            ("/a", FsError::DirectoryNotEmpty),
            ("/g", FsError::NotADirectory),
            ("/zzz", FsError::NotFound),
            ("/", FsError::InvalidName),
            (".", FsError::InvalidName),
            ("..", FsError::InvalidName),
            ("/a/b/..", FsError::InvalidName),
        ];
        for (path, error) in cases {
            assert_eq!(fs.remove_dir(a, path), Err(error), "{}", path);
        }
        assert_eq!(fs.read_dir(a).unwrap().len(), 4);
    }

    #[test]
    fn emptied_tree_is_removed_completely() {
        let mut disk = MemDisk::new(1024);
        format(&mut disk).unwrap();
        let mut fs = FileSystem::mount(disk).unwrap();
        let root_block = fs.read_inode(ROOT_INODE).unwrap().direct[0];

        fs.mkdir(ROOT_INODE, "/a").unwrap();
        let b = fs.mkdir(ROOT_INODE, "/a/b").unwrap();
        for i in 0..20 {
            let path = format!("/a/b/x{}", i);
            let file = fs.create_file(ROOT_INODE, &path).unwrap();
            fs.write_file(file, b"data").unwrap();
        }
        assert_eq!(fs.stat(b).unwrap().block_count, 2);
        assert_eq!(
            fs.remove_dir(ROOT_INODE, "/a/b"),
            Err(FsError::DirectoryNotEmpty)
        );
        for i in 0..20 {
            let path = format!("/a/b/x{}", i);
            fs.remove_file(ROOT_INODE, &path).unwrap();
        }
        fs.remove_dir(ROOT_INODE, "/a/b").unwrap();
        fs.remove_dir(ROOT_INODE, "/a").unwrap();

        let mut fs = FileSystem::mount(fs.unmount()).unwrap();
        assert_eq!(fs.read_dir(ROOT_INODE), Ok(root_entries()));
        assert_eq!(fs.allocate_inode(InodeKind::File), Ok(1));
        assert_eq!(fs.allocate_block(), Ok(root_block + 1));
        assert_eq!(fs.allocate_block(), Ok(root_block + 2));
    }

    #[test]
    fn rename_in_same_dir() {
        let Tree { mut fs, g, .. } = tree();
        fs.write_file(g, b"data").unwrap();
        fs.rename(ROOT_INODE, "/g", "h").unwrap();
        assert_eq!(fs.resolve(ROOT_INODE, "/g"), Err(FsError::NotFound));
        assert_eq!(fs.resolve(ROOT_INODE, "/h"), Ok(g));
        assert_eq!(fs.read_file(g), Ok(b"data".to_vec()));
        assert_eq!(fs.stat(ROOT_INODE).unwrap().size, 4 * 32);
    }

    #[test]
    fn move_file_to_other_dir() {
        let Tree { mut fs, b, g, .. } = tree();
        fs.rename(b, "/g", "./g2").unwrap();
        assert_eq!(fs.resolve(ROOT_INODE, "/a/b/g2"), Ok(g));
        assert_eq!(fs.find_entry(ROOT_INODE, "g"), Err(FsError::NotFound));
    }

    #[test]
    fn move_dir_fixes_parent_link() {
        let Tree { mut fs, a, b, .. } = tree();
        fs.rename(ROOT_INODE, "/a/b", "/b").unwrap();

        let mut fs = FileSystem::mount(fs.unmount()).unwrap();
        assert_eq!(fs.resolve(ROOT_INODE, "/b/.."), Ok(ROOT_INODE));
        assert_eq!(fs.find_entry(a, "b"), Err(FsError::NotFound));
        assert_eq!(
            fs.read_dir(b),
            Ok(vec![entry(b, "."), entry(ROOT_INODE, "..")])
        );

        let c = fs.mkdir(ROOT_INODE, "/c").unwrap();
        fs.rename(ROOT_INODE, "/a", "/c/a").unwrap();
        assert_eq!(
            fs.resolve(ROOT_INODE, "/c/a/f/"),
            Err(FsError::NotADirectory)
        );
        assert_eq!(fs.resolve(ROOT_INODE, "/c/a/.."), Ok(c));
        assert_eq!(fs.resolve(a, "../.."), Ok(ROOT_INODE));
    }

    #[test]
    fn rename_errors_change_nothing() {
        let Tree { mut fs, a, .. } = tree();
        let cases = [
            ("/g", "/a/f", FsError::AlreadyExists),
            ("/g", "/a", FsError::AlreadyExists),
            ("/g", "/g", FsError::AlreadyExists),
            ("/a", "/a/x", FsError::InvalidMove),
            ("/a", "/a/b/x", FsError::InvalidMove),
            ("/zzz", "/x", FsError::NotFound),
            ("/g", "/zzz/x", FsError::NotFound),
            ("/g", "/a/f/x", FsError::NotADirectory),
            ("/", "/x", FsError::InvalidName),
            ("/a/b/..", "/x", FsError::InvalidName),
            ("/g", "/", FsError::InvalidName),
            ("/g", "/a/.", FsError::InvalidName),
        ];
        for (from, to, error) in cases {
            assert_eq!(
                fs.rename(ROOT_INODE, from, to),
                Err(error),
                "{} -> {}",
                from,
                to
            );
        }
        assert_eq!(fs.read_dir(ROOT_INODE).unwrap().len(), 4);
        assert_eq!(fs.read_dir(a).unwrap().len(), 4);
        assert_eq!(fs.resolve(ROOT_INODE, "/a/b/.."), Ok(a));
    }

    #[test]
    fn rename_into_full_dir() {
        let mut fs = mounted();
        let d = fs.mkdir(ROOT_INODE, "/d").unwrap();
        for i in 0..189 {
            fs.add_entry(ROOT_INODE, &format!("f{}", i), 1).unwrap();
        }
        let file = fs.create_file(d, "x").unwrap();
        assert_eq!(fs.rename(ROOT_INODE, "/d/x", "/x"), Err(FsError::NoSpace));
        assert_eq!(fs.resolve(ROOT_INODE, "/d/x"), Ok(file));
    }

    #[test]
    fn parent_cycle_is_corrupted() {
        let Tree { mut fs, b, .. } = tree();
        fs.set_parent(b, b).unwrap();
        fs.mkdir(ROOT_INODE, "/c").unwrap();
        assert_eq!(
            fs.rename(ROOT_INODE, "/c", "/a/b/c"),
            Err(FsError::Corrupted)
        );
        assert!(fs.resolve(ROOT_INODE, "/c").is_ok());
    }

    #[test]
    fn name_length_limit_in_operations() {
        let Tree { mut fs, .. } = tree();
        let longest = "n".repeat(27);
        let too_long = "n".repeat(28);

        let number = fs.create_file(ROOT_INODE, &longest).unwrap();
        assert_eq!(fs.resolve(ROOT_INODE, &longest), Ok(number));
        assert_eq!(
            fs.create_file(ROOT_INODE, &too_long),
            Err(FsError::NameTooLong)
        );
        assert_eq!(fs.mkdir(ROOT_INODE, &too_long), Err(FsError::NameTooLong));
        assert_eq!(
            fs.rename(ROOT_INODE, "/g", &too_long),
            Err(FsError::NameTooLong)
        );
        assert!(fs.resolve(ROOT_INODE, "/g").is_ok());
    }

    #[test]
    fn disk_full_of_largest_files() {
        let mut fs = mounted();
        let mut count = 0;
        loop {
            match fs.create_file(ROOT_INODE, &format!("f{}", count)) {
                Ok(number) => fs.write_file(number, &[count as u8; 6144]).unwrap(),
                Err(error) => {
                    assert_eq!(error, FsError::NoSpace);
                    break;
                }
            }
            count += 1;
        }
        let usage = fs.usage().unwrap();
        assert_eq!(count, 15);
        assert_eq!(usage.used_inodes, usage.total_inodes);
        assert!(usage.used_blocks < usage.total_blocks);

        let mut fs = remount(fs);
        for i in 0..count {
            let number = fs.resolve(ROOT_INODE, &format!("f{}", i)).unwrap();
            assert_eq!(fs.read_file(number), Ok(vec![i as u8; 6144]));
        }

        fs.remove_file(ROOT_INODE, "f3").unwrap();
        let number = fs.create_file(ROOT_INODE, "again").unwrap();
        fs.write_file(number, b"ok").unwrap();
        assert_eq!(fs.read_file(number), Ok(b"ok".to_vec()));
    }

    #[test]
    fn every_operation_survives_remount() {
        let mut fs = mounted();
        let docs = fs.mkdir(ROOT_INODE, "/docs").unwrap();
        fs = remount(fs);
        assert_eq!(fs.resolve(ROOT_INODE, "/docs/"), Ok(docs));

        let notes = fs.create_file(docs, "notes").unwrap();
        fs = remount(fs);
        assert_eq!(fs.resolve(ROOT_INODE, "/docs/notes"), Ok(notes));

        fs.write_file(notes, b"hello").unwrap();
        fs = remount(fs);
        assert_eq!(fs.read_file(notes), Ok(b"hello".to_vec()));

        fs.append_file(notes, &[b'!'; 600]).unwrap();
        fs = remount(fs);
        let stat = fs.stat(notes).unwrap();
        assert_eq!(stat.size, 605);
        assert_eq!(stat.block_count, 2);

        fs.rename(ROOT_INODE, "/docs/notes", "/docs/todo").unwrap();
        fs = remount(fs);
        assert_eq!(fs.resolve(docs, "todo"), Ok(notes));
        assert_eq!(fs.resolve(docs, "notes"), Err(FsError::NotFound));

        let old = fs.mkdir(ROOT_INODE, "/old").unwrap();
        fs.rename(ROOT_INODE, "/docs/todo", "/old/todo").unwrap();
        fs.rename(ROOT_INODE, "/old", "/docs/old").unwrap();
        fs = remount(fs);
        assert_eq!(fs.resolve(ROOT_INODE, "/docs/old/todo"), Ok(notes));
        assert_eq!(fs.resolve(old, ".."), Ok(docs));

        fs.remove_file(ROOT_INODE, "/docs/old/todo").unwrap();
        fs = remount(fs);
        assert_eq!(
            fs.read_dir(old),
            Ok(vec![entry(old, "."), entry(docs, "..")])
        );

        fs.remove_dir(ROOT_INODE, "/docs/old").unwrap();
        fs = remount(fs);
        assert_eq!(
            fs.read_dir(docs),
            Ok(vec![entry(docs, "."), entry(ROOT_INODE, "..")])
        );

        fs.remove_dir(ROOT_INODE, "/docs").unwrap();
        fs = remount(fs);
        assert_eq!(fs.read_dir(ROOT_INODE), Ok(root_entries()));
        assert_eq!(fs.allocate_inode(InodeKind::File), Ok(1));
        assert_eq!(fs.allocate_block(), Ok(6));
    }
}
