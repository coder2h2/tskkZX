use x86_64::instructions::port::Port;

const PCI_CONFIG_ADDR: u16 = 0x0CF8;
const PCI_CONFIG_DATA: u16 = 0x0CFC;

unsafe fn pci_read32(bus: u8, dev: u8, func: u8, offset: u8) -> u32 {
    let addr: u32 = 0x8000_0000
        | ((bus as u32) << 16)
        | ((dev as u32) << 11)
        | ((func as u32) << 8)
        | ((offset as u32) & 0xFC);
    Port::<u32>::new(PCI_CONFIG_ADDR).write(addr);
    Port::<u32>::new(PCI_CONFIG_DATA).read()
}

unsafe fn pci_write32(bus: u8, dev: u8, func: u8, offset: u8, val: u32) {
    let addr: u32 = 0x8000_0000
        | ((bus as u32) << 16)
        | ((dev as u32) << 11)
        | ((func as u32) << 8)
        | ((offset as u32) & 0xFC);
    Port::<u32>::new(PCI_CONFIG_ADDR).write(addr);
    Port::<u32>::new(PCI_CONFIG_DATA).write(val);
}

pub unsafe fn boost_pcie_zeta() -> (u32, u32) {
    let mut endpoints = 0u32;
    let mut root_ports = 0u32;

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

                // Tune GPUs (0x03), NVMe/Storage (0x01), Network (0x02), and PCIe Bridges (0x06/0x04)
                let is_endpoint = base_class == 0x03 || base_class == 0x01 || base_class == 0x02;
                let is_pcie_bridge = base_class == 0x06 && sub_class == 0x04;

                if !is_endpoint && !is_pcie_bridge {
                    continue;
                }

                if is_endpoint {
                    endpoints += 1;
                    let cmd = pci_read32(bus, dev, func, 0x04);
                    pci_write32(bus, dev, func, 0x04, cmd | 0x16);

                    let cache_lat = pci_read32(bus, dev, func, 0x0C);
                    pci_write32(bus, dev, func, 0x0C, (cache_lat & !0x0000_FF00) | 0x0000_F800);
                } else {
                    root_ports += 1;
                }

                // PCIe Capability (0x10): MaxPayload + 4KB MaxReadReq + Extended Tag + Relaxed Ordering + No Snoop + ASPM OFF
                let mut cap_ptr = (pci_read32(bus, dev, func, 0x34) & 0xFF) as u8;
                while cap_ptr != 0 {
                    let cap_hdr = pci_read32(bus, dev, func, cap_ptr);
                    if (cap_hdr & 0xFF) == 0x10 {
                        if is_endpoint {
                            let dev_cap = pci_read32(bus, dev, func, cap_ptr + 0x04);
                            let max_mps = dev_cap & 0b111;
                            let dev_ctrl = pci_read32(bus, dev, func, cap_ptr + 0x08);
                            let tuned = (dev_ctrl & !((0b111 << 12) | (0b111 << 5)))
                                | (0b101 << 12)   // MaxReadReq = 4096B
                                | (max_mps << 5) // MaxPayloadSize = hardware max
                                | (1 << 8)       // Extended Tag Field (256 in-flight requests)
                                | (1 << 4)       // Relaxed Ordering
                                | (1 << 11);     // No Snoop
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
    (endpoints, root_ports)
}
