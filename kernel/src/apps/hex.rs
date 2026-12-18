use super::screen::{BAR_BACKGROUND, BAR_COLOR, Screen};
use crate::console::{self, BLACK, BLUE, WHITE};
use crate::keyboard::{self, Key};
use crate::shell::{Shell, mounted, split_word};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

const BYTES_PER_LINE: usize = 16;
const OFFSET_WIDTH: usize = 10;
const HELP: &str = "Arrows, PgUp, PgDn, Home, End: scroll   Q or Esc: quit";

struct Viewer {
    path: String,
    data: Vec<u8>,
    screen: Screen,
    top: usize,
}

pub fn run(shell: &mut Shell, args: &str) {
    let (path, rest) = split_word(args);
    if path.is_empty() || !rest.trim().is_empty() {
        println!("usage: run hex <path>");
        return;
    }
    let screen = match Screen::new() {
        Some(screen) => screen,
        None => {
            print_error!("hex: no screen");
            return;
        }
    };
    let cwd = shell.cwd;
    let fs = match mounted(shell) {
        Some(fs) => fs,
        None => return,
    };
    let number = match fs.resolve(cwd, path) {
        Ok(number) => number,
        Err(error) => {
            print_error!("hex: {}: {}", path, error);
            return;
        }
    };
    let data = match fs.read_file(number) {
        Ok(data) => data,
        Err(error) => {
            print_error!("hex: {}: {}", path, error);
            return;
        }
    };

    let mut viewer = Viewer {
        path: String::from(path),
        data,
        screen,
        top: 0,
    };
    console::clear();
    viewer.view();
    console::clear();
}

impl Viewer {
    fn view(&mut self) {
        let page = self.screen.rows - 2;
        let line_count = self.data.len().div_ceil(BYTES_PER_LINE);
        let last_top = line_count.saturating_sub(page);
        loop {
            self.draw();
            match keyboard::read_key() {
                Key::Up => self.top = self.top.saturating_sub(1),
                Key::Down => self.top += 1,
                Key::PageUp => self.top = self.top.saturating_sub(page),
                Key::PageDown => self.top += page,
                Key::Home => self.top = 0,
                Key::End => self.top = last_top,
                Key::Char('q') | Key::Char('Q') | Key::Escape => return,
                _ => {}
            }
            self.top = self.top.min(last_top);
        }
    }

    fn draw(&mut self) {
        let header = format!("{}   {} bytes", self.path, self.data.len());
        self.screen.draw_row(0, &header, BAR_COLOR, BAR_BACKGROUND);

        let last_row = self.screen.rows - 1;
        for row in 1..last_row {
            let start = (self.top + row - 1) * BYTES_PER_LINE;
            self.draw_line(row, start);
        }
        self.screen
            .draw_row(last_row, HELP, BAR_COLOR, BAR_BACKGROUND);
    }

    fn draw_line(&mut self, row: usize, start: usize) {
        if start >= self.data.len() {
            self.screen.draw_row(row, "", WHITE, BLACK);
            return;
        }
        let end = (start + BYTES_PER_LINE).min(self.data.len());
        let offset = format!("{:08x}", start);
        let text = format_bytes(&self.data[start..end]);
        let columns = self.screen.columns;
        self.screen
            .draw_part(row, 0, OFFSET_WIDTH, &offset, BLUE, BLACK);
        self.screen
            .draw_part(row, OFFSET_WIDTH, columns, &text, WHITE, BLACK);
    }
}

fn format_bytes(bytes: &[u8]) -> String {
    let mut text = String::new();
    for i in 0..BYTES_PER_LINE {
        if i == BYTES_PER_LINE / 2 {
            text.push(' ');
        }
        match bytes.get(i) {
            Some(byte) => text.push_str(&format!("{:02x} ", byte)),
            None => text.push_str("   "),
        }
    }
    text.push_str(" |");
    for byte in bytes {
        if byte.is_ascii_graphic() || *byte == b' ' {
            text.push(*byte as char);
        } else {
            text.push('.');
        }
    }
    text.push('|');
    text
}
