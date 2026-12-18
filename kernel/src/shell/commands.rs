use super::{Shell, mounted, open_or_create, read_line, split_word};
use crate::apps::{self, APPS};
use crate::ata::{self, SECTOR_SIZE};
use crate::disk::{AtaDisk, format_and_mount};
use crate::memory::frames::FRAME_SIZE;
use crate::{console, memory, power, timer};
use alloc::string::String;
use fs::{BLOCK_SIZE, FsError, InodeKind, ROOT_INODE, Stat};

pub struct Command {
    pub name: &'static str,
    pub usage: &'static str,
    pub description: &'static str,
    pub run: fn(&mut Shell, &str),
}

static COMMANDS: &[Command] = &[
    Command {
        name: "help",
        usage: "help",
        description: "list commands",
        run: help,
    },
    Command {
        name: "echo",
        usage: "echo <text>",
        description: "print text",
        run: echo,
    },
    Command {
        name: "clear",
        usage: "clear",
        description: "clear the screen",
        run: clear,
    },
    Command {
        name: "uptime",
        usage: "uptime",
        description: "time since boot",
        run: uptime,
    },
    Command {
        name: "mem",
        usage: "mem",
        description: "heap and physical memory usage",
        run: mem,
    },
    Command {
        name: "disk",
        usage: "disk",
        description: "disk model and size",
        run: disk,
    },
    Command {
        name: "pwd",
        usage: "pwd",
        description: "print the current directory",
        run: pwd,
    },
    Command {
        name: "cd",
        usage: "cd [path]",
        description: "change the current directory",
        run: cd,
    },
    Command {
        name: "ls",
        usage: "ls [path]",
        description: "list a directory",
        run: ls,
    },
    Command {
        name: "mkdir",
        usage: "mkdir <path>",
        description: "create a directory",
        run: mkdir,
    },
    Command {
        name: "touch",
        usage: "touch <path>",
        description: "create an empty file",
        run: touch,
    },
    Command {
        name: "cat",
        usage: "cat <path>",
        description: "print a file",
        run: cat,
    },
    Command {
        name: "write",
        usage: "write <path> <text>",
        description: "replace file contents with text",
        run: write,
    },
    Command {
        name: "append",
        usage: "append <path> <text>",
        description: "add text to the end of a file",
        run: append,
    },
    Command {
        name: "rm",
        usage: "rm <path>",
        description: "remove a file",
        run: rm,
    },
    Command {
        name: "rmdir",
        usage: "rmdir <path>",
        description: "remove an empty directory",
        run: rmdir,
    },
    Command {
        name: "mv",
        usage: "mv <from> <to>",
        description: "rename or move a file or directory",
        run: mv,
    },
    Command {
        name: "stat",
        usage: "stat <path>",
        description: "show file type, size and inode",
        run: stat,
    },
    Command {
        name: "df",
        usage: "df",
        description: "show free disk space",
        run: df,
    },
    Command {
        name: "format",
        usage: "format",
        description: "erase the disk and create an empty file system",
        run: format_disk,
    },
    Command {
        name: "run",
        usage: "run [app] [args]",
        description: "start an application, without a name list them",
        run: run_app,
    },
    Command {
        name: "reboot",
        usage: "reboot",
        description: "restart the computer",
        run: reboot,
    },
    Command {
        name: "halt",
        usage: "halt",
        description: "stop the system",
        run: halt,
    },
];

pub fn find(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|command| command.name == name)
}

fn help(_shell: &mut Shell, _args: &str) {
    println!("Commands:");
    for command in COMMANDS {
        println!("  {:<22} {}", command.usage, command.description);
    }
}

fn echo(_shell: &mut Shell, args: &str) {
    println!("{}", args);
}

fn clear(_shell: &mut Shell, _args: &str) {
    console::clear();
}

fn uptime(_shell: &mut Shell, _args: &str) {
    println!("up {} ({} ticks)", timer::uptime_text(), timer::ticks());
}

