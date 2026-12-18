use alloc::string::String;
use alloc::vec::Vec;

pub struct Text {
    pub lines: Vec<Vec<char>>,
    pub line: usize,
    pub column: usize,
}

impl Text {
    pub fn new(content: &str) -> Text {
        let mut lines = Vec::new();
        for line in content.split('\n') {
            lines.push(line.chars().collect());
        }
        Text {
            lines,
            line: 0,
            column: 0,
        }
    }

    pub fn content(&self) -> String {
        let mut content = String::new();
        for (i, line) in self.lines.iter().enumerate() {
            if i > 0 {
                content.push('\n');
            }
            for c in line {
                content.push(*c);
            }
        }
        content
    }

    pub fn size(&self) -> usize {
        let mut size = self.lines.len() - 1;
        for line in &self.lines {
            for c in line {
                size += c.len_utf8();
            }
        }
        size
    }

    pub fn finish_last_line(&mut self) {
        if let Some(last) = self.lines.last()
            && !last.is_empty()
        {
            self.lines.push(Vec::new());
        }
    }

    pub fn insert(&mut self, c: char) {
        self.lines[self.line].insert(self.column, c);
        self.column += 1;
    }

    pub fn new_line(&mut self) {
        let rest = self.lines[self.line].split_off(self.column);
        self.lines.insert(self.line + 1, rest);
        self.line += 1;
        self.column = 0;
    }

    pub fn backspace(&mut self) -> bool {
        if self.column > 0 {
            self.column -= 1;
            self.lines[self.line].remove(self.column);
            return true;
        }
        if self.line == 0 {
            return false;
        }
        let mut current = self.lines.remove(self.line);
        self.line -= 1;
        self.column = self.lines[self.line].len();
        self.lines[self.line].append(&mut current);
        true
    }

    pub fn delete(&mut self) -> bool {
        if self.column < self.lines[self.line].len() {
            self.lines[self.line].remove(self.column);
            return true;
        }
        if self.line + 1 == self.lines.len() {
            return false;
        }
        let mut next = self.lines.remove(self.line + 1);
        self.lines[self.line].append(&mut next);
        true
    }

    pub fn left(&mut self) {
        if self.column > 0 {
            self.column -= 1;
        } else if self.line > 0 {
            self.line -= 1;
            self.end();
        }
    }

    pub fn right(&mut self) {
        if self.column < self.lines[self.line].len() {
            self.column += 1;
        } else if self.line + 1 < self.lines.len() {
            self.line += 1;
            self.home();
        }
    }

    pub fn up(&mut self, count: usize) {
        self.line = self.line.saturating_sub(count);
        self.fix_column();
    }

    pub fn down(&mut self, count: usize) {
        self.line = (self.line + count).min(self.lines.len() - 1);
        self.fix_column();
    }

    pub fn home(&mut self) {
        self.column = 0;
    }

    pub fn end(&mut self) {
        self.column = self.lines[self.line].len();
    }

    fn fix_column(&mut self) {
        self.column = self.column.min(self.lines[self.line].len());
    }
}
