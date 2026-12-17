use crate::gdt;
use crate::hlt_loop;
use crate::keyboard;
use crate::timer;
use pic8259::ChainedPics;
use spin::{Lazy, Mutex};
use x86_64::instructions::port::Port;
use x86_64::registers::control::Cr2;
use x86_64::structures::idt::{InterruptDescriptorTable, InterruptStackFrame, PageFaultErrorCode};

const PIC_1_OFFSET: u8 = 32;
const PIC_2_OFFSET: u8 = PIC_1_OFFSET + 8;

const TIMER_INTERRUPT: u8 = PIC_1_OFFSET;
const KEYBOARD_INTERRUPT: u8 = PIC_1_OFFSET + 1;

const PIC_1_MASK_TIMER_AND_KEYBOARD: u8 = 0b1111_1100;
const PIC_2_MASK_ALL: u8 = 0b1111_1111;

const KEYBOARD_DATA_PORT: u16 = 0x60;

static PICS: Mutex<ChainedPics> =
    Mutex::new(unsafe { ChainedPics::new(PIC_1_OFFSET, PIC_2_OFFSET) });

static IDT: Lazy<InterruptDescriptorTable> = Lazy::new(|| {
    let mut idt = InterruptDescriptorTable::new();
    idt.breakpoint.set_handler_fn(breakpoint_handler);
    idt.page_fault.set_handler_fn(page_fault_handler);
    idt.general_protection_fault
        .set_handler_fn(general_protection_fault_handler);
    unsafe {
        idt.double_fault
            .set_handler_fn(double_fault_handler)
            .set_stack_index(gdt::DOUBLE_FAULT_IST_INDEX);
    }
    idt[TIMER_INTERRUPT].set_handler_fn(timer_handler);
    idt[KEYBOARD_INTERRUPT].set_handler_fn(keyboard_handler);
    idt
});

pub fn init() {
    IDT.load();
}

pub fn init_hardware() {
    let mut pics = PICS.lock();
    unsafe {
        pics.initialize();
        pics.write_masks(PIC_1_MASK_TIMER_AND_KEYBOARD, PIC_2_MASK_ALL);
    }
}

pub fn enable() {
    x86_64::instructions::interrupts::enable();
}

fn end_of_interrupt(interrupt: u8) {
    unsafe {
        PICS.lock().notify_end_of_interrupt(interrupt);
    }
}

extern "x86-interrupt" fn timer_handler(_stack_frame: InterruptStackFrame) {
    timer::tick();
    end_of_interrupt(TIMER_INTERRUPT);
}

extern "x86-interrupt" fn keyboard_handler(_stack_frame: InterruptStackFrame) {
    let mut port: Port<u8> = Port::new(KEYBOARD_DATA_PORT);
    let scancode = unsafe { port.read() };
    keyboard::push_scancode(scancode);
    end_of_interrupt(KEYBOARD_INTERRUPT);
}

extern "x86-interrupt" fn breakpoint_handler(stack_frame: InterruptStackFrame) {
    print_emergency!("EXCEPTION: BREAKPOINT");
    print_emergency!("{:#?}", stack_frame);
}

extern "x86-interrupt" fn page_fault_handler(
    stack_frame: InterruptStackFrame,
    error_code: PageFaultErrorCode,
) {
    print_emergency!("EXCEPTION: PAGE FAULT");
    match Cr2::read() {
        Ok(address) => print_emergency!("Accessed address: {:?}", address),
        Err(_) => print_emergency!("Accessed address: {:#x} (invalid)", Cr2::read_raw()),
    }
    print_emergency!("Error code: {:?}", error_code);
    print_emergency!("{:#?}", stack_frame);
    hlt_loop();
}

extern "x86-interrupt" fn general_protection_fault_handler(
    stack_frame: InterruptStackFrame,
    error_code: u64,
) {
    print_emergency!("EXCEPTION: GENERAL PROTECTION FAULT");
    print_emergency!("Error code: {:#x}", error_code);
    print_emergency!("{:#?}", stack_frame);
    hlt_loop();
}

extern "x86-interrupt" fn double_fault_handler(
    stack_frame: InterruptStackFrame,
    error_code: u64,
) -> ! {
    print_emergency!("EXCEPTION: DOUBLE FAULT");
    print_emergency!("Error code: {:#x}", error_code);
    print_emergency!("{:#?}", stack_frame);
    hlt_loop();
}
