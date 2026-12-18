use crate::status;
use spin::Mutex;
use x86_64::instructions::interrupts;

const QUEUE_SIZE: usize = 128;

const RELEASED_BIT: u8 = 0x80;
const EXTENDED_PREFIX: u8 = 0xE0;

const KEY_ESCAPE: u8 = 0x01;
const KEY_BACKSPACE: u8 = 0x0E;
const KEY_TAB: u8 = 0x0F;
const KEY_ENTER: u8 = 0x1C;
const KEY_CTRL: u8 = 0x1D;
const KEY_LEFT_SHIFT: u8 = 0x2A;
const KEY_RIGHT_SHIFT: u8 = 0x36;
const KEY_SPACE: u8 = 0x39;
const KEY_CAPS_LOCK: u8 = 0x3A;

const EXTENDED_HOME: u8 = 0x47;
const EXTENDED_UP: u8 = 0x48;
const EXTENDED_PAGE_UP: u8 = 0x49;
const EXTENDED_LEFT: u8 = 0x4B;
const EXTENDED_RIGHT: u8 = 0x4D;
const EXTENDED_END: u8 = 0x4F;
const EXTENDED_DOWN: u8 = 0x50;
const EXTENDED_PAGE_DOWN: u8 = 0x51;
const EXTENDED_DELETE: u8 = 0x53;

#[derive(Clone, Copy)]
pub enum Key {
    Char(char),
    Ctrl(char),
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Delete,
    Escape,
}

static QUEUE: Mutex<ScancodeQueue> = Mutex::new(ScancodeQueue::new());
static DECODER: Mutex<Decoder> = Mutex::new(Decoder::new());

struct ScancodeQueue {
    buffer: [u8; QUEUE_SIZE],
    start: usize,
    len: usize,
}

impl ScancodeQueue {
    const fn new() -> ScancodeQueue {
        ScancodeQueue {
            buffer: [0; QUEUE_SIZE],
            start: 0,
            len: 0,
        }
    }

    fn push(&mut self, scancode: u8) {
        if self.len == QUEUE_SIZE {
            return;
        }
        let end = (self.start + self.len) % QUEUE_SIZE;
        self.buffer[end] = scancode;
        self.len += 1;
    }

    fn pop(&mut self) -> Option<u8> {
        if self.len == 0 {
            return None;
        }
        let scancode = self.buffer[self.start];
        self.start = (self.start + 1) % QUEUE_SIZE;
        self.len -= 1;
        Some(scancode)
    }
}

struct Decoder {
    left_shift: bool,
    right_shift: bool,
    ctrl: bool,
    caps_lock: bool,
    extended: bool,
}

impl Decoder {
    const fn new() -> Decoder {
        Decoder {
            left_shift: false,
            right_shift: false,
            ctrl: false,
            caps_lock: false,
            extended: false,
        }
    }

    fn process(&mut self, scancode: u8) -> Option<Key> {
        if scancode == EXTENDED_PREFIX {
            self.extended = true;
            return None;
        }
        if self.extended {
            self.extended = false;
            return self.process_extended(scancode);
        }

        let released = scancode & RELEASED_BIT != 0;
        let key = scancode & !RELEASED_BIT;

        match key {
            KEY_CTRL => {
                self.ctrl = !released;
                None
            }
            KEY_LEFT_SHIFT => {
                self.left_shift = !released;
                None
            }
            KEY_RIGHT_SHIFT => {
                self.right_shift = !released;
                None
            }
            KEY_CAPS_LOCK => {
                if !released {
                    self.caps_lock = !self.caps_lock;
                }
                None
            }
            _ if released => None,
            KEY_ESCAPE => Some(Key::Escape),
            KEY_ENTER => Some(Key::Char('\n')),
            KEY_BACKSPACE => Some(Key::Char('\x08')),
            KEY_TAB => Some(Key::Char('\t')),
            KEY_SPACE => Some(Key::Char(' ')),
            _ => {
                let c = self.printable(key)?;
                if self.ctrl {
                    Some(Key::Ctrl(c.to_ascii_lowercase()))
                } else {
                    Some(Key::Char(c))
                }
            }
        }
    }

