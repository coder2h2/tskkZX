// SPDX-License-Identifier: GPL-2.0
#include <linux/init.h>
#include <linux/kernel.h>
#include <linux/module.h>
#include <linux/pci.h>
#include <linux/smp.h>
#include <linux/version.h>

#ifdef CONFIG_X86_64
#include <asm/msr.h>
#include <asm/processor.h>

#if LINUX_VERSION_CODE >= KERNEL_VERSION(6, 16, 0)
#define zeta_rdmsr_safe(msr, val) rdmsrq_safe((msr), (val))
#define zeta_wrmsr_safe(msr, val) wrmsrq_safe((msr), (val))
#else
#define zeta_rdmsr_safe(msr, val) zeta_rdmsr_safe((msr), (val))
#define zeta_wrmsr_safe(msr, val) zeta_wrmsr_safe((msr), (val))
#endif

#define ZETA_MSR_EPB          0x1B0
#define ZETA_MSR_SPEC_CTRL    0x48
#define ZETA_MSR_PAT          0x277
#define ZETA_MSR_PERF_CTL     0x199
#define ZETA_MSR_CLOCK_MOD    0x19A
#define ZETA_MSR_PKG_CST      0xE2
#define ZETA_MSR_PREFETCH     0x1A4
#define ZETA_MSR_TURBO_LIMIT  0x1AD
#define ZETA_MSR_POWER_CTL    0x1FC
#define ZETA_MSR_RAPL_UNIT    0x606
#define ZETA_MSR_PKG_PL       0x610

static void zeta_apply_core(void *info)
{
    u64 val = 0;
    bool is_intel = (boot_cpu_data.x86_vendor == X86_VENDOR_INTEL);

    /* 1. Disable Spectre/Meltdown hardware barriers on every core */
    if (boot_cpu_has(X86_FEATURE_SPEC_CTRL) || boot_cpu_has(X86_FEATURE_IBRS))
        zeta_wrmsr_safe(ZETA_MSR_SPEC_CTRL, 0);

    /* 2. Re-apply IA32_PAT entry 1 = Write-Combining (0x01) */
    if (zeta_rdmsr_safe(ZETA_MSR_PAT, &val) == 0)
        zeta_wrmsr_safe(ZETA_MSR_PAT, (val & ~0x000000000000FF00ULL) | 0x0000000000000100ULL);

    if (!is_intel)
        return;

    /* 3. Energy-Performance Bias = 0 */
    zeta_wrmsr_safe(ZETA_MSR_EPB, 0);

    /* 4. Force all 4 L1/L2 hardware prefetchers ON */
    if (zeta_rdmsr_safe(ZETA_MSR_PREFETCH, &val) == 0)
        zeta_wrmsr_safe(ZETA_MSR_PREFETCH, val & ~0xFULL);

    /* 5. Cap Package C-states to C0 if unlocked */
    if (zeta_rdmsr_safe(ZETA_MSR_PKG_CST, &val) == 0 && !(val & BIT_ULL(15)))
        zeta_wrmsr_safe(ZETA_MSR_PKG_CST, val & ~0xFULL);

    /* 6. Disable BD PROCHOT, C1E, Energy-Efficient Turbo, Race-to-Halt */
    if (zeta_rdmsr_safe(ZETA_MSR_POWER_CTL, &val) == 0)
        zeta_wrmsr_safe(ZETA_MSR_POWER_CTL, (val & ~0x3ULL) | BIT_ULL(19) | BIT_ULL(20));

    /* 7. Disable software clock modulation */
    zeta_wrmsr_safe(ZETA_MSR_CLOCK_MOD, 0);

    /* 8. Unlock RAPL PL1/PL2 clamp bits if unlocked */
    if (zeta_rdmsr_safe(ZETA_MSR_PKG_PL, &val) == 0 && !(val & BIT_ULL(63)))
        zeta_wrmsr_safe(ZETA_MSR_PKG_PL, val | BIT_ULL(15) | BIT_ULL(47));

    /* 9. Request max 1-core turbo ratio */
    if (zeta_rdmsr_safe(ZETA_MSR_TURBO_LIMIT, &val) == 0) {
        u64 max_ratio = val & 0xFFULL;
        if (max_ratio > 0)
            zeta_wrmsr_safe(ZETA_MSR_PERF_CTL, max_ratio << 8);
    }
}
#else
static void zeta_apply_core(void *info) {}
#endif

static void zeta_tune_pci_fabric(void)
{
    struct pci_dev *dev = NULL;
    for_each_pci_dev(dev) {
        u8 base_class = dev->class >> 16;
        if (base_class == PCI_BASE_CLASS_DISPLAY ||
            base_class == PCI_BASE_CLASS_STORAGE ||
            base_class == PCI_BASE_CLASS_NETWORK) {
            pci_set_master(dev);
            if (pci_is_pcie(dev)) {
                pcie_set_readrq(dev, 4096);
                pcie_set_mps(dev, 128 << dev->pcie_mpss);
            }
        }
    }
}

static int __init tskkzx_ring0_init(void)
{
    on_each_cpu(zeta_apply_core, NULL, 1);
    zeta_tune_pci_fabric();
    pr_info("tskkZX-ring0: ZETA EXTREME locked across %u online CPU cores + PCIe fabric\n",
            num_online_cpus());
    return 0;
}

static void __exit tskkzx_ring0_exit(void)
{
    pr_info("tskkZX-ring0: unloaded\n");
}

module_init(tskkzx_ring0_init);
module_exit(tskkzx_ring0_exit);

MODULE_LICENSE("GPL");
MODULE_AUTHOR("tskkZX");
MODULE_DESCRIPTION("tskkZX Ring-0 All-Core SMP MSR & PCIe Overdrive Payload");
