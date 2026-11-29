use bootloader_api::info::{MemoryRegion, MemoryRegionKind, MemoryRegions};
use core::sync::atomic::{AtomicU64, Ordering};
use x86_64::PhysAddr;
use x86_64::structures::paging::{FrameAllocator, PhysFrame, Size4KiB};

pub const FRAME_SIZE: u64 = 4096;

static TOTAL_FRAMES: AtomicU64 = AtomicU64::new(0);
static ALLOCATED_FRAMES: AtomicU64 = AtomicU64::new(0);

pub fn total_frames() -> u64 {
    TOTAL_FRAMES.load(Ordering::Relaxed)
}

pub fn free_frames() -> u64 {
    total_frames() - ALLOCATED_FRAMES.load(Ordering::Relaxed)
}

pub struct BootFrameAllocator {
    regions: &'static MemoryRegions,
    region_index: usize,
    next_address: u64,
}

impl BootFrameAllocator {
    pub unsafe fn new(regions: &'static MemoryRegions) -> BootFrameAllocator {
        let mut total = 0;
        for region in regions.iter() {
            if region.kind == MemoryRegionKind::Usable {
                let first = first_frame_address(region);
                let end = end_frame_address(region);
                if end > first {
                    total += (end - first) / FRAME_SIZE;
                }
            }
        }

        TOTAL_FRAMES.store(total, Ordering::Relaxed);
        ALLOCATED_FRAMES.store(0, Ordering::Relaxed);

        BootFrameAllocator {
            regions,
            region_index: 0,
            next_address: 0,
        }
    }
}

unsafe impl FrameAllocator<Size4KiB> for BootFrameAllocator {
    fn allocate_frame(&mut self) -> Option<PhysFrame<Size4KiB>> {
        while self.region_index < self.regions.len() {
            let region = &self.regions[self.region_index];

            if region.kind == MemoryRegionKind::Usable {
                if self.next_address == 0 {
                    self.next_address = first_frame_address(region);
                }
                if self.next_address + FRAME_SIZE <= end_frame_address(region) {
                    let frame = PhysFrame::containing_address(PhysAddr::new(self.next_address));
                    self.next_address += FRAME_SIZE;
                    ALLOCATED_FRAMES.fetch_add(1, Ordering::Relaxed);
                    return Some(frame);
                }
            }

            self.region_index += 1;
            self.next_address = 0;
        }
        None
    }
}

fn first_frame_address(region: &MemoryRegion) -> u64 {
    let start = region.start.div_ceil(FRAME_SIZE) * FRAME_SIZE;
    if start == 0 { FRAME_SIZE } else { start }
}

fn end_frame_address(region: &MemoryRegion) -> u64 {
    region.end / FRAME_SIZE * FRAME_SIZE
}
