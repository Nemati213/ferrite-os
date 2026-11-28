use bootloader_api::info::{MemoryRegionKind, MemoryRegions};
use x86_64::registers::control::Cr3;
use x86_64::structures::paging::{OffsetPageTable, PageTable, PageTableFlags, Translate};
use x86_64::{PhysAddr, VirtAddr};

pub mod frames;
pub mod heap;

pub struct MemoryStats {
    pub total_frames: u64,
    pub free_frames: u64,
    pub heap_size: u64,
    pub heap_used: u64,
    pub heap_free: u64,
}

pub fn stats() -> MemoryStats {
    MemoryStats {
        total_frames: frames::total_frames(),
        free_frames: frames::free_frames(),
        heap_size: heap::HEAP_SIZE,
        heap_used: heap::used_bytes(),
        heap_free: heap::free_bytes(),
    }
}

pub unsafe fn init(physical_memory_offset: VirtAddr) -> OffsetPageTable<'static> {
    let (level_4_frame, _) = Cr3::read();
    let physical_address = level_4_frame.start_address().as_u64();
    let virtual_address = physical_memory_offset + physical_address;
    let table_pointer: *mut PageTable = virtual_address.as_mut_ptr();

    let level_4_table: &'static mut PageTable = unsafe { &mut *table_pointer };
    unsafe { OffsetPageTable::new(level_4_table, physical_memory_offset) }
}

pub fn translate(page_table: &OffsetPageTable, address: VirtAddr) -> Option<PhysAddr> {
    let indexes = [address.p4_index(), address.p3_index(), address.p2_index()];
    let mut table: &PageTable = page_table.level_4_table();

    for (level, index) in indexes.iter().enumerate() {
        let entry = &table[*index];
        if !entry.flags().contains(PageTableFlags::PRESENT) {
            return None;
        }

        if entry.flags().contains(PageTableFlags::HUGE_PAGE) {
            let page_size: u64 = match level {
                1 => 1024 * 1024 * 1024,
                2 => 2 * 1024 * 1024,
                _ => return None,
            };
            return Some(entry.addr() + address.as_u64() % page_size);
        }

        let next_table = page_table.phys_offset() + entry.addr().as_u64();
        table = unsafe { &*next_table.as_ptr::<PageTable>() };
    }

    let entry = &table[address.p1_index()];
    if !entry.flags().contains(PageTableFlags::PRESENT) {
        return None;
    }
    Some(entry.addr() + u64::from(address.page_offset()))
}

pub fn check_translation(page_table: &OffsetPageTable) {
    let local_variable: u64 = 0;
    let addresses = [
        VirtAddr::from_ptr(check_translation as *const ()),
        VirtAddr::from_ptr(&local_variable),
        page_table.phys_offset() + 0x1000u64,
        page_table.phys_offset() + 0x7fd_f123u64,
        VirtAddr::new(0),
    ];

    let mut all_match = true;
    for address in addresses {
        let ours = translate(page_table, address);
        let theirs = page_table.translate_addr(address);
        serial_println!("Translate {:#x} -> {:?}", address.as_u64(), ours);
        if ours != theirs {
            serial_println!("  MISMATCH: x86_64 crate says {:?}", theirs);
            all_match = false;
        }
    }

    if all_match {
        println!("[ok] address translation");
    } else {
        println!("[fail] address translation, see serial output");
    }
}

pub fn print_level_4_usage(page_table: &OffsetPageTable) {
    let mut used = 0;
    for entry in page_table.level_4_table().iter() {
        if !entry.is_unused() {
            used += 1;
        }
    }
    serial_println!("Level 4 page table: {} of 512 entries used", used);
}

pub fn print_memory_map(regions: &MemoryRegions) {
    let mut usable_bytes: u64 = 0;

    serial_println!("Memory map ({} regions):", regions.len());
    for region in regions.iter() {
        let size = region.end - region.start;
        let kind = match region.kind {
            MemoryRegionKind::Usable => "usable",
            MemoryRegionKind::Bootloader => "bootloader",
            MemoryRegionKind::UnknownBios(_) => "bios",
            MemoryRegionKind::UnknownUefi(_) => "uefi",
            _ => "other",
        };
        serial_println!(
            "  {:#013x} - {:#013x} {:>9} KiB  {}",
            region.start,
            region.end,
            size / 1024,
            kind
        );

        if region.kind == MemoryRegionKind::Usable {
            usable_bytes += size;
        }
    }

    println!("[ok] memory: {} MiB usable", usable_bytes / 1024 / 1024);
}
