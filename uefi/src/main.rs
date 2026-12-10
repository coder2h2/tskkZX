#![no_std]
#![no_main]

mod rubyc_rt;

use core::arch::asm;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::__cpuid;
use core::ffi::c_void;
use core::panic::PanicInfo;
use core::ptr;

type Handle = *mut c_void;
type Status = usize;

const EFI_SUCCESS: Status = 0;
const EFI_FILE_MODE_READ: u64 = 1;

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid(u32, u16, u16, [u8; 8]);

const LOADED_IMAGE_GUID: Guid = Guid(0x5B1B31A1, 0x9562, 0x11D2, [0x8E, 0x3F, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B]);
const SIMPLE_FS_GUID: Guid = Guid(0x964E5B22, 0x6459, 0x11D2, [0x8E, 0x39, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B]);
const DEVICE_PATH_GUID: Guid = Guid(0x09576E91, 0x6D3F, 0x11D2, [0x8E, 0x39, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B]);
const MP_SERVICES_GUID: Guid = Guid(0x3FDDA605, 0xA76E, 0x4F46, [0xAD, 0x29, 0x12, 0xF4, 0x53, 0x1B, 0x3D, 0x08]);

#[repr(C)]
struct TableHeader {
    signature: u64,
    revision: u32,
    header_size: u32,
    crc32: u32,
    reserved: u32,
}

#[repr(C)]
struct SimpleTextOutput {
    reset: *const c_void,
    output_string: extern "efiapi" fn(*mut SimpleTextOutput, *const u16) -> Status,
}

#[repr(C)]
pub struct SystemTable {
    hdr: TableHeader,
    firmware_vendor: *const u16,
    firmware_revision: u32,
    con_in_handle: Handle,
    con_in: *const c_void,
    con_out_handle: Handle,
    con_out: *mut SimpleTextOutput,
    std_err_handle: Handle,
    std_err: *const c_void,
    runtime_services: *const c_void,
    boot_services: *mut BootServices,
}

#[repr(C)]
struct BootServices {
    hdr: TableHeader,
    _pad1: [*const c_void; 16],
    handle_protocol: extern "efiapi" fn(Handle, *const Guid, *mut *mut c_void) -> Status,
    _pad2: [*const c_void; 5],
    load_image: extern "efiapi" fn(u8, Handle, *const u8, *const c_void, usize, *mut Handle) -> Status,
    start_image: extern "efiapi" fn(Handle, *mut usize, *mut *mut u16) -> Status,
    _pad3: [*const c_void; 5],
    set_watchdog_timer: extern "efiapi" fn(usize, u64, usize, *const u16) -> Status,
    _pad4: [*const c_void; 7],
    locate_protocol: extern "efiapi" fn(*const Guid, *const c_void, *mut *mut c_void) -> Status,
}

#[repr(C)]
struct MpServices {
    _get_num_procs: *const c_void,
    _get_proc_info: *const c_void,
    startup_all_aps: extern "efiapi" fn(
        *mut MpServices,
        extern "efiapi" fn(*mut c_void),
        u8,
        Handle,
        usize,
        *mut c_void,
        *mut *mut usize,
    ) -> Status,
}

#[repr(C)]
struct LoadedImageProtocol {
    revision: u32,
    parent_handle: Handle,
    system_table: *mut SystemTable,
    device_handle: Handle,
    file_path: *const u8,
    reserved: *const c_void,
    load_options_size: u32,
    load_options: *const c_void,
}

#[repr(C)]
struct SimpleFileSystem {
    revision: u64,
    open_volume: extern "efiapi" fn(*mut SimpleFileSystem, *mut *mut FileProtocol) -> Status,
}

#[repr(C)]
struct FileProtocol {
    revision: u64,
    open: extern "efiapi" fn(*mut FileProtocol, *mut *mut FileProtocol, *const u16, u64, u64) -> Status,
    close: extern "efiapi" fn(*mut FileProtocol) -> Status,
    delete: *const c_void,
    read: extern "efiapi" fn(*mut FileProtocol, *mut usize, *mut u8) -> Status,
}

