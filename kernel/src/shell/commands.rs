use crate::memory::frames::FRAME_SIZE;
use crate::{console, memory, power, timer};

pub struct Command {
    pub name: &'static str,
    pub usage: &'static str,
    pub description: &'static str,
    pub run: fn(&str),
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

fn help(_args: &str) {
    println!("Commands:");
    for command in COMMANDS {
        println!("  {:<22} {}", command.usage, command.description);
    }
}

fn echo(args: &str) {
    println!("{}", args);
}

fn clear(_args: &str) {
    console::clear();
}

fn uptime(_args: &str) {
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

fn mem(_args: &str) {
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

fn reboot(_args: &str) {
    println!("Rebooting...");
    power::reboot();
}

fn halt(_args: &str) {
    println!("System halted, you can close the window");
    power::halt();
}
