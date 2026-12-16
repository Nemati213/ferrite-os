use super::frames::BootFrameAllocator;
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