fn mem(_shell: &mut Shell, _args: &str) {
    let stats = memory::stats();
    println!(
        "heap:   {} KiB total, {} bytes used, {} bytes free",
        stats.heap_size / 1024,
        stats.heap_used,
        stats.heap_free
    );
    println!(
        "frames: {} of {} free ({} of {} KiB)",
        stats.free_frames,
        stats.total_frames,
        stats.free_frames * FRAME_SIZE / 1024,
        stats.total_frames * FRAME_SIZE / 1024
    );
}

fn disk(_shell: &mut Shell, _args: &str) {
    match ata::info() {
        Some(info) => {
            println!("model:   {}", info.model);
            println!("sectors: {} of {} bytes", info.sectors, SECTOR_SIZE);
            println!(
                "size:    {} KiB",
                info.sectors as usize * SECTOR_SIZE / 1024
            );
        }
        None => print_error!("disk not found"),
    }
}

fn pwd(shell: &mut Shell, _args: &str) {
    let cwd = shell.cwd;
    let fs = match mounted(shell) {
        Some(fs) => fs,
        None => return,
    };
    match fs.path_of(cwd) {
        Ok(path) => println!("{}", path),
        Err(error) => print_error!("pwd: {}", error),
    }
}

fn cd(shell: &mut Shell, args: &str) {
    let (path, rest) = split_word(args);
    if !rest.trim().is_empty() {
        println!("usage: cd [path]");
        return;
    }
    let path = if path.is_empty() { "/" } else { path };
    let cwd = shell.cwd;
    let fs = match mounted(shell) {
        Some(fs) => fs,
        None => return,
    };
    let number = match fs.resolve(cwd, path) {
        Ok(number) => number,
        Err(error) => {
            report("cd", path, error);
            return;
        }
    };
    match fs.stat(number) {
        Ok(stat) if stat.kind == InodeKind::Dir => shell.cwd = number,
        Ok(_) => report("cd", path, FsError::NotADirectory),
        Err(error) => report("cd", path, error),
    }
}

fn report(command: &str, path: &str, error: FsError) {
    print_error!("{}: {}: {}", command, path, error);
}

fn one_path<'a>(args: &'a str, usage: &str) -> Option<&'a str> {
    let (path, rest) = split_word(args);
    if path.is_empty() || !rest.trim().is_empty() {
        println!("usage: {}", usage);
        return None;
    }
    Some(path)
}

fn path_and_text<'a>(args: &'a str, usage: &str) -> Option<(&'a str, &'a str)> {
    let (path, text) = split_word(args);
    if path.is_empty() || text.is_empty() {
        println!("usage: {}", usage);
        return None;
    }
    Some((path, text))
}

fn ls(shell: &mut Shell, args: &str) {
    let (path, rest) = split_word(args);
    if !rest.trim().is_empty() {
        println!("usage: ls [path]");
        return;
    }
    let path = if path.is_empty() { "." } else { path };
    let cwd = shell.cwd;
    let fs = match mounted(shell) {
        Some(fs) => fs,
        None => return,
    };
    let number = match fs.resolve(cwd, path) {
        Ok(number) => number,
        Err(error) => {
            report("ls", path, error);
            return;
        }
    };
    let stat = match fs.stat(number) {
        Ok(stat) => stat,
        Err(error) => {
            report("ls", path, error);
            return;
        }
    };
    if stat.kind != InodeKind::Dir {
        print_entry(path, &stat);
        return;
    }
    let entries = match fs.read_dir(number) {
        Ok(entries) => entries,
        Err(error) => {
            report("ls", path, error);
            return;
        }
    };
    for entry in entries {
        if entry.name() == "." || entry.name() == ".." {
            continue;
        }
        match fs.stat(entry.inode()) {
            Ok(stat) => print_entry(entry.name(), &stat),
            Err(error) => report("ls", entry.name(), error),
        }
    }
}

