mod commands;

use crate::keyboard;
use alloc::string::String;

const PROMPT: &str = "ferrite> ";
const MAX_LINE_LENGTH: usize = 256;

pub fn run() -> ! {
    loop {
        print!("{}", PROMPT);
        let line = read_line();
        let (command, args) = split_word(&line);
        if command.is_empty() {
            continue;
        }
        match commands::find(command) {
            Some(found) => (found.run)(args),
            None => println!("unknown command: {}, type help for the list", command),
        }
    }
}

fn split_word(text: &str) -> (&str, &str) {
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
