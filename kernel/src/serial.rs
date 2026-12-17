use core::fmt;
use spin::Mutex;
use x86_64::instructions::interrupts;
use x86_64::instructions::port::Port;

const COM1: u16 = 0x3F8;
const LINE_STATUS_TX_EMPTY: u8 = 0x20;

static COM1_PORT: Mutex<SerialPort> = Mutex::new(SerialPort::new(COM1));

struct SerialPort {
    data: Port<u8>,
    int_enable: Port<u8>,
    fifo_ctrl: Port<u8>,
    line_ctrl: Port<u8>,
    modem_ctrl: Port<u8>,
    line_status: Port<u8>,
}

impl SerialPort {
    const fn new(base: u16) -> SerialPort {
        SerialPort {
            data: Port::new(base),
            int_enable: Port::new(base + 1),
            fifo_ctrl: Port::new(base + 2),
            line_ctrl: Port::new(base + 3),
            modem_ctrl: Port::new(base + 4),
            line_status: Port::new(base + 5),
        }
    }

    fn init(&mut self) {
        unsafe {
            self.int_enable.write(0x00);
            self.line_ctrl.write(0x80);
            self.data.write(0x03);
            self.int_enable.write(0x00);
            self.line_ctrl.write(0x03);
            self.fifo_ctrl.write(0xC7);
            self.modem_ctrl.write(0x0B);
        }
    }

    fn send(&mut self, byte: u8) {
        unsafe {
            while self.line_status.read() & LINE_STATUS_TX_EMPTY == 0 {
                core::hint::spin_loop();
            }
            self.data.write(byte);
        }
    }
}

impl fmt::Write for SerialPort {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for byte in s.bytes() {
            if byte == b'\n' {
                self.send(b'\r');
            }
            self.send(byte);
        }
        Ok(())
    }
}

pub fn init() {
    COM1_PORT.lock().init();
}

#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    use core::fmt::Write;
    interrupts::without_interrupts(|| {
        let _ = COM1_PORT.lock().write_fmt(args);
    });
}

pub fn print_emergency(args: fmt::Arguments) {
    use core::fmt::Write;
    if let Some(mut port) = COM1_PORT.try_lock() {
        let _ = port.write_fmt(args);
    }
}

macro_rules! serial_print {
    ($($arg:tt)*) => {
        $crate::serial::_print(format_args!($($arg)*))
    };
}

macro_rules! serial_println {
    () => {
        serial_print!("\n")
    };
    ($($arg:tt)*) => {
        serial_print!("{}\n", format_args!($($arg)*))
    };
}
