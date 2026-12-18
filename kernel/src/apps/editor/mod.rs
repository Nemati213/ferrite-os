mod text;

use super::screen::{BAR_BACKGROUND, BAR_COLOR, Screen};
use crate::console::{self, BLACK, Color, RED, WHITE};
use crate::disk::AtaDisk;
use crate::keyboard::{self, Key};
use crate::shell::{Shell, mounted, open_or_create, split_word};
use crate::status;
use alloc::format;
use alloc::string::String;
use fs::{BLOCK_SIZE, DIRECT_BLOCKS, FileSystem};
use text::Text;

const MAX_SIZE: usize = DIRECT_BLOCKS * BLOCK_SIZE;
const TAB_SIZE: usize = 4;

const HELP: &str =
    "Ctrl+S: save   Esc: quit   Arrows, Home, End, PgUp, PgDn: move   Backspace, Del: erase";

enum Answer {
    Save,
    Discard,
    Cancel,
}

struct Editor {
    path: String,
    text: Text,
    screen: Screen,
    top: usize,
    left: usize,
    modified: bool,
    saved_size: Option<usize>,
    message: String,
    message_color: Color,
}

pub fn run(shell: &mut Shell, args: &str) {
    let (path, rest) = split_word(args);
    if path.is_empty() || !rest.trim().is_empty() {
        println!("usage: run edit <path>");
        return;
    }
    let screen = match Screen::new() {
        Some(screen) => screen,
        None => {
            print_error!("edit: no screen");
            return;
        }
    };
    let cwd = shell.cwd;
    let fs = match mounted(shell) {
        Some(fs) => fs,
        None => return,
    };
    let (number, created) = match open_or_create(fs, cwd, path) {
        Ok(pair) => pair,
        Err(error) => {
            print_error!("edit: {}: {}", path, error);
            return;
        }
    };
    let data = match fs.read_file(number) {
        Ok(data) => data,
        Err(error) => {
            print_error!("edit: {}: {}", path, error);
            return;
        }
    };
    let content = match String::from_utf8(data) {
        Ok(content) => content,
        Err(_) => {
            print_error!("edit: {}: not a text file", path);
            return;
        }
    };

    let mut editor = Editor::new(path, &content, screen);
    console::clear();
    editor.edit(fs, number);
    console::clear();

    match editor.saved_size {
        Some(size) => println!("edit: {}: saved, {} bytes", path, size),
        None if created => {
            if let Err(error) = fs.remove_file(cwd, path) {
                print_error!("edit: {}: {}", path, error);
            }
        }
        None => {}
    }
}

impl Editor {
    fn new(path: &str, content: &str, screen: Screen) -> Editor {
        Editor {
            path: String::from(path),
            text: Text::new(content),
            screen,
            top: 0,
            left: 0,
            modified: false,
            saved_size: None,
            message: String::from(HELP),
            message_color: BAR_COLOR,
        }
    }

    fn edit(&mut self, fs: &mut FileSystem<AtaDisk>, number: u32) {
        loop {
            self.draw();
            let key = keyboard::read_key();
            self.show_message(HELP, BAR_COLOR);
            match key {
                Key::Ctrl('s') => {
                    self.save(fs, number);
                }
                Key::Escape => {
                    if !self.modified {
                        return;
                    }
                    match self.ask_to_save() {
                        Answer::Save => {
                            if self.save(fs, number) {
                                return;
                            }
                        }
                        Answer::Discard => return,
                        Answer::Cancel => {}
                    }
                }
                _ => self.handle_key(key),
            }
        }
    }

