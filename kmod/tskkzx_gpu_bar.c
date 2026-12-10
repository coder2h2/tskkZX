// SPDX-License-Identifier: GPL-2.0
#include <linux/init.h>
#include <linux/kernel.h>
#include <linux/module.h>
#include <linux/pci.h>

static int __init tskkzx_gpu_bar_init(void)
{
    struct pci_dev *dev = NULL;
    int tuned = 0;

    for_each_pci_dev(dev) {
        u8 base_class = dev->class >> 16;
        if (base_class != PCI_BASE_CLASS_DISPLAY)
            continue;

        pci_set_master(dev);
        if (pci_is_pcie(dev)) {
            pcie_capability_clear_and_set_word(
                dev,
                PCI_EXP_DEVCTL,
                0,
                PCI_EXP_DEVCTL_RELAX_EN | PCI_EXP_DEVCTL_NOSNOOP_EN | PCI_EXP_DEVCTL_EXT_TAG
            );
            pcie_set_readrq(dev, 4096);
            pcie_set_mps(dev, 128 << dev->pcie_mpss);
            tuned++;
        }
    }

    pr_info("tskkZX-gpu: Ring-0 PCIe RelaxedOrdering + NoSnoop + ExtendedTag + 4KB applied to %d GPU(s)\n", tuned);
    return 0;
}

static void __exit tskkzx_gpu_bar_exit(void)
{
    pr_info("tskkZX-gpu: unloaded\n");
}

module_init(tskkzx_gpu_bar_init);
module_exit(tskkzx_gpu_bar_exit);

MODULE_LICENSE("GPL");
MODULE_AUTHOR("tskkZX");
MODULE_DESCRIPTION("tskkZX Ring-0 GPU PCIe ExtendedTag & DMA Payload");
