use alloc::string::String;
use alloc::vec::Vec;

use super::FileSystem;
use crate::{BlockDevice, FsError};

impl<D: BlockDevice> FileSystem<D> {
    pub fn resolve(&mut self, cwd: u32, path: &str) -> Result<u32, FsError> {
        if path.is_empty() {
            return Err(FsError::NotFound);
        }
        let mut current = if path.starts_with('/') {
            self.sb.root_inode
        } else {
            cwd
        };
        for part in path.split('/') {
            if part.is_empty() {
                continue;
            }
            current = self.find_entry(current, part)?;
        }
        if path.ends_with('/') {
            self.read_dir_inode(current)?;
        }
        Ok(current)
    }

    pub fn resolve_parent<'a>(
        &mut self,
        cwd: u32,
        path: &'a str,
    ) -> Result<(u32, &'a str), FsError> {
        let (parent_path, name) = split_parent(path);
        if name.is_empty() {
            return Err(FsError::InvalidName);
        }
        let parent = if parent_path.is_empty() {
            cwd
        } else {
            self.resolve(cwd, parent_path)?
        };
        self.read_dir_inode(parent)?;
        Ok((parent, name))
    }

    pub fn path_of(&mut self, dir: u32) -> Result<String, FsError> {
        let mut names = Vec::new();
        let mut current = dir;
        for _ in 0..self.sb.inode_count {
            if current == self.sb.root_inode {
                return Ok(join_path(&names));
            }
            let parent = self.find_entry(current, "..")?;
            names.push(self.name_in(parent, current)?);
            current = parent;
        }
        Err(FsError::Corrupted)
    }

    fn name_in(&mut self, dir: u32, child: u32) -> Result<String, FsError> {
        for entry in self.read_dir(dir)? {
            if entry.inode() == child && entry.name() != "." && entry.name() != ".." {
                return Ok(String::from(entry.name()));
            }
        }
        Err(FsError::Corrupted)
    }
}

fn join_path(names: &[String]) -> String {
    if names.is_empty() {
        return String::from("/");
    }
    let mut path = String::new();
    for name in names.iter().rev() {
        path.push('/');
        path.push_str(name);
    }
    path
}

