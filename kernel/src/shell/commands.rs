use super::split_word;
use crate::ata::{self, SECTOR_SIZE};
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
        name: "disk",
        usage: "disk",
        description: "disk model and size",
        run: disk,
    },
    Command {
        name: "disktest",
        usage: "disktest write|read N",
        description: "write or check a test pattern in sector N",
        run: disktest,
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

fn disk(_args: &str) {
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

fn disktest(args: &str) {
    let (action, number) = split_word(args);
    let lba = match number.trim().parse::<u32>() {
        Ok(lba) => lba,
        Err(_) => {
            println!("usage: disktest write|read N");
            return;
        }
    };
    match action {
        "write" => disktest_write(lba),
        "read" => disktest_read(lba),
        _ => println!("usage: disktest write|read N"),
    }
}

fn test_pattern(lba: u32, index: usize) -> u8 {
    ((lba as usize + index) % 256) as u8
}

fn disktest_write(lba: u32) {
    let mut buffer = [0u8; SECTOR_SIZE];
    for (index, byte) in buffer.iter_mut().enumerate() {
        *byte = test_pattern(lba, index);
    }
    match ata::write_sector(lba, &buffer) {
        Ok(()) => println!("pattern written to sector {}", lba),
        Err(error) => println!("write failed: {}", error),
    }
}

fn disktest_read(lba: u32) {
    let mut buffer = [0u8; SECTOR_SIZE];
    if let Err(error) = ata::read_sector(lba, &mut buffer) {
        println!("read failed: {}", error);
        return;
    }
    print!("first bytes:");
    for byte in &buffer[..16] {
        print!(" {:02x}", byte);
    }
    println!();
    for (index, byte) in buffer.iter().enumerate() {
        if *byte != test_pattern(lba, index) {
            println!("pattern mismatch at byte {}", index);
            return;
        }
    }
    println!("pattern ok in sector {}", lba);
}

fn reboot(_args: &str) {
    println!("Rebooting...");
    power::reboot();
}

fn halt(_args: &str) {
    println!("System halted, you can close the window");
    power::halt();
}
