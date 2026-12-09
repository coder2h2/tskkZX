use core::arch::asm;
use core::ptr::{self, addr_of, addr_of_mut};
use core::slice;

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct E820Entry {
    pub addr: u64,
    pub size: u64,
    pub entry_type: u32,
}

#[repr(C, align(4096))]
struct AlignedPage([u8; 4096]);

static mut BOOT_PARAMS_PAGE: AlignedPage = AlignedPage([0; 4096]);
static mut CMDLINE_BUF: [u8; 2048] = [0; 2048];

#[derive(Clone, Copy)]
pub struct PhysRange {
    pub start: u64,
    pub end: u64,
}

fn align_up(val: u64, align: u64) -> u64 {
    if align <= 1 {
        return val;
    }
    (val + align - 1) & !(align - 1)
}

fn find_free_region(
    size: u64,
    align: u64,
    min_addr: u64,
    max_addr: u64,
    mem_areas: &[multiboot2::MemoryArea],
    reserved: &[PhysRange],
) -> Option<u64> {
    for area in mem_areas {
        if multiboot2::MemoryAreaType::from(area.typ()) != multiboot2::MemoryAreaType::Available {
            continue;
        }
        let area_start = area.start_address().max(min_addr);
        let area_end = (area.start_address() + area.size()).min(max_addr);
        if area_end <= area_start || (area_end - area_start) < size {
            continue;
        }

        let mut candidate = align_up(area_start, align);
        while candidate + size <= area_end {
            let cand_end = candidate + size;
            let mut conflict: Option<u64> = None;
            for r in reserved {
                if candidate < r.end && cand_end > r.start {
                    conflict = Some(r.end);
                    break;
                }
            }
            match conflict {
                None => return Some(candidate),
                Some(jump_to) => candidate = align_up(jump_to, align),
            }
        }
    }
    None
}

pub unsafe fn jump_to_linux(
    bzimage: &[u8],
    initrd_addr: u64,
    initrd_size: u64,
    dynamic_cmdline: &str,
    mode_id: u8,
    acpi_rsdp_addr: u64,
    mem_areas: &[multiboot2::MemoryArea],
    reserved_in: &[PhysRange],
) -> ! {
    let bp = (*addr_of_mut!(BOOT_PARAMS_PAGE)).0.as_mut_ptr();
    ptr::write_bytes(bp, 0, 4096);

    let cmd_buf = &mut (*addr_of_mut!(CMDLINE_BUF));
    let mut pos = 0usize;
    for b in dynamic_cmdline.bytes() {
        if pos < 1600 {
            cmd_buf[pos] = b;
            pos += 1;
        }
    }

    let suffix: &[u8] = if mode_id >= 3 {
        b" nokaslr mitigations=off pcie_aspm=off usbcore.autosuspend=-1 transparent_hugepage=always nowatchdog nmi_watchdog=0 nosoftlockup mce=ignore_ce audit=0 tsc=reliable clocksource=tsc split_lock_detect=off idle=poll preempt=full rcu_nocbs=all earlyprintk=serial,ttyS0,115200 console=ttyS0,115200 console=tty0 tskkZX.active=3\0"
    } else {
        b" earlyprintk=serial,ttyS0,115200 console=ttyS0,115200 console=tty0 tskkZX.active=1\0"
    };
    for b in suffix {
        if pos < 2047 {
            cmd_buf[pos] = *b;
            pos += 1;
        }
    }
    cmd_buf[2047] = 0;

    let mut setup_sects = *bzimage.as_ptr().add(0x1F1) as usize;
    if setup_sects == 0 {
        setup_sects = 4;
    }
    let payload_offset = (setup_sects + 1) * 512;
    let hdr_len = (payload_offset - 0x1F1).min(0x100);
    ptr::copy(bzimage.as_ptr().add(0x1F1), bp.add(0x1F1), hdr_len);

    let raw_align = *(bp.add(0x230) as *const u32) as u64;
    let kernel_align = if raw_align >= 0x20_0000 { raw_align } else { 0x20_0000 };
    let raw_initrd_max = *(bp.add(0x22C) as *const u32) as u64;
    let initrd_max = if raw_initrd_max != 0 {
        raw_initrd_max.min(0xFFFF_FFFF)
    } else {
        0x37FF_FFFF
    };

    let protected_mode_kernel = &bzimage[payload_offset..];
    let kernel_size = protected_mode_kernel.len() as u64;
    let kernel_footprint = (kernel_size * 4).max(64 * 1024 * 1024);

    let target_addr = find_free_region(
        kernel_footprint,
        kernel_align,
        0x0100_0000,
        0xFFFF_FFFF,
        mem_areas,
        reserved_in,
    )
    .unwrap_or(0x0400_0000);

    ptr::copy(
        protected_mode_kernel.as_ptr(),
        target_addr as *mut u8,
        protected_mode_kernel.len(),
    );

    let mut reserved_buf = [PhysRange { start: 0, end: 0 }; 16];
    let n_res = reserved_in.len().min(15);
    reserved_buf[..n_res].copy_from_slice(&reserved_in[..n_res]);
    reserved_buf[n_res] = PhysRange {
        start: target_addr,
        end: target_addr + kernel_footprint,
    };
    let reserved_all = &reserved_buf[..=n_res];

    let safe_initrd_addr = if initrd_size > 0 {
        let dest = find_free_region(
            initrd_size,
            0x1000,
            0x0100_0000,
            initrd_max,
            mem_areas,
            reserved_all,
        )
        .unwrap_or(0x1000_0000);

        let initrd_slice = slice::from_raw_parts(initrd_addr as *const u8, initrd_size as usize);
        ptr::copy(initrd_slice.as_ptr(), dest as *mut u8, initrd_slice.len());
        dest
    } else {
        0
    };

    *bp.add(0x210) = 0xFF;
    let loadflags = *bp.add(0x211);
    *bp.add(0x211) = loadflags | 0x01 | 0x80;
    *(bp.add(0x214) as *mut u32) = target_addr as u32;
    *(bp.add(0x1FA) as *mut u16) = 0xFFFF;
    *(bp.add(0x224) as *mut u16) = 0xFE00;
    *(bp.add(0x218) as *mut u32) = safe_initrd_addr as u32;
    *(bp.add(0x21C) as *mut u32) = initrd_size as u32;
    *(bp.add(0x228) as *mut u32) = addr_of!(CMDLINE_BUF) as u32;

    if acpi_rsdp_addr != 0 {
        *(bp.add(0x070) as *mut u64) = acpi_rsdp_addr;
    }

    let e820_ptr = bp.add(0x2D0) as *mut E820Entry;
    let mut count = 0usize;
    for area in mem_areas.iter().take(128) {
        *e820_ptr.add(count) = E820Entry {
            addr: area.start_address(),
            size: area.size(),
            entry_type: match area.typ().into() {
                multiboot2::MemoryAreaType::Available => 1,
                multiboot2::MemoryAreaType::AcpiAvailable => 3,
                multiboot2::MemoryAreaType::ReservedHibernate => 4,
                _ => 2,
            },
        };
        count += 1;
    }
    *bp.add(0x1E8) = count as u8;

    let entry_64 = target_addr + 0x200;
    let bp_addr = bp as usize;

    asm!(
        "cli",
        "push 0",
        "popfq",
        "xor rbp, rbp",
        "xor rdi, rdi",
        "xor rdx, rdx",
        "xor rcx, rcx",
        "push 0x10",
        "push {entry}",
        "retfq",
        entry = in(reg) entry_64,
        in("rsi") bp_addr,
        options(noreturn)
    );
}
