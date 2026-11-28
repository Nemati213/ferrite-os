use super::frames::BootFrameAllocator;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use alloc::{format, vec};
use linked_list_allocator::LockedHeap;
use x86_64::VirtAddr;
use x86_64::structures::paging::mapper::MapToError;
use x86_64::structures::paging::{
    FrameAllocator, Mapper, OffsetPageTable, Page, PageTableFlags, Size4KiB,
};

pub const HEAP_START: u64 = 0x4444_4444_0000;
pub const HEAP_SIZE: u64 = 1024 * 1024;

const PAGE_SIZE: u64 = 4096;

#[global_allocator]
static ALLOCATOR: LockedHeap = LockedHeap::empty();

pub fn init(
    page_table: &mut OffsetPageTable,
    frame_allocator: &mut BootFrameAllocator,
) -> Result<(), MapToError<Size4KiB>> {
    let first_page: Page<Size4KiB> = Page::containing_address(VirtAddr::new(HEAP_START));
    let page_count = HEAP_SIZE / PAGE_SIZE;
    let flags = PageTableFlags::PRESENT | PageTableFlags::WRITABLE;

    for i in 0..page_count {
        let page = first_page + i;
        let frame = match frame_allocator.allocate_frame() {
            Some(frame) => frame,
            None => return Err(MapToError::FrameAllocationFailed),
        };
        let flush = unsafe { page_table.map_to(page, frame, flags, frame_allocator) }?;
        flush.flush();
    }

    let heap_bottom: *mut u8 = VirtAddr::new(HEAP_START).as_mut_ptr();
    unsafe {
        ALLOCATOR.lock().init(heap_bottom, HEAP_SIZE as usize);
    }

    Ok(())
}

pub fn used_bytes() -> u64 {
    ALLOCATOR.lock().used() as u64
}

pub fn free_bytes() -> u64 {
    ALLOCATOR.lock().free() as u64
}

pub fn check_allocations() {
    let boxed = Box::new(42u64);
    serial_println!("Box value {} at {:p}", *boxed, boxed);

    let mut numbers: Vec<u64> = Vec::new();
    for i in 0..1000 {
        numbers.push(i);
    }
    let mut sum = 0;
    for number in numbers.iter() {
        sum += number;
    }
    serial_println!("Vec of {} numbers, sum {}", numbers.len(), sum);

    let mut text = String::from("Ferrite");
    text.push_str(" OS");
    let message = format!("{} has a heap", text);
    serial_println!("String: {}", message);

    let mut freed_bytes = 0;
    for _ in 0..2000 {
        let block = vec![0u8; 1024];
        freed_bytes += block.len();
    }
    serial_println!(
        "Allocated and freed {} KiB in 1 KiB blocks",
        freed_bytes / 1024
    );

    let big = vec![1u8; 512 * 1024];
    serial_println!("Big Vec of {} KiB at {:p}", big.len() / 1024, big.as_ptr());
    serial_println!("Heap used while big Vec is alive: {} bytes", used_bytes());
}