    fn handle_key(&mut self, key: Key) {
        let page = self.text_rows();
        match key {
            Key::Char('\n') => {
                if self.has_room(1) {
                    self.text.new_line();
                    self.modified = true;
                }
            }
            Key::Char('\x08') => {
                if self.text.backspace() {
                    self.modified = true;
                }
            }
            Key::Char('\t') => {
                if self.has_room(TAB_SIZE) {
                    for _ in 0..TAB_SIZE {
                        self.text.insert(' ');
                    }
                    self.modified = true;
                }
            }
            Key::Char(c) => {
                if self.has_room(c.len_utf8()) {
                    self.text.insert(c);
                    self.modified = true;
                }
            }
            Key::Delete => {
                if self.text.delete() {
                    self.modified = true;
                }
            }
            Key::Left => self.text.left(),
            Key::Right => self.text.right(),
            Key::Up => self.text.up(1),
            Key::Down => self.text.down(1),
            Key::PageUp => self.text.up(page),
            Key::PageDown => self.text.down(page),
            Key::Home => self.text.home(),
            Key::End => self.text.end(),
            Key::Ctrl(_) | Key::Escape => {}
        }
    }

    fn has_room(&mut self, bytes: usize) -> bool {
        let final_new_line = 1;
        if self.text.size() + bytes + final_new_line > MAX_SIZE {
            self.show_message("The file is full", RED);
            return false;
        }
        true
    }

    fn save(&mut self, fs: &mut FileSystem<AtaDisk>, number: u32) -> bool {
        self.text.finish_last_line();
        let content = self.text.content();
        match fs.write_file(number, content.as_bytes()) {
            Ok(()) => {
                self.modified = false;
                self.saved_size = Some(content.len());
                let message = format!("Saved, {} bytes", content.len());
                self.show_message(&message, BAR_COLOR);
                status::set_disk_usage(fs.usage().ok());
                true
            }
            Err(error) => {
                let message = format!("Not saved: {}", error);
                self.show_message(&message, RED);
                false
            }
        }
    }

    fn ask_to_save(&mut self) -> Answer {
        self.show_message("Save changes? Y: yes, N: no, Esc: continue editing", RED);
        self.draw();
        let answer = loop {
            match keyboard::read_key() {
                Key::Char('y') | Key::Char('Y') => break Answer::Save,
                Key::Char('n') | Key::Char('N') => break Answer::Discard,
                Key::Escape => break Answer::Cancel,
                _ => {}
            }
        };
        self.show_message(HELP, BAR_COLOR);
        answer
    }

    fn show_message(&mut self, message: &str, color: Color) {
        self.message = String::from(message);
        self.message_color = color;
    }

    fn text_rows(&self) -> usize {
        self.screen.rows - 2
    }

    fn scroll_to_cursor(&mut self) {
        let text_rows = self.text_rows();
        if self.text.line < self.top {
            self.top = self.text.line;
        }
        if self.text.line >= self.top + text_rows {
            self.top = self.text.line + 1 - text_rows;
        }
        if self.text.column < self.left {
            self.left = self.text.column;
        }
        if self.text.column >= self.left + self.screen.columns {
            self.left = self.text.column + 1 - self.screen.columns;
        }
    }

    fn draw(&mut self) {
        self.scroll_to_cursor();

        let mark = if self.modified { " *" } else { "" };
        let header = format!(
            "{}{}   line {}, column {}   {} of {} bytes",
            self.path,
            mark,
            self.text.line + 1,
            self.text.column + 1,
            self.text.size(),
            MAX_SIZE
        );
        self.screen.draw_row(0, &header, BAR_COLOR, BAR_BACKGROUND);

        for i in 0..self.text_rows() {
            let visible = self.visible_part(self.top + i);
            self.screen.draw_row(i + 1, &visible, WHITE, BLACK);
        }

        let message = self.message.clone();
        self.screen.draw_row(
            self.screen.rows - 1,
            &message,
            self.message_color,
            BAR_BACKGROUND,
        );

        let column = self.text.column - self.left;
        let row = self.text.line - self.top + 1;
        self.screen.draw_cursor(column, row);
    }

    fn visible_part(&self, line: usize) -> String {
        match self.text.lines.get(line) {
            Some(line) => line
                .iter()
                .skip(self.left)
                .take(self.screen.columns)
                .collect(),
            None => String::new(),
        }
    }
}
