// SPDX-License-Identifier: GPL-2.0
#include <linux/cpuhotplug.h>
#include <linux/init.h>
#include <linux/kernel.h>
#include <linux/module.h>
#include <linux/smp.h>
#include <linux/suspend.h>
#include <linux/version.h>

#ifdef CONFIG_X86_64
#include <asm/msr.h>
#include <asm/processor.h>

#if LINUX_VERSION_CODE >= KERNEL_VERSION(6, 16, 0)
#define hp_rdmsr_safe(msr, val) rdmsrq_safe((msr), (val))
#define hp_wrmsr_safe(msr, val) wrmsrq_safe((msr), (val))
#else
#define hp_rdmsr_safe(msr, val) rdmsrl_safe((msr), (val))
#define hp_wrmsr_safe(msr, val) wrmsrl_safe((msr), (val))
#endif

static void rearm_core_msrs(void *unused)
{
    u64 val = 0;
    if (boot_cpu_has(X86_FEATURE_SPEC_CTRL) || boot_cpu_has(X86_FEATURE_IBRS))
        hp_wrmsr_safe(0x48, 0);
    if (boot_cpu_data.x86_vendor == X86_VENDOR_INTEL) {
        hp_wrmsr_safe(0x1B0, 0);
        hp_wrmsr_safe(0x19A, 0);
        if (hp_rdmsr_safe(0x1A4, &val) == 0)
            hp_wrmsr_safe(0x1A4, val & ~0xFULL);
        if (hp_rdmsr_safe(0x1FC, &val) == 0)
            hp_wrmsr_safe(0x1FC, (val & ~0x3ULL) | BIT_ULL(19) | BIT_ULL(20));
    }
}
#else
static void rearm_core_msrs(void *unused) {}
#endif

static int zeta_cpu_online(unsigned int cpu)
{
    rearm_core_msrs(NULL);
    return 0;
}

static int zeta_pm_notify(struct notifier_block *nb, unsigned long mode, void *unused)
{
    if (mode == PM_POST_SUSPEND || mode == PM_POST_HIBERNATION) {
        on_each_cpu(rearm_core_msrs, NULL, 1);
        pr_info("tskkZX-hotplug: re-armed MSR overdrive after resume\n");
    }
    return NOTIFY_DONE;
}

static struct notifier_block zeta_pm_nb = {
    .notifier_call = zeta_pm_notify,
};

static int hp_state;

static int __init tskkzx_hotplug_init(void)
{
    hp_state = cpuhp_setup_state(CPUHP_AP_ONLINE_DYN, "tskkzx/hotplug:online",
                                 zeta_cpu_online, NULL);
    if (hp_state < 0)
        return hp_state;

    register_pm_notifier(&zeta_pm_nb);
    pr_info("tskkZX-hotplug: CPU hotplug & suspend-resume MSR re-arm active\n");
    return 0;
}

static void __exit tskkzx_hotplug_exit(void)
{
    unregister_pm_notifier(&zeta_pm_nb);
    if (hp_state > 0)
        cpuhp_remove_state_nocalls(hp_state);
    pr_info("tskkZX-hotplug: unloaded\n");
}

module_init(tskkzx_hotplug_init);
module_exit(tskkzx_hotplug_exit);

MODULE_LICENSE("GPL");
MODULE_AUTHOR("tskkZX");
MODULE_DESCRIPTION("tskkZX Ring-0 CPU Hotplug & Suspend-Resume MSR Re-Arm");
