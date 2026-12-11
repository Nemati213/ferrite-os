use super::{Shell, split_word};
use crate::ata::{self, SECTOR_SIZE};
use crate::disk::AtaDisk;
use crate::memory::frames::FRAME_SIZE;
use crate::{console, memory, power, timer};
use fs::{FileSystem, FsError, InodeKind};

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
    let ticks = timer::ticks();
    let seconds = ticks / timer::TICKS_PER_SECOND;
    let hours = seconds / 3600;
    let minutes = seconds / 60 % 60;
    println!(
        "up {:02}:{:02}:{:02} ({} ticks)",
        hours,
        minutes,
        seconds % 60,
        ticks
    );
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
        None => println!("disk not found"),
    }
}

fn mounted(shell: &mut Shell) -> Option<&mut FileSystem<AtaDisk>> {
    if shell.fs.is_none() {
        println!("file system is not mounted, run format to create it");
    }
    shell.fs.as_mut()
}

fn pwd(shell: &mut Shell, _args: &str) {
    let cwd = shell.cwd;
    let fs = match mounted(shell) {
        Some(fs) => fs,
        None => return,
    };
    match fs.path_of(cwd) {
        Ok(path) => println!("{}", path),
        Err(error) => println!("pwd: {}", error),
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
    println!("{}: {}: {}", command, path, error);
}

fn reboot(_shell: &mut Shell, _args: &str) {
    println!("Rebooting...");
    power::reboot();
}

fn halt(_shell: &mut Shell, _args: &str) {
    println!("System halted, you can close the window");
    power::halt();
}