fn print_entry(name: &str, stat: &Stat) {
    let kind = match stat.kind {
        InodeKind::Dir => "dir",
        InodeKind::File => "file",
        InodeKind::Free => "?",
    };
    let color = match stat.kind {
        InodeKind::Dir => console::BLUE,
        _ => console::WHITE,
    };
    print!("{:<4} {:>6}  ", kind, stat.size);
    print_color!(color, "{}\n", name);
}

fn mkdir(shell: &mut Shell, args: &str) {
    let path = match one_path(args, "mkdir <path>") {
        Some(path) => path,
        None => return,
    };
    let cwd = shell.cwd;
    let fs = match mounted(shell) {
        Some(fs) => fs,
        None => return,
    };
    if let Err(error) = fs.mkdir(cwd, path) {
        report("mkdir", path, error);
    }
}

fn touch(shell: &mut Shell, args: &str) {
    let path = match one_path(args, "touch <path>") {
        Some(path) => path,
        None => return,
    };
    let cwd = shell.cwd;
    let fs = match mounted(shell) {
        Some(fs) => fs,
        None => return,
    };
    match fs.create_file(cwd, path) {
        Ok(_) => {}
        Err(FsError::AlreadyExists) => {}
        Err(error) => report("touch", path, error),
    }
}

fn cat(shell: &mut Shell, args: &str) {
    let path = match one_path(args, "cat <path>") {
        Some(path) => path,
        None => return,
    };
    let cwd = shell.cwd;
    let fs = match mounted(shell) {
        Some(fs) => fs,
        None => return,
    };
    let number = match fs.resolve(cwd, path) {
        Ok(number) => number,
        Err(error) => {
            report("cat", path, error);
            return;
        }
    };
    let data = match fs.read_file(number) {
        Ok(data) => data,
        Err(error) => {
            report("cat", path, error);
            return;
        }
    };
    let text = String::from_utf8_lossy(&data);
    print!("{}", text);
    if !text.is_empty() && !text.ends_with('\n') {
        println!();
    }
}

fn write(shell: &mut Shell, args: &str) {
    let (path, text) = match path_and_text(args, "write <path> <text>") {
        Some(pair) => pair,
        None => return,
    };
    let cwd = shell.cwd;
    let fs = match mounted(shell) {
        Some(fs) => fs,
        None => return,
    };
    let (number, created) = match open_or_create(fs, cwd, path) {
        Ok(pair) => pair,
        Err(error) => {
            report("write", path, error);
            return;
        }
    };
    let mut data = String::from(text);
    data.push('\n');
    if let Err(error) = fs.write_file(number, data.as_bytes()) {
        report("write", path, error);
        if created && let Err(error) = fs.remove_file(cwd, path) {
            report("write", path, error);
        }
    }
}

fn append(shell: &mut Shell, args: &str) {
    let (path, text) = match path_and_text(args, "append <path> <text>") {
        Some(pair) => pair,
        None => return,
    };
    let cwd = shell.cwd;
    let fs = match mounted(shell) {
        Some(fs) => fs,
        None => return,
    };
    let number = match fs.resolve(cwd, path) {
        Ok(number) => number,
        Err(error) => {
            report("append", path, error);
            return;
        }
    };
    let mut data = String::from(text);
    data.push('\n');
    if let Err(error) = fs.append_file(number, data.as_bytes()) {
        report("append", path, error);
    }
}

fn rm(shell: &mut Shell, args: &str) {
    let path = match one_path(args, "rm <path>") {
        Some(path) => path,
        None => return,
    };
    let cwd = shell.cwd;
    let fs = match mounted(shell) {
        Some(fs) => fs,
        None => return,
    };
    if let Err(error) = fs.remove_file(cwd, path) {
        report("rm", path, error);
    }
}

