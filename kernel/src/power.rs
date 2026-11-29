use x86_64::instructions::port::Port;
use x86_64::instructions::{hlt, interrupts};

const CONTROLLER_PORT: u16 = 0x64;
const INPUT_BUFFER_FULL: u8 = 0x02;
const RESET_CPU: u8 = 0xFE;
const WAIT_ATTEMPTS: u32 = 100_000;

pub fn reboot() -> ! {
    interrupts::disable();
    let mut controller: Port<u8> = Port::new(CONTROLLER_PORT);
    for _ in 0..WAIT_ATTEMPTS {
        let status = unsafe { controller.read() };
        if status & INPUT_BUFFER_FULL == 0 {
            break;
        }
    }
    unsafe {
        controller.write(RESET_CPU);
    }
    halt();
}

pub fn halt() -> ! {
    interrupts::disable();
    loop {
        hlt();
    }
}
