#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

extern crate alloc;

#[macro_use]
mod serial;
#[macro_use]
mod console;
mod ata;
mod disk;
mod gdt;
mod interrupts;
mod keyboard;
mod memory;
mod power;
mod shell;
mod timer;

use bootloader_api::config::{BootloaderConfig, Mapping};
use bootloader_api::{BootInfo, entry_point};
use core::panic::PanicInfo;
use x86_64::VirtAddr;

static BOOTLOADER_CONFIG: BootloaderConfig = {
    let mut config = BootloaderConfig::new_default();
    config.mappings.physical_memory = Some(Mapping::Dynamic);
    config
};

entry_point!(kernel_main, config = &BOOTLOADER_CONFIG);

fn kernel_main(boot_info: &'static mut BootInfo) -> ! {
    serial::init();

    match boot_info.framebuffer.take() {
        Some(framebuffer) => console::init(framebuffer),
        None => serial_println!("No framebuffer, screen output is disabled"),
    }
    let boot_info: &'static BootInfo = boot_info;

    println!("Ferrite OS");

    gdt::init();
    interrupts::init();
    println!("[ok] GDT, TSS, IDT");

    memory::print_memory_map(&boot_info.memory_regions);

    let physical_memory_offset = match boot_info.physical_memory_offset.into_option() {
        Some(offset) => VirtAddr::new(offset),
        None => panic!("Bootloader did not map physical memory"),
    };
    let mut page_table = unsafe { memory::init(physical_memory_offset) };
    memory::print_level_4_usage(&page_table);
    println!(
        "[ok] paging: physical memory at {:#x}",
        physical_memory_offset.as_u64()
    );
    memory::check_translation(&page_table);

    let mut frame_allocator =
        unsafe { memory::frames::BootFrameAllocator::new(&boot_info.memory_regions) };
    if let Err(error) = memory::heap::init(&mut page_table, &mut frame_allocator) {
        panic!("Heap initialization failed: {:?}", error);
    }
    memory::heap::check_allocations();

    let stats = memory::stats();
    println!(
        "[ok] heap: {} KiB, used {} bytes, free {} bytes",
        stats.heap_size / 1024,
        stats.heap_used,
        stats.heap_free
    );
    println!(
        "[ok] frames: {} of {} free",
        stats.free_frames, stats.total_frames
    );

    interrupts::init_hardware();
    timer::init();
    interrupts::enable();
    println!("[ok] PIC, timer {} Hz, keyboard", timer::TICKS_PER_SECOND);

    match ata::init() {
        Ok(info) => println!(
            "[ok] disk: {}, {} sectors, {} KiB",
            info.model,
            info.sectors,
            info.sectors as usize * ata::SECTOR_SIZE / 1024
        ),
        Err(error) => println!("[fail] disk: {}", error),
    }

    let file_system = disk::mount();
    shell::run(file_system);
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
