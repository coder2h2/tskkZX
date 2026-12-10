# tskkZX (Zeta Extreme)

**Warning:** `tskkZX` disables CPU security mitigations (`mitigations=off`, `IA32_SPEC_CTRL=0`), `BD PROCHOT`, deep CPU C-states, split-lock throttling, and PCIe ASPM for maximum raw throughput and lowest latency. Use at your own risk.

---

## What `tskkZX` Does

### Pre-Boot (`tskkZX.efi` / `tskkZX.k`)
* **CPU MSR Overdrive:** `IA32_ENERGY_PERF_BIAS=0`, `IA32_SPEC_CTRL=0`, `IA32_PAT` Write-Combining, RAPL PL1/PL2 unlock, Intel L1/L2 Hardware Prefetchers forced ON (`0x1A4`), Package C-States capped (`0xE2`), and `BD PROCHOT` disabled (`0x1FC`) — all `#GP`-protected.
* **PCIe GPU & Root Port Tuning:** Scans all 8 PCI functions, sets `MaxReadReq=4096B`, **Extended Tag Field** (256 in-flight requests), Relaxed Ordering, No Snoop, and disables **ASPM L0s/L1** on both GPU endpoints and PCIe Root Ports (`0x06/0x04`).
* **BIOS Boot Flags:** `nokaslr mitigations=off transparent_hugepage=always nowatchdog audit=0 tsc=reliable clocksource=tsc split_lock_detect=off intel_idle.max_cstate=1 processor.max_cstate=1`

### Userspace (`tskkZXd` via `tskkZX.service`)
* **CPU & IRQs:** Enables turbo boost + `performance` governor/EPP, disables deep `cpuidle` states (`>= state2`), and pins hardware IRQs (`/proc/irq/*/smp_affinity_list`) to Core 0.
* **GPU Software:** AMD DPM `high` + 3D Full Screen profile, Intel iGPU/Arc min→max clock lock, Nvidia persistence mode (`nvidia-smi -pm 1`), and `/etc/environment.d/90-tskkZX.conf` (`RADV_PERFTEST=gpl`, `__GL_THREADED_OPTIMIZATIONS=1`, `DXVK_ASYNC=1`, `WINE_FSR=1`).
* **Kernel, Storage & Memory:** `kernel.split_lock_mitigate=0`, `kernel.numa_balancing=0`, `vm.page-cluster=0`, `vm.compaction_proactiveness=0`, `kernel.nmi_watchdog=0`, NVMe `scheduler=none` + `nomerges=2` + `iostats=0`, `transparent_hugepage=always`, `2G tmpfs` at `/tmp/tskkZX-build`.
* **Process Boosting:** Pins detected games/compilers off Core 0 (`taskset 1..N-1`) with `renice -20`, `ionice -c 1 -n 0`, and disables USB autosuspend while gaming.

---

## Install

Download from **Releases** and run:
```bash
# AMD64 / x86_64
sudo bash tskkZX-install-x86_64.sh

# ARM64
sudo bash tskkZX-install-arm64.sh
```

## Verify
```bash
systemctl status tskkZX.service
cat /run/tskkZX-status
```

### Steam / Game Launch Option
Use `tskkzx-run` to activate the `LD_PRELOAD` `TCP_NODELAY` + `MADV_HUGEPAGE` + `1 ns` timerslack hook on any game:
```bash
tskkzx-run %command%
```