unsafe fn print_ascii(con_out: *mut SimpleTextOutput, s: &str) {
    let mut buf = [0u16; 128];
    let mut idx = 0usize;
    for b in s.bytes() {
        if b == b'\n' {
            if idx + 2 >= buf.len() {
                buf[idx] = 0;
                ((*con_out).output_string)(con_out, buf.as_ptr());
                idx = 0;
            }
            buf[idx] = b'\r' as u16;
            buf[idx + 1] = b'\n' as u16;
            idx += 2;
        } else {
            if idx + 1 >= buf.len() {
                buf[idx] = 0;
                ((*con_out).output_string)(con_out, buf.as_ptr());
                idx = 0;
            }
            buf[idx] = b as u16;
            idx += 1;
        }
    }
    if idx > 0 {
        buf[idx] = 0;
        ((*con_out).output_string)(con_out, buf.as_ptr());
    }
}

#[cfg(target_arch = "x86_64")]
unsafe fn rdmsr(msr: u32) -> u64 {
    let lo: u32;
    let hi: u32;
    asm!("rdmsr", in("ecx") msr, out("eax") lo, out("edx") hi, options(nostack, preserves_flags));
    ((hi as u64) << 32) | (lo as u64)
}

#[cfg(target_arch = "x86_64")]
unsafe fn wrmsr(msr: u32, val: u64) {
    let lo = val as u32;
    let hi = (val >> 32) as u32;
    asm!("wrmsr", in("ecx") msr, in("eax") lo, in("edx") hi, options(nostack, preserves_flags));
}

#[cfg(target_arch = "x86_64")]
unsafe fn engage_zeta_msr() -> u8 {
    let mut flags = 0u8;
    let cpuid0 = __cpuid(0x00);
    let max_leaf = cpuid0.eax;
    let is_intel = cpuid0.ebx == 0x756E_6547 && cpuid0.edx == 0x4965_6E69 && cpuid0.ecx == 0x6C65_746E;

    if is_intel && max_leaf >= 0x06 && (__cpuid(0x06).ecx & (1 << 3)) != 0 {
        wrmsr(0x1B0, 0);
        flags |= 1 << 0;
    }
    if max_leaf >= 0x07 && (__cpuid(0x07).edx & ((1 << 26) | (1 << 27) | (1 << 31))) != 0 {
        wrmsr(0x48, 0);
        flags |= 1 << 1;
    }
    let pat = rdmsr(0x277);
    wrmsr(0x277, (pat & !0x0000_0000_0000_FF00) | 0x0000_0000_0000_0100);
    flags |= 1 << 2;
    if is_intel {
        let pref = rdmsr(0x1A4);
        wrmsr(0x1A4, pref & !0xF);
        let cst = rdmsr(0xE2);
        if (cst & (1 << 15)) == 0 {
            wrmsr(0xE2, cst & !0xF);
        }
        let pctl = rdmsr(0x1FC);
        wrmsr(0x1FC, (pctl & !0b11) | (1 << 19) | (1 << 20));
        wrmsr(0x19A, 0);
        let turbo = rdmsr(0x1AD);
        let max_ratio = turbo & 0xFF;
        if max_ratio > 0 {
            wrmsr(0x199, max_ratio << 8);
        }
        flags |= 1 << 3;
    }
    flags
}

extern "efiapi" fn ap_zeta_msr(_arg: *mut c_void) {
    unsafe {
        let _ = engage_zeta_msr();
    }
}

#[cfg(not(target_arch = "x86_64"))]
unsafe fn engage_zeta_msr() -> u8 {
    0
}

#[cfg(not(target_arch = "x86_64"))]
extern "efiapi" fn ap_zeta_msr(_arg: *mut c_void) {}

