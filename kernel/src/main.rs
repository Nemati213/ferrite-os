#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

#[macro_use]
mod serial;
#[macro_use]
mod console;
mod gdt;
mod interrupts;
mod keyboard;
mod timer;

use bootloader_api::{BootInfo, entry_point};
use core::panic::PanicInfo;

entry_point!(kernel_main);

fn kernel_main(boot_info: &'static mut BootInfo) -> ! {
    serial::init();

    match boot_info.framebuffer.take() {
        Some(framebuffer) => console::init(framebuffer),
        None => serial_println!("No framebuffer, screen output is disabled"),
    }

    println!("Ferrite OS");

    gdt::init();
    interrupts::init();
    println!("[ok] GDT, TSS, IDT");

    interrupts::init_hardware();
    timer::init();
    interrupts::enable();
    println!("[ok] PIC, timer {} Hz, keyboard", timer::TICKS_PER_SECOND);

    print!("> ");
    loop {
        let c = keyboard::read_char();
        print!("{}", c);
        if c == '\n' {
            print!("> ");
        }
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    serial_println!("KERNEL PANIC: {}", info);
    console::print_panic(format_args!("\nKERNEL PANIC: {}\n", info));
    hlt_loop();
}

pub fn hlt_loop() -> ! {
    loop {
        x86_64::instructions::hlt();
    }
}
