// SPDX-License-Identifier: GPL-2.0
#include <linux/init.h>
#include <linux/kernel.h>
#include <linux/module.h>
#include <linux/pm_qos.h>

static struct pm_qos_request zeta_cpu_qos;
static bool qos_active;

static int __init tskkzx_qos_init(void)
{
    /* Hold Ring-0 0us CPU latency constraint so deep C-states stay locked out */
    cpu_latency_qos_add_request(&zeta_cpu_qos, 0);
    qos_active = true;
    pr_info("tskkZX-qos: Ring-0 0us CPU DMA latency lock active\n");
    return 0;
}

static void __exit tskkzx_qos_exit(void)
{
    if (qos_active)
        cpu_latency_qos_remove_request(&zeta_cpu_qos);
    pr_info("tskkZX-qos: unloaded\n");
}

module_init(tskkzx_qos_init);
module_exit(tskkzx_qos_exit);

MODULE_LICENSE("GPL");
MODULE_AUTHOR("tskkZX");
MODULE_DESCRIPTION("tskkZX Ring-0 PM QoS 0us CPU Latency Lock");