#[cfg(target_arch = "x86_64")]
unsafe fn pci_read32(bus: u8, dev: u8, func: u8, offset: u8) -> u32 {
    let addr: u32 = 0x8000_0000
        | ((bus as u32) << 16)
        | ((dev as u32) << 11)
        | ((func as u32) << 8)
        | ((offset as u32) & 0xFC);
    asm!("out dx, eax", in("dx") 0x0CF8u16, in("eax") addr, options(nostack, preserves_flags));
    let val: u32;
    asm!("in eax, dx", in("dx") 0x0CFCu16, out("eax") val, options(nostack, preserves_flags));
    val
}

#[cfg(target_arch = "x86_64")]
unsafe fn pci_write32(bus: u8, dev: u8, func: u8, offset: u8, val: u32) {
    let addr: u32 = 0x8000_0000
        | ((bus as u32) << 16)
        | ((dev as u32) << 11)
        | ((func as u32) << 8)
        | ((offset as u32) & 0xFC);
    asm!("out dx, eax", in("dx") 0x0CF8u16, in("eax") addr, options(nostack, preserves_flags));
    asm!("out dx, eax", in("dx") 0x0CFCu16, in("eax") val, options(nostack, preserves_flags));
}

#[cfg(target_arch = "x86_64")]
unsafe fn boost_pcie_zeta() -> u32 {
    let mut found = 0;
    for bus in 0..=255u8 {
        for dev in 0..32u8 {
            if pci_read32(bus, dev, 0, 0x00) == 0xFFFF_FFFF {
                continue;
            }
            let hdr_type = (pci_read32(bus, dev, 0, 0x0C) >> 16) & 0xFF;
            let max_func = if (hdr_type & 0x80) != 0 { 8 } else { 1 };
            for func in 0..max_func {
                if pci_read32(bus, dev, func, 0x00) == 0xFFFF_FFFF {
                    continue;
                }
                let class_rev = pci_read32(bus, dev, func, 0x08);
                let base_class = (class_rev >> 24) & 0xFF;
                let sub_class = (class_rev >> 16) & 0xFF;
                let is_gpu = base_class == 0x03 || base_class == 0x01 || base_class == 0x02;
                let is_bridge = base_class == 0x06 && sub_class == 0x04;
                if !is_gpu && !is_bridge {
                    continue;
                }
                if is_gpu {
                    found += 1;
                    let cmd = pci_read32(bus, dev, func, 0x04);
                    pci_write32(bus, dev, func, 0x04, cmd | 0x16);
                }

                let mut cap_ptr = (pci_read32(bus, dev, func, 0x34) & 0xFF) as u8;
                while cap_ptr != 0 {
                    let cap_hdr = pci_read32(bus, dev, func, cap_ptr);
                    if (cap_hdr & 0xFF) == 0x10 {
                        if is_gpu {
                            let dev_cap = pci_read32(bus, dev, func, cap_ptr + 0x04);
                            let max_mps = dev_cap & 0b111;
                            let dev_ctrl = pci_read32(bus, dev, func, cap_ptr + 0x08);
                            let tuned = (dev_ctrl & !((0b111 << 12) | (0b111 << 5))) | (0b101 << 12) | (max_mps << 5) | (1 << 8) | (1 << 4) | (1 << 11);
                            pci_write32(bus, dev, func, cap_ptr + 0x08, tuned);
                        }
                        let link_ctrl = pci_read32(bus, dev, func, cap_ptr + 0x10);
                        pci_write32(bus, dev, func, cap_ptr + 0x10, link_ctrl & !0b11);
                        break;
                    }
                    cap_ptr = ((cap_hdr >> 8) & 0xFF) as u8;
                }
            }
        }
    }
    found
}

#[cfg(not(target_arch = "x86_64"))]
unsafe fn boost_pcie_zeta() -> u32 {
    0
}

