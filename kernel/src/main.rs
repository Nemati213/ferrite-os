#![no_std]
#![no_main]

#[macro_use]
mod serial;
#[macro_use]
mod console;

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
    println!("kernel started");

    hlt_loop();
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    serial_println!("KERNEL PANIC: {}", info);
    console::print_panic(format_args!("\nKERNEL PANIC: {}\n", info));
    hlt_loop();
}

fn hlt_loop() -> ! {
    loop {
        x86_64::instructions::hlt();
    }
}
