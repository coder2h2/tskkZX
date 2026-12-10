// SPDX-License-Identifier: GPL-2.0
#include <linux/init.h>
#include <linux/kernel.h>
#include <linux/module.h>
#include <linux/pci.h>

static int __init tskkzx_pcie_fabric_init(void)
{
    struct pci_dev *dev = NULL;
    int tuned = 0;

    for_each_pci_dev(dev) {
        u8 base_class = dev->class >> 16;
        if (base_class != PCI_BASE_CLASS_STORAGE &&
            base_class != PCI_BASE_CLASS_NETWORK &&
            base_class != PCI_BASE_CLASS_BRIDGE)
            continue;

        if (base_class != PCI_BASE_CLASS_BRIDGE)
            pci_set_master(dev);

        if (pci_is_pcie(dev)) {
            if (base_class != PCI_BASE_CLASS_BRIDGE) {
                pcie_capability_clear_and_set_word(
                    dev,
                    PCI_EXP_DEVCTL,
                    0,
                    PCI_EXP_DEVCTL_RELAX_EN | PCI_EXP_DEVCTL_NOSNOOP_EN | PCI_EXP_DEVCTL_EXT_TAG
                );
                pcie_set_readrq(dev, 4096);
                pcie_set_mps(dev, 128 << dev->pcie_mpss);
            }
            /* Disable ASPM L0s/L1 in Ring-0 across NVMe, Network & PCIe Bridges */
            pcie_capability_clear_word(dev, PCI_EXP_LNKCTL, PCI_EXP_LNKCTL_ASPMC);
            tuned++;
        }
    }

    pr_info("tskkZX-pcie: Ring-0 ASPM=OFF + MaxPayload + ExtendedTag applied to %d PCIe fabric device(s)\n", tuned);
    return 0;
}

static void __exit tskkzx_pcie_fabric_exit(void)
{
    pr_info("tskkZX-pcie: unloaded\n");
}

module_init(tskkzx_pcie_fabric_init);
module_exit(tskkzx_pcie_fabric_exit);

MODULE_LICENSE("GPL");
MODULE_AUTHOR("tskkZX");
MODULE_DESCRIPTION("tskkZX Ring-0 Storage/Network/Bridge PCIe Fabric Payload");
