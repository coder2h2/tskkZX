obj-m += tskkzx_ring0.o tskkzx_qos.o tskkzx_gpu_bar.o tskkzx_hotplug.o tskkzx_pcie_fabric.o

KDIR ?= /lib/modules/$(shell uname -r)/build
USE_LLVM := $(shell grep -q '^CONFIG_CC_IS_CLANG=y' $(KDIR)/.config 2>/dev/null && echo LLVM=1)

all:
	$(MAKE) -C $(KDIR) M=$(CURDIR) $(USE_LLVM) modules

clean:
	$(MAKE) -C $(KDIR) M=$(CURDIR) $(USE_LLVM) clean