unsafe fn file_exists(root: *mut FileProtocol, path_utf16: &[u16]) -> bool {
    let mut file: *mut FileProtocol = ptr::null_mut();
    let st = ((*root).open)(root, &mut file, path_utf16.as_ptr(), EFI_FILE_MODE_READ, 0);
    if st == EFI_SUCCESS && !file.is_null() {
        ((*file).close)(file);
        true
    } else {
        false
    }
}

unsafe fn read_cfg_target(
    root: *mut FileProtocol,
    path_buf: &mut [u16; 128],
    opts_buf: &mut [u16; 256],
) -> Option<(usize, usize)> {
    const CFG_PATH: &[u16] = &[
        b'\\' as u16, b'E' as u16, b'F' as u16, b'I' as u16, b'\\' as u16,
        b't' as u16, b's' as u16, b'k' as u16, b'k' as u16, b'Z' as u16, b'X' as u16, b'\\' as u16,
        b't' as u16, b'a' as u16, b'r' as u16, b'g' as u16, b'e' as u16, b't' as u16,
        b'.' as u16, b'c' as u16, b'f' as u16, b'g' as u16, 0,
    ];
    let mut file: *mut FileProtocol = ptr::null_mut();
    if ((*root).open)(root, &mut file, CFG_PATH.as_ptr(), EFI_FILE_MODE_READ, 0) != EFI_SUCCESS || file.is_null() {
        return None;
    }
    let mut raw = [0u8; 512];
    let mut size = raw.len();
    let st = ((*file).read)(file, &mut size, raw.as_mut_ptr());
    ((*file).close)(file);
    if st != EFI_SUCCESS || size == 0 {
        return None;
    }

    let text = core::str::from_utf8(&raw[..size]).ok()?;
    let mut lines = text.lines();
    let target_line = lines.next()?.trim();
    if target_line.is_empty() {
        return None;
    }
    let mut p_len = 0usize;
    for b in target_line.bytes() {
        if p_len + 1 < path_buf.len() {
            path_buf[p_len] = b as u16;
            p_len += 1;
        }
    }
    path_buf[p_len] = 0;
    p_len += 1;

    let mut o_len = 0usize;
    if let Some(opt_line) = lines.next() {
        let trimmed = opt_line.trim();
        if !trimmed.is_empty() {
            for b in trimmed.bytes() {
                if o_len + 1 < opts_buf.len() {
                    opts_buf[o_len] = b as u16;
                    o_len += 1;
                }
            }
            opts_buf[o_len] = 0;
            o_len += 1;
        }
    }
    Some((p_len, o_len))
}

unsafe fn append_file_device_path(
    base_dp: *const u8,
    file_utf16: &[u16],
    out_buf: &mut [u8; 1024],
) -> Option<usize> {
    let mut pos = 0usize;
    if !base_dp.is_null() {
        let mut cur = base_dp;
        loop {
            let typ = *cur;
            let sub = *cur.add(1);
            let len = u16::from_le_bytes([*cur.add(2), *cur.add(3)]) as usize;
            if len < 4 || pos + len >= out_buf.len() {
                return None;
            }
            if typ == 0x7F && sub == 0xFF {
                break;
            }
            ptr::copy_nonoverlapping(cur, out_buf.as_mut_ptr().add(pos), len);
            pos += len;
            cur = cur.add(len);
        }
    }

    let path_bytes = file_utf16.len() * 2;
    let node_len = 4 + path_bytes;
    if pos + node_len + 4 > out_buf.len() {
        return None;
    }
    out_buf[pos] = 0x04;
    out_buf[pos + 1] = 0x04;
    let nl = (node_len as u16).to_le_bytes();
    out_buf[pos + 2] = nl[0];
    out_buf[pos + 3] = nl[1];
    pos += 4;
    for &ch in file_utf16 {
        let bytes = ch.to_le_bytes();
        out_buf[pos] = bytes[0];
        out_buf[pos + 1] = bytes[1];
        pos += 2;
    }

    out_buf[pos] = 0x7F;
    out_buf[pos + 1] = 0xFF;
    out_buf[pos + 2] = 4;
    out_buf[pos + 3] = 0;
    pos += 4;
    Some(pos)
}