fn split_parent(path: &str) -> (&str, &str) {
    let path = path.trim_end_matches('/');
    match path.rfind('/') {
        Some(index) => (&path[..index + 1], &path[index + 1..]),
        None => ("", path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ROOT_INODE;
    use crate::filesystem::testing::*;

    #[test]
    fn split_parent_cases() {
        assert_eq!(split_parent("a"), ("", "a"));
        assert_eq!(split_parent("/a"), ("/", "a"));
        assert_eq!(split_parent("a/b"), ("a/", "b"));
        assert_eq!(split_parent("a/b//"), ("a/", "b"));
        assert_eq!(split_parent("//a"), ("//", "a"));
        assert_eq!(split_parent("/"), ("", ""));
        assert_eq!(split_parent(""), ("", ""));
    }

    #[test]
    fn resolve_absolute_and_relative() {
        let Tree { mut fs, a, b, f, g } = tree();
        assert_eq!(fs.resolve(b, "/"), Ok(ROOT_INODE));
        assert_eq!(fs.resolve(b, "/a"), Ok(a));
        assert_eq!(fs.resolve(b, "/a/b"), Ok(b));
        assert_eq!(fs.resolve(b, "/g"), Ok(g));
        assert_eq!(fs.resolve(ROOT_INODE, "a"), Ok(a));
        assert_eq!(fs.resolve(ROOT_INODE, "a/f"), Ok(f));
        assert_eq!(fs.resolve(a, "b"), Ok(b));
    }

    #[test]
    fn resolve_dots_and_slashes() {
        let Tree { mut fs, a, b, f, g } = tree();
        assert_eq!(fs.resolve(a, "."), Ok(a));
        assert_eq!(fs.resolve(a, "./b"), Ok(b));
        assert_eq!(fs.resolve(b, ".."), Ok(a));
        assert_eq!(fs.resolve(b, "../.."), Ok(ROOT_INODE));
        assert_eq!(fs.resolve(b, "../../g"), Ok(g));
        assert_eq!(fs.resolve(b, "/.."), Ok(ROOT_INODE));
        assert_eq!(fs.resolve(ROOT_INODE, "//a///b/"), Ok(b));
        assert_eq!(fs.resolve(ROOT_INODE, "a/./b/../f"), Ok(f));
    }

    #[test]
    fn resolve_errors() {
        let Tree { mut fs, a, f, .. } = tree();
        assert_eq!(fs.resolve(a, ""), Err(FsError::NotFound));
        assert_eq!(fs.resolve(a, "zzz"), Err(FsError::NotFound));
        assert_eq!(fs.resolve(a, "/zzz/b"), Err(FsError::NotFound));
        assert_eq!(fs.resolve(a, "f/"), Err(FsError::NotADirectory));
        assert_eq!(fs.resolve(a, "f/x"), Err(FsError::NotADirectory));
        assert_eq!(fs.resolve(f, "x"), Err(FsError::NotADirectory));
    }

    #[test]
    fn resolve_after_remount() {
        let Tree { fs, b, .. } = tree();
        let mut fs = FileSystem::mount(fs.unmount()).unwrap();
        assert_eq!(fs.resolve(ROOT_INODE, "/a/b"), Ok(b));
    }

    #[test]
    fn resolve_parent_cases() {
        let Tree { mut fs, a, b, .. } = tree();
        assert_eq!(fs.resolve_parent(a, "new"), Ok((a, "new")));
        assert_eq!(fs.resolve_parent(b, "/new"), Ok((ROOT_INODE, "new")));
        assert_eq!(fs.resolve_parent(ROOT_INODE, "/a/b/new"), Ok((b, "new")));
        assert_eq!(fs.resolve_parent(ROOT_INODE, "a/b/"), Ok((a, "b")));
        assert_eq!(fs.resolve_parent(b, "../new"), Ok((a, "new")));
        assert_eq!(fs.resolve_parent(ROOT_INODE, "a/.."), Ok((a, "..")));
    }

    #[test]
    fn resolve_parent_errors() {
        let Tree { mut fs, a, f, .. } = tree();
        assert_eq!(fs.resolve_parent(a, "/"), Err(FsError::InvalidName));
        assert_eq!(fs.resolve_parent(a, ""), Err(FsError::InvalidName));
        assert_eq!(fs.resolve_parent(a, "zzz/x"), Err(FsError::NotFound));
        assert_eq!(fs.resolve_parent(a, "f/x"), Err(FsError::NotADirectory));
        assert_eq!(fs.resolve_parent(f, "x"), Err(FsError::NotADirectory));
    }

    #[test]
    fn path_of_directories() {
        let Tree { mut fs, a, b, .. } = tree();
        assert_eq!(fs.path_of(ROOT_INODE), Ok(String::from("/")));
        assert_eq!(fs.path_of(a), Ok(String::from("/a")));
        assert_eq!(fs.path_of(b), Ok(String::from("/a/b")));

        let mut fs = remount(fs);
        assert_eq!(fs.path_of(b), Ok(String::from("/a/b")));
    }

    #[test]
    fn path_of_follows_rename() {
        let Tree { mut fs, b, .. } = tree();
        fs.rename(ROOT_INODE, "/a", "/docs").unwrap();
        assert_eq!(fs.path_of(b), Ok(String::from("/docs/b")));
        fs.rename(ROOT_INODE, "/docs/b", "/top").unwrap();
        assert_eq!(fs.path_of(b), Ok(String::from("/top")));
    }

    #[test]
    fn path_of_errors() {
        let Tree {
            mut fs, a, b, f, ..
        } = tree();
        assert_eq!(fs.path_of(f), Err(FsError::NotADirectory));

        fs.remove_entry(a, "b").unwrap();
        assert_eq!(fs.path_of(b), Err(FsError::Corrupted));
    }

    #[test]
    fn path_of_stops_on_loop() {
        let Tree { mut fs, a, b, .. } = tree();
        fs.set_parent(a, b).unwrap();
        fs.add_entry(b, "x", a).unwrap();
        assert_eq!(fs.path_of(b), Err(FsError::Corrupted));
    }
}
