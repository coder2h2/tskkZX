use core::arch::x86_64::__cpuid;
use x86_64::registers::model_specific::Msr;
use x86_64::structures::idt::{InterruptDescriptorTable, InterruptStackFrame};

const IA32_ENERGY_PERF_BIAS: u32 = 0x1B0;
const IA32_SPEC_CTRL: u32 = 0x48;
const IA32_PAT: u32 = 0x277;
const MSR_PKG_CST_CONFIG_CONTROL: u32 = 0xE2;
const MSR_MISC_FEATURE_CONTROL: u32 = 0x1A4;
const MSR_POWER_CTL: u32 = 0x1FC;
const MSR_RAPL_POWER_UNIT: u32 = 0x606;
const MSR_PKG_POWER_LIMIT: u32 = 0x610;

static mut IDT: InterruptDescriptorTable = InterruptDescriptorTable::new();
static mut GP_FAULTED: bool = false;

extern "x86-interrupt" fn gp_handler(mut stack_frame: InterruptStackFrame, _error_code: u64) {
    unsafe {
        GP_FAULTED = true;
        let rip = stack_frame.instruction_pointer.as_u64();
        let bytes = core::slice::from_raw_parts(rip as *const u8, 2);
        let skip = if bytes[0] == 0x0F && (bytes[1] == 0x30 || bytes[1] == 0x32) {
            2
        } else {
            1
        };
        stack_frame.as_mut().update(|frame| {
            frame.instruction_pointer = x86_64::VirtAddr::new(rip + skip);
        });
    }
}

pub unsafe fn install_safe_idt() {
    let idt = &mut *core::ptr::addr_of_mut!(IDT);
    idt.general_protection_fault.set_handler_fn(gp_handler);
    idt.load();
}

unsafe fn is_intel() -> bool {
    let res = __cpuid(0x00);
    res.ebx == 0x756E_6547 && res.edx == 0x4965_6E69 && res.ecx == 0x6C65_746E
}

unsafe fn safe_wrmsr(msr: u32, val: u64) -> bool {
    GP_FAULTED = false;
    Msr::new(msr).write(val);
    !GP_FAULTED
}

unsafe fn safe_rdmsr(msr: u32) -> Option<u64> {
    GP_FAULTED = false;
    let val = Msr::new(msr).read();
    if GP_FAULTED {
        None
    } else {
        Some(val)
    }
}

pub unsafe fn engage_zeta_overdrive() -> u8 {
    let mut flags = 0u8;
    let max_leaf = __cpuid(0x00).eax;
    let intel = is_intel();

    // 1. EPB = 0
    if intel && max_leaf >= 0x06 && (__cpuid(0x06).ecx & (1 << 3)) != 0 {
        if safe_wrmsr(IA32_ENERGY_PERF_BIAS, 0) {
            flags |= 1 << 0;
        }
    }

    // 2. SPEC_CTRL = 0
    if max_leaf >= 0x07 && (__cpuid(0x07).edx & ((1 << 26) | (1 << 27) | (1 << 31))) != 0 {
        if safe_wrmsr(IA32_SPEC_CTRL, 0) {
            flags |= 1 << 1;
        }
    }

    // 3. PAT Write-Combining
    if let Some(val) = safe_rdmsr(IA32_PAT) {
        if safe_wrmsr(IA32_PAT, (val & !0x0000_0000_0000_FF00) | 0x0000_0000_0000_0100) {
            flags |= 1 << 2;
        }
    }

    // 4. RAPL PL1/PL2 unlock
    if intel && max_leaf >= 0x06 && (__cpuid(0x06).eax & (1 << 4)) != 0 {
        if let Some(unit) = safe_rdmsr(MSR_RAPL_POWER_UNIT) {
            if unit != 0 {
                if let Some(cur) = safe_rdmsr(MSR_PKG_POWER_LIMIT) {
                    if (cur & (1 << 63)) == 0 && safe_wrmsr(MSR_PKG_POWER_LIMIT, cur | (1 << 15) | (1 << 47)) {
                        flags |= 1 << 3;
                    }
                }
            }
        }
    }

    // 5. Force all 4 Intel L1/L2 hardware prefetchers ON (bits 0..3 = 0)
    if intel {
        if let Some(cur) = safe_rdmsr(MSR_MISC_FEATURE_CONTROL) {
            if safe_wrmsr(MSR_MISC_FEATURE_CONTROL, cur & !0xF) {
                flags |= 1 << 4;
            }
        }
    }

    // 6. Cap Package C-States to C0/C1 if unlocked (bit 15 == 0)
    if intel {
        if let Some(cur) = safe_rdmsr(MSR_PKG_CST_CONFIG_CONTROL) {
            if (cur & (1 << 15)) == 0 && safe_wrmsr(MSR_PKG_CST_CONFIG_CONTROL, cur & !0xF) {
                flags |= 1 << 5;
            }
        }
    }

    // 7. Disable BD PROCHOT (bit 0 = 0) to prevent external board throttling
    if intel {
        if let Some(cur) = safe_rdmsr(MSR_POWER_CTL) {
            if safe_wrmsr(MSR_POWER_CTL, cur & !1) {
                flags |= 1 << 6;
            }
        }
    }

    flags
}