macro_rules! utf16_cstr {
    ($s:expr) => {{
        const BYTES: &[u8] = $s.as_bytes();
        const LEN: usize = BYTES.len() + 1;
        const ARR: [u16; LEN] = {
            let mut out = [0u16; LEN];
            let mut i = 0;
            while i < BYTES.len() {
                out[i] = BYTES[i] as u16;
                i += 1;
            }
            out
        };
        &ARR
    }};
}

#[no_mangle]
pub extern "efiapi" fn efi_main(image_handle: Handle, system_table: *mut SystemTable) -> Status {
    unsafe {
        let con_out = (*system_table).con_out;
        let bs = (*system_table).boot_services;

        // Clear UEFI 5-minute boot watchdog
        ((*bs).set_watchdog_timer)(0, 0, 0, ptr::null());

        print_ascii(con_out, "tskkZX (ZETA EXTREME UEFI): booted\n");

        let (profile, msr, _ramdisk, _hugepages, gpu_boost) = rubyc_rt::eval_rubyc_policy();
        if profile >= 1 {
            print_ascii(con_out, "rubyc: active_profile = ZETA EXTREME\n");
        }
        if msr == 1 {
            let flags = engage_zeta_msr();
            if (flags & 1) != 0 {
                print_ascii(con_out, "tskkZX.efi: EPB=0 locked\n");
            }
            if (flags & 2) != 0 {
                print_ascii(con_out, "tskkZX.efi: SPEC_CTRL=0 overdrive\n");
            }
            let mut mp_ptr: *mut c_void = ptr::null_mut();
            if ((*bs).locate_protocol)(&MP_SERVICES_GUID, ptr::null(), &mut mp_ptr) == EFI_SUCCESS && !mp_ptr.is_null() {
                let mp = &mut *(mp_ptr as *mut MpServices);
                if (mp.startup_all_aps)(mp, ap_zeta_msr, 0, ptr::null_mut(), 0, ptr::null_mut(), ptr::null_mut()) == EFI_SUCCESS {
                    print_ascii(con_out, "tskkZX.efi: MP_SERVICES all-core MSR overdrive applied\n");
                }
            }
        }
        if gpu_boost == 1 && boost_pcie_zeta() > 0 {
            print_ascii(con_out, "tskkZX.efi: PCIe GPU ExtendedTag + 4KB + RootPort ASPM=OFF\n");
        }

        let mut loaded_ptr: *mut c_void = ptr::null_mut();
        if ((*bs).handle_protocol)(image_handle, &LOADED_IMAGE_GUID, &mut loaded_ptr) != EFI_SUCCESS {
            return 1;
        }
        let loaded = &*(loaded_ptr as *const LoadedImageProtocol);
        let dev_handle = loaded.device_handle;

        let mut fs_ptr: *mut c_void = ptr::null_mut();
        if ((*bs).handle_protocol)(dev_handle, &SIMPLE_FS_GUID, &mut fs_ptr) != EFI_SUCCESS {
            return 1;
        }
        let fs = &mut *(fs_ptr as *mut SimpleFileSystem);
        let mut root: *mut FileProtocol = ptr::null_mut();
        if (fs.open_volume)(fs, &mut root) != EFI_SUCCESS || root.is_null() {
            return 1;
        }

        let mut cfg_path = [0u16; 128];
        let mut cfg_opts = [0u16; 256];
        let mut chosen_path: &[u16] = &[];
        let mut chosen_opts: &[u16] = &[];

        if let Some((plen, olen)) = read_cfg_target(root, &mut cfg_path, &mut cfg_opts) {
            if file_exists(root, &cfg_path[..plen]) {
                chosen_path = &cfg_path[..plen];
                if olen > 0 {
                    chosen_opts = &cfg_opts[..olen];
                }
            }
        }

        if chosen_path.is_empty() {
            #[cfg(target_arch = "x86_64")]
            let candidates: &[&[u16]] = &[
                utf16_cstr!("\\EFI\\systemd\\systemd-bootx64.efi"),
                utf16_cstr!("\\EFI\\pika\\grubx64.efi"),
                utf16_cstr!("\\EFI\\kali\\grubx64.efi"),
                utf16_cstr!("\\EFI\\ubuntu\\grubx64.efi"),
                utf16_cstr!("\\EFI\\debian\\grubx64.efi"),
                utf16_cstr!("\\EFI\\fedora\\grubx64.efi"),
                utf16_cstr!("\\EFI\\arch\\grubx64.efi"),
                utf16_cstr!("\\EFI\\refind\\refind_x64.efi"),
                utf16_cstr!("\\EFI\\Microsoft\\Boot\\bootmgfw.efi"),
            ];
            #[cfg(target_arch = "aarch64")]
            let candidates: &[&[u16]] = &[
                utf16_cstr!("\\EFI\\systemd\\systemd-bootaa64.efi"),
                utf16_cstr!("\\EFI\\pika\\grubaa64.efi"),
                utf16_cstr!("\\EFI\\kali\\grubaa64.efi"),
                utf16_cstr!("\\EFI\\ubuntu\\grubaa64.efi"),
                utf16_cstr!("\\EFI\\debian\\grubaa64.efi"),
                utf16_cstr!("\\EFI\\fedora\\grubaa64.efi"),
                utf16_cstr!("\\EFI\\arch\\grubaa64.efi"),
                utf16_cstr!("\\EFI\\refind\\refind_aa64.efi"),
                utf16_cstr!("\\EFI\\Microsoft\\Boot\\bootmgfw.efi"),
            ];
            for cand in candidates {
                if file_exists(root, cand) {
                    chosen_path = cand;
                    break;
                }
            }
        }

        ((*root).close)(root);

        if chosen_path.is_empty() {
            print_ascii(con_out, "tskkZX.efi: no OS bootloader found (create \\EFI\\tskkZX\\target.cfg)\n");
            return 1;
        }

        let mut base_dp: *mut c_void = ptr::null_mut();
        ((*bs).handle_protocol)(dev_handle, &DEVICE_PATH_GUID, &mut base_dp);

        let mut dp_buf = [0u8; 1024];
        if append_file_device_path(base_dp as *const u8, chosen_path, &mut dp_buf).is_none() {
            return 1;
        }

        let mut child_handle: Handle = ptr::null_mut();
        let st = ((*bs).load_image)(0, image_handle, dp_buf.as_ptr(), ptr::null(), 0, &mut child_handle);
        if st != EFI_SUCCESS || child_handle.is_null() {
            print_ascii(con_out, "tskkZX.efi: LoadImage failed\n");
            return st;
        }

        if !chosen_opts.is_empty() {
            let mut child_loaded: *mut c_void = ptr::null_mut();
            if ((*bs).handle_protocol)(child_handle, &LOADED_IMAGE_GUID, &mut child_loaded) == EFI_SUCCESS {
                let cl = &mut *(child_loaded as *mut LoadedImageProtocol);
                cl.load_options = chosen_opts.as_ptr() as *const c_void;
                cl.load_options_size = (chosen_opts.len() * 2) as u32;
            }
        }

        print_ascii(con_out, "tskkZX.efi: chainloading OS (ZETA EXTREME)...\n");
        ((*bs).start_image)(child_handle, ptr::null_mut(), ptr::null_mut())
    }
}

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {
        #[cfg(target_arch = "x86_64")]
        unsafe { asm!("hlt", options(nomem, nostack)) };
        #[cfg(target_arch = "aarch64")]
        unsafe { asm!("wfi", options(nomem, nostack)) };
    }
}