    fn process_extended(&mut self, scancode: u8) -> Option<Key> {
        let released = scancode & RELEASED_BIT != 0;
        let key = scancode & !RELEASED_BIT;
        if key == KEY_CTRL {
            self.ctrl = !released;
            return None;
        }
        if released {
            return None;
        }
        match key {
            EXTENDED_UP => Some(Key::Up),
            EXTENDED_DOWN => Some(Key::Down),
            EXTENDED_LEFT => Some(Key::Left),
            EXTENDED_RIGHT => Some(Key::Right),
            EXTENDED_HOME => Some(Key::Home),
            EXTENDED_END => Some(Key::End),
            EXTENDED_PAGE_UP => Some(Key::PageUp),
            EXTENDED_PAGE_DOWN => Some(Key::PageDown),
            EXTENDED_DELETE => Some(Key::Delete),
            _ => None,
        }
    }

    fn printable(&self, key: u8) -> Option<char> {
        let (normal, shifted) = key_chars(key)?;
        let shift = self.left_shift || self.right_shift;
        if normal.is_ascii_lowercase() {
            if shift != self.caps_lock {
                return Some(shifted);
            }
            return Some(normal);
        }
        if shift { Some(shifted) } else { Some(normal) }
    }
}

fn key_chars(key: u8) -> Option<(char, char)> {
    let chars = match key {
        0x02 => ('1', '!'),
        0x03 => ('2', '@'),
        0x04 => ('3', '#'),
        0x05 => ('4', '$'),
        0x06 => ('5', '%'),
        0x07 => ('6', '^'),
        0x08 => ('7', '&'),
        0x09 => ('8', '*'),
        0x0A => ('9', '('),
        0x0B => ('0', ')'),
        0x0C => ('-', '_'),
        0x0D => ('=', '+'),
        0x10 => ('q', 'Q'),
        0x11 => ('w', 'W'),
        0x12 => ('e', 'E'),
        0x13 => ('r', 'R'),
        0x14 => ('t', 'T'),
        0x15 => ('y', 'Y'),
        0x16 => ('u', 'U'),
        0x17 => ('i', 'I'),
        0x18 => ('o', 'O'),
        0x19 => ('p', 'P'),
        0x1A => ('[', '{'),
        0x1B => (']', '}'),
        0x1E => ('a', 'A'),
        0x1F => ('s', 'S'),
        0x20 => ('d', 'D'),
        0x21 => ('f', 'F'),
        0x22 => ('g', 'G'),
        0x23 => ('h', 'H'),
        0x24 => ('j', 'J'),
        0x25 => ('k', 'K'),
        0x26 => ('l', 'L'),
        0x27 => (';', ':'),
        0x28 => ('\'', '"'),
        0x29 => ('`', '~'),
        0x2B => ('\\', '|'),
        0x2C => ('z', 'Z'),
        0x2D => ('x', 'X'),
        0x2E => ('c', 'C'),
        0x2F => ('v', 'V'),
        0x30 => ('b', 'B'),
        0x31 => ('n', 'N'),
        0x32 => ('m', 'M'),
        0x33 => (',', '<'),
        0x34 => ('.', '>'),
        0x35 => ('/', '?'),
        _ => return None,
    };
    Some(chars)
}

pub fn push_scancode(scancode: u8) {
    QUEUE.lock().push(scancode);
}

fn next_scancode() -> u8 {
    loop {
        interrupts::disable();
        let scancode = QUEUE.lock().pop();
        match scancode {
            Some(scancode) => {
                interrupts::enable();
                return scancode;
            }
            None => {
                interrupts::enable_and_hlt();
                status::update();
            }
        }
    }
}

pub fn read_key() -> Key {
    loop {
        let scancode = next_scancode();
        if let Some(key) = DECODER.lock().process(scancode) {
            return key;
        }
    }
}

pub fn read_char() -> char {
    loop {
        if let Key::Char(c) = read_key() {
            return c;
        }
    }
}

pub fn try_read_key() -> Option<Key> {
    loop {
        let scancode = interrupts::without_interrupts(|| QUEUE.lock().pop())?;
        if let Some(key) = DECODER.lock().process(scancode) {
            return Some(key);
        }
    }
}