fn rmdir(shell: &mut Shell, args: &str) {
    let path = match one_path(args, "rmdir <path>") {
        Some(path) => path,
        None => return,
    };
    let cwd = shell.cwd;
    let fs = match mounted(shell) {
        Some(fs) => fs,
        None => return,
    };
    if fs.resolve(cwd, path) == Ok(cwd) {
        print_error!("rmdir: {}: cannot remove the current directory", path);
        return;
    }
    if let Err(error) = fs.remove_dir(cwd, path) {
        report("rmdir", path, error);
    }
}

fn mv(shell: &mut Shell, args: &str) {
    let (from, rest) = split_word(args);
    let (to, extra) = split_word(rest);
    if from.is_empty() || to.is_empty() || !extra.trim().is_empty() {
        println!("usage: mv <from> <to>");
        return;
    }
    let cwd = shell.cwd;
    let fs = match mounted(shell) {
        Some(fs) => fs,
        None => return,
    };
    if let Err(error) = fs.rename(cwd, from, to) {
        print_error!("mv: {} -> {}: {}", from, to, error);
    }
}

fn stat(shell: &mut Shell, args: &str) {
    let path = match one_path(args, "stat <path>") {
        Some(path) => path,
        None => return,
    };
    let cwd = shell.cwd;
    let fs = match mounted(shell) {
        Some(fs) => fs,
        None => return,
    };
    let number = match fs.resolve(cwd, path) {
        Ok(number) => number,
        Err(error) => {
            report("stat", path, error);
            return;
        }
    };
    let stat = match fs.stat(number) {
        Ok(stat) => stat,
        Err(error) => {
            report("stat", path, error);
            return;
        }
    };
    let kind = match stat.kind {
        InodeKind::Dir => "directory",
        InodeKind::File => "file",
        InodeKind::Free => "free",
    };
    println!("path:   {}", path);
    println!("type:   {}", kind);
    println!("inode:  {}", stat.inode);
    println!("size:   {} bytes", stat.size);
    println!("blocks: {} of {} bytes", stat.block_count, BLOCK_SIZE);
}

fn df(shell: &mut Shell, _args: &str) {
    let fs = match mounted(shell) {
        Some(fs) => fs,
        None => return,
    };
    let usage = match fs.usage() {
        Ok(usage) => usage,
        Err(error) => {
            print_error!("df: {}", error);
            return;
        }
    };
    let free_blocks = usage.total_blocks - usage.used_blocks;
    println!(
        "blocks: {} of {} used, {} free ({} KiB)",
        usage.used_blocks,
        usage.total_blocks,
        free_blocks,
        free_blocks as usize * BLOCK_SIZE / 1024
    );
    println!(
        "inodes: {} of {} used, {} free",
        usage.used_inodes,
        usage.total_inodes,
        usage.total_inodes - usage.used_inodes
    );
}

fn format_disk(shell: &mut Shell, _args: &str) {
    print!("all files will be erased, type yes to continue: ");
    let answer = read_line();
    if answer.trim() != "yes" {
        println!("format cancelled");
        return;
    }
    let disk = match shell.fs.take() {
        Some(fs) => fs.unmount(),
        None => match AtaDisk::open() {
            Some(disk) => disk,
            None => {
                print_error!("format: disk not found");
                return;
            }
        },
    };
    shell.cwd = ROOT_INODE;
    match format_and_mount(disk) {
        Ok(fs) => {
            shell.fs = Some(fs);
            println!("disk formatted");
        }
        Err(error) => print_error!("format: {}", error),
    }
}

fn run_app(shell: &mut Shell, args: &str) {
    let (name, app_args) = split_word(args);
    if name.is_empty() {
        println!("Applications:");
        for app in APPS {
            println!("  {:<22} {}", app.usage, app.description);
        }
        return;
    }
    match apps::find(name) {
        Some(app) => (app.run)(shell, app_args),
        None => print_error!("run: {}: no such application", name),
    }
}

fn reboot(_shell: &mut Shell, _args: &str) {
    println!("Rebooting...");
    power::reboot();
}

fn halt(_shell: &mut Shell, _args: &str) {
    println!("System halted, you can close the window");
    power::halt();
}
