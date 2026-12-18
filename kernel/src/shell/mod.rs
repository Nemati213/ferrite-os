mod commands;

use crate::disk::AtaDisk;
use crate::{console, keyboard, status};
use alloc::string::String;
use fs::{FileSystem, FsError, ROOT_INODE};

const MAX_LINE_LENGTH: usize = 256;

pub struct Shell {
    pub fs: Option<FileSystem<AtaDisk>>,
    pub cwd: u32,
}

pub fn run(fs: Option<FileSystem<AtaDisk>>) -> ! {
    let mut shell = Shell {
        fs,
        cwd: ROOT_INODE,
    };
    loop {
        shell.update_status();
        shell.print_prompt();
        let line = read_line();
        let (command, args) = split_word(&line);
        if command.is_empty() {
            continue;
        }
        match commands::find(command) {
            Some(found) => (found.run)(&mut shell, args),
            None => print_error!("unknown command: {}, type help for the list", command),
        }
    }
}

impl Shell {
    fn update_status(&mut self) {
        let usage = match &mut self.fs {
            Some(fs) => fs.usage().ok(),
            None => None,
        };
        status::set_disk_usage(usage);
    }

    fn print_prompt(&mut self) {
        match &mut self.fs {
            Some(fs) => match fs.path_of(self.cwd) {
                Ok(path) => print_color!(console::GREEN, "ferrite:{}> ", path),
                Err(_) => print_color!(console::GREEN, "ferrite:?> "),
            },
            None => print_color!(console::GREEN, "ferrite> "),
        }
    }
}

pub fn mounted(shell: &mut Shell) -> Option<&mut FileSystem<AtaDisk>> {
    if shell.fs.is_none() {
        print_error!("file system is not mounted, run format to create it");
    }
    shell.fs.as_mut()
}

pub fn open_or_create(
    fs: &mut FileSystem<AtaDisk>,
    cwd: u32,
    path: &str,
) -> Result<(u32, bool), FsError> {
    match fs.resolve(cwd, path) {
        Ok(number) => Ok((number, false)),
        Err(FsError::NotFound) => {
            let number = fs.create_file(cwd, path)?;
            Ok((number, true))
        }
        Err(error) => Err(error),
    }
}

pub fn split_word(text: &str) -> (&str, &str) {
    let text = text.trim_start();
    match text.find(' ') {
        Some(index) => (&text[..index], text[index + 1..].trim_start()),
        None => (text, ""),
    }
}

fn read_line() -> String {
    let mut line = String::new();
    loop {
        let c = keyboard::read_char();
        match c {
            '\n' => {
                println!();
                return line;
            }
            '\x08' => {
                if line.pop().is_some() {
                    print!("\x08");
                }
            }
            '\t' => {}
            _ => {
                if line.len() < MAX_LINE_LENGTH {
                    line.push(c);
                    print!("{}", c);
                }
            }
        }
    }
}
