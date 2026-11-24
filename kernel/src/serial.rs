//! Драйвер последовательного порта COM1 (микросхема UART 16550).
//!
//! QEMU перенаправляет COM1 в терминал, из которого его запустили
//! (`-serial stdio`), поэтому всё, что ядро пишет сюда, видно в консоли
//! Windows. Это самый простой способ отладочного вывода: он работает ещё до
//! того, как у нас появится вывод на экран.
//!
//! С портом общаемся через «порты ввода-вывода» процессора x86 — отдельное
//! адресное пространство, в которое пишут инструкцией `out` и читают `in`.

use core::fmt;
use spin::Mutex;
use x86_64::instructions::port::Port;

/// Базовый адрес COM1 в пространстве портов ввода-вывода.
const COM1: u16 = 0x3F8;

/// Бит «передатчик готов принять байт» в регистре состояния линии.
const LINE_STATUS_TX_EMPTY: u8 = 0x20;

/// Глобальный COM1. `Mutex` нужен, чтобы два участка кода не писали в порт
/// одновременно и не перемешали байты.
static COM1_PORT: Mutex<SerialPort> = Mutex::new(SerialPort::new(COM1));

/// Регистры UART: каждый — это порт по адресу «база + смещение».
struct SerialPort {
    data: Port<u8>,        // +0: байт для отправки (или младший байт делителя)
    int_enable: Port<u8>,  // +1: какие прерывания включены (или старший байт делителя)
    fifo_ctrl: Port<u8>,   // +2: управление буфером FIFO
    line_ctrl: Port<u8>,   // +3: формат кадра (биты данных, чётность, стоп-биты)
    modem_ctrl: Port<u8>,  // +4: управление линиями модема
    line_status: Port<u8>, // +5: состояние (готов ли передатчик и т. д.)
}

impl SerialPort {
    /// Только запоминает адреса регистров, с железом ещё не общается.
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

    /// Стандартная последовательность настройки UART 16550.
    fn init(&mut self) {
        // SAFETY: по адресам 0x3F8..0x3FD на PC находится COM1. Запись в эти
        // порты меняет только настройки UART и не затрагивает память ядра.
        unsafe {
            self.int_enable.write(0x00); // прерывания от порта не нужны
            self.line_ctrl.write(0x80); // DLAB = 1: регистры +0/+1 теперь задают делитель скорости
            self.data.write(0x03); //       делитель = 3 → 115200 / 3 = 38400 бод
            self.int_enable.write(0x00); // старший байт делителя = 0
            self.line_ctrl.write(0x03); // DLAB = 0; 8 бит данных, без чётности, 1 стоп-бит
            self.fifo_ctrl.write(0xC7); // включить и очистить FIFO
            self.modem_ctrl.write(0x0B); // включить линии DTR, RTS и OUT2
        }
    }

    /// Отправляет один байт: ждёт, пока передатчик освободится, и пишет байт.
    fn send(&mut self, byte: u8) {
        // SAFETY: читаем регистр состояния и пишем в регистр данных COM1 —
        // те же порты, что и в `init`.
        unsafe {
            while self.line_status.read() & LINE_STATUS_TX_EMPTY == 0 {
                core::hint::spin_loop();
            }
            self.data.write(byte);
        }
    }
}

/// Реализация трейта `fmt::Write` даёт нам форматированный вывод:
/// `write!(port, "x = {}", x)` сам превратит аргументы в строку
/// и вызовет `write_str`.
impl fmt::Write for SerialPort {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for byte in s.bytes() {
            // Терминалу Windows нужен перевод строки в виде "\r\n".
            if byte == b'\n' {
                self.send(b'\r');
            }
            self.send(byte);
        }
        Ok(())
    }
}

/// Настраивает COM1. Вызывается один раз в начале `kernel_main`.
pub fn init() {
    COM1_PORT.lock().init();
}

/// Используется макросами ниже; напрямую вызывать не нужно.
#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    use core::fmt::Write;
    // Наша `write_str` никогда не возвращает ошибку, поэтому результат игнорируем.
    let _ = COM1_PORT.lock().write_fmt(args);
}

/// Печать в COM1 — как `print!`, только в последовательный порт.
macro_rules! serial_print {
    ($($arg:tt)*) => {
        $crate::serial::_print(format_args!($($arg)*))
    };
}

/// Печать в COM1 с переводом строки — как `println!`.
macro_rules! serial_println {
    () => {
        serial_print!("\n")
    };
    ($($arg:tt)*) => {
        serial_print!("{}\n", format_args!($($arg)*))
    };
}
