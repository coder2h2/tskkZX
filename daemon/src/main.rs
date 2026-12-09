use std::ffi::CString;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::Duration;

extern "C" {
    fn zeta_hold_dma_latency() -> i32;
    fn zeta_lock_memory();
    fn zeta_zero_timerslack();
    fn zeta_set_rt_rr(pid: i32, prio: i32) -> i32;
    fn zeta_set_rt_io(pid: i32) -> i32;
    fn zeta_warm_hugepages();
    fn zeta_prewarm_file(path: *const std::ffi::c_char) -> i32;
    fn zeta_disable_spec_mitigations();
    fn zeta_cpu_payload();
}

const COMPOSITOR_TRIGGERS: &[&str] = &[
    "kwin_wayland",
    "xwayland",
    "gnome-shell",
    "pipewire",
];

const GAME_TRIGGERS: &[&str] = &[
    "gamescope",
    "steam",
    "wine64-preloader",
    "vkcube",
    "retroarch",
    "godot",
];

const CODE_TRIGGERS: &[&str] = &[
    "rustc", "cargo", "kotlinc", "clangd", "gcc", "g++", "ld", "lld", "ld.lld", "mold", "rubyc",
];

fn is_kernel_thread(proc_path: &Path) -> bool {
    fs::read(proc_path.join("cmdline"))
        .map(|b| b.is_empty())
        .unwrap_or(true)
}

fn detect_cpu_range() -> Option<String> {
    // 1. Prefer Intel Hybrid P-cores if present (/sys/devices/cpu_core/cpus)
    if let Ok(pcores) = fs::read_to_string("/sys/devices/cpu_core/cpus") {
        let trimmed = pcores.trim();
        if !trimmed.is_empty() && trimmed != "0" {
            // Keep Core 0 for IRQs if range starts with 0-
            if let Some(rest) = trimmed.strip_prefix("0-") {
                return Some(format!("1-{rest}"));
            }
            return Some(trimmed.to_string());
        }
    }

    // 2. Prefer single L3 cache / AMD CCD0 domain (avoid cross-CCD Infinity Fabric latency)
    if let Ok(l3) = fs::read_to_string("/sys/devices/system/cpu/cpu0/cache/index3/shared_cpu_list") {
        let trimmed = l3.trim();
        if let Some(rest) = trimmed.strip_prefix("0-") {
            if let Ok(end) = rest.parse::<usize>() {
                if end >= 3 {
                    return Some(format!("1-{end}"));
                }
            }
        }
    }

    // 3. Fallback: all cores except Core 0
    let cpus = fs::read_dir("/sys/devices/system/cpu")
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name();
            let s = name.to_string_lossy();
            s.starts_with("cpu") && s[3..].bytes().all(|b| b.is_ascii_digit()) && !s[3..].is_empty()
        })
        .count();

    if cpus >= 2 {
        Some(format!("1-{}", cpus - 1))
    } else {
        None
    }
}

fn total_ram_gb() -> u64 {
    fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("MemTotal:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|n| n.parse::<u64>().ok())
        })
        .map(|kb| kb / (1024 * 1024))
        .unwrap_or(0)
}

fn boost_gpus_software() {
    if let Ok(cards) = fs::read_dir("/sys/class/drm") {
        for card in cards.flatten() {
            let path = card.path();
            let dpm = path.join("device/power_dpm_force_performance_level");
            if dpm.exists() {
                let _ = fs::write(dpm, "high");
            }
            let pp_mode = path.join("device/pp_power_profile_mode");
            if pp_mode.exists() {
                let _ = fs::write(pp_mode, "1");
            }
            let max_freq = path.join("gt_max_freq_mhz");
            let min_freq = path.join("gt_min_freq_mhz");
            let boost_freq = path.join("gt_boost_freq_mhz");
            if max_freq.exists() {
                if let Ok(val) = fs::read_to_string(&max_freq) {
                    let v = val.trim();
                    if min_freq.exists() {
                        let _ = fs::write(min_freq, v);
                    }
                    if boost_freq.exists() {
                        let _ = fs::write(boost_freq, v);
                    }
                }
            }
            let mclk_od = path.join("device/pp_mclk_od");
            if mclk_od.exists() {
                let _ = fs::write(mclk_od, "5");
            }
            // AMD GPU board power-limit unlock (power1_cap -> power1_cap_max)
            if let Ok(hwmons) = fs::read_dir(path.join("device/hwmon")) {
                for hw in hwmons.flatten() {
                    let cap_max = hw.path().join("power1_cap_max");
                    let cap = hw.path().join("power1_cap");
                    if cap_max.exists() && cap.exists() {
                        if let Ok(val) = fs::read_to_string(&cap_max) {
                            let _ = fs::write(cap, val.trim());
                        }
                    }
                }
            }
        }
    }
    let _ = Command::new("nvidia-smi").args(["-pm", "1"]).output();
    if let Ok(out) = Command::new("nvidia-smi")
        .args(["--query-gpu=power.max_limit", "--format=csv,noheader,nounits"])
        .output()
    {
        if out.status.success() {
            if let Some(max_w) = String::from_utf8_lossy(&out.stdout).lines().next() {
                let trimmed = max_w.trim();
                if !trimmed.is_empty() {
                    let _ = Command::new("nvidia-smi").args(["-pl", trimmed]).output();
                }
            }
        }
    }
}

fn boost_storage_and_vm(ram_gb: u64) {
    let _ = fs::write("/sys/kernel/mm/transparent_hugepage/enabled", "always");
    let _ = fs::write("/sys/kernel/mm/transparent_hugepage/defrag", "defer+madvise");

    // Pre-allocate 2GB static HugePages & disable swap/zram on >=16GB RAM machines
    if ram_gb >= 16 {
        let _ = fs::write("/proc/sys/vm/nr_hugepages", "1024");
        let _ = Command::new("swapoff").arg("-a").output();
    }

    if let Ok(blocks) = fs::read_dir("/sys/block") {
        for blk in blocks.flatten() {
            let name = blk.file_name().to_string_lossy().to_string();
            let q = blk.path().join("queue");
            if name.starts_with("nvme") {
                let _ = fs::write(q.join("scheduler"), "none");
                let _ = fs::write(q.join("nomerges"), "2");
                let _ = fs::write(q.join("iostats"), "0");
            } else if name.starts_with("sd") {
                let _ = fs::write(q.join("scheduler"), "mq-deadline");
            }
            let _ = fs::write(q.join("rq_affinity"), "2");
            let _ = fs::write(q.join("read_ahead_kb"), "512");
        }
    }
}

fn pin_irqs_to_core0() {
    if let Ok(irqs) = fs::read_dir("/proc/irq") {
        for entry in irqs.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
                let aff = entry.path().join("smp_affinity_list");
                if aff.exists() {
                    let _ = fs::write(aff, "0");
                }
            }
        }
    }
}

fn apply_zeta_tuning() {
    let ram_gb = total_ram_gb();
    let sysctls = [
        ("vm.swappiness", "0"),
        ("vm.overcommit_memory", "1"),
        ("vm.dirty_ratio", "40"),
        ("vm.dirty_background_ratio", "10"),
        ("vm.vfs_cache_pressure", "50"),
        ("vm.compaction_proactiveness", "0"),
        ("vm.extfrag_threshold", "0"),
        ("vm.watermark_scale_factor", "10"),
        ("vm.page-cluster", "0"),
        ("vm.stat_interval", "60"),
        ("kernel.sched_autogroup_enabled", "0"),
        ("kernel.sched_rt_runtime_us", "-1"),
        ("kernel.nmi_watchdog", "0"),
        ("kernel.numa_balancing", "0"),
        ("kernel.split_lock_mitigate", "0"),
        ("kernel.timer_migration", "0"),
        ("kernel.perf_event_paranoid", "-1"),
        ("net.core.default_qdisc", "fq"),
        ("net.ipv4.tcp_congestion_control", "bbr"),
        ("net.ipv4.tcp_low_latency", "1"),
        ("net.core.busy_poll", "50"),
        ("net.core.busy_read", "50"),
        ("net.core.somaxconn", "65535"),
        ("net.core.rmem_max", "16777216"),
        ("net.core.wmem_max", "16777216"),
        ("net.core.netdev_max_backlog", "16384"),
        ("fs.aio-max-nr", "1048576"),
    ];
    for (k, v) in sysctls {
        let _ = Command::new("sysctl")
            .args(["-w", &format!("{k}={v}")])
            .output();
    }

    // Disable global USB autosuspend & audio codec power-save
    let _ = fs::write("/sys/module/usbcore/parameters/autosuspend", "-1");
    let _ = fs::write("/sys/module/snd_hda_intel/parameters/power_save", "0");

    // Force SATA / AHCI Link Power Management to max_performance
    if let Ok(hosts) = fs::read_dir("/sys/class/scsi_host") {
        for h in hosts.flatten() {
            let lpm = h.path().join("link_power_management_policy");
            if lpm.exists() {
                let _ = fs::write(lpm, "max_performance");
            }
        }
    }

    let _ = fs::write("/sys/devices/system/cpu/cpufreq/boost", "1");
    let _ = fs::write("/sys/devices/system/cpu/intel_pstate/no_turbo", "0");

    if let Ok(entries) = fs::read_dir("/sys/devices/system/cpu") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if s.starts_with("cpu") && s[3..].bytes().all(|b| b.is_ascii_digit()) {
                let cpufreq = entry.path().join("cpufreq");
                let gov = cpufreq.join("scaling_governor");
                if gov.exists() {
                    let _ = fs::write(gov, "performance");
                }
                let epp = cpufreq.join("energy_performance_preference");
                if epp.exists() {
                    let _ = fs::write(epp, "performance");
                }
                // Lock scaling_min_freq = cpuinfo_max_freq so CPU clocks never drop
                let max_f = cpufreq.join("cpuinfo_max_freq");
                let min_f = cpufreq.join("scaling_min_freq");
                if max_f.exists() && min_f.exists() {
                    if let Ok(val) = fs::read_to_string(&max_f) {
                        let _ = fs::write(min_f, val.trim());
                    }
                }
                // Disable ALL cpuidle states >= state1 (keep C0 active)
                if let Ok(states) = fs::read_dir(entry.path().join("cpuidle")) {
                    for st in states.flatten() {
                        let st_name = st.file_name().to_string_lossy().to_string();
                        if let Some(num_str) = st_name.strip_prefix("state") {
                            if let Ok(n) = num_str.parse::<u32>() {
                                if n >= 1 {
                                    let _ = fs::write(st.path().join("disable"), "1");
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pin_irqs_to_core0();
    boost_gpus_software();
    boost_storage_and_vm(ram_gb);

    if ram_gb >= 6 {
        let tmpfs_size = if ram_gb >= 12 { "size=4G,noatime" } else { "size=2G,noatime" };
        let _ = fs::create_dir_all("/tmp/tskkZX-build");
        let mounts = fs::read_to_string("/proc/mounts").unwrap_or_default();
        if !mounts.contains("/tmp/tskkZX-build") {
            let _ = Command::new("mount")
                .args(["-t", "tmpfs", "-o", tmpfs_size, "tmpfs", "/tmp/tskkZX-build"])
                .output();
        }
    }

    let env_vars = "\
CARGO_TARGET_DIR=/tmp/tskkZX-build
RADV_PERFTEST=gpl
AMD_VULKAN_ICD=RADV
__GL_SHADER_DISK_CACHE=1
__GL_SHADER_DISK_CACHE_SKIP_CLEANUP=1
__GL_THREADED_OPTIMIZATIONS=1
MESA_SHADER_CACHE_MAX_SIZE=4G
DXVK_ASYNC=1
WINE_FSR=1
";
    let _ = fs::create_dir_all("/etc/environment.d");
    let _ = fs::write("/etc/environment.d/90-tskkZX.conf", env_vars);
    let _ = fs::write(
        "/etc/profile.d/tskkZX-env.sh",
        "export CARGO_TARGET_DIR=/tmp/tskkZX-build\nexport RADV_PERFTEST=gpl\nexport AMD_VULKAN_ICD=RADV\nexport __GL_SHADER_DISK_CACHE=1\nexport __GL_SHADER_DISK_CACHE_SKIP_CLEANUP=1\nexport __GL_THREADED_OPTIMIZATIONS=1\nexport MESA_SHADER_CACHE_MAX_SIZE=4G\nexport DXVK_ASYNC=1\nexport WINE_FSR=1\n",
    );
}

fn prewarm_process_libs(pid: u32) {
    if let Ok(exe) = fs::read_link(format!("/proc/{pid}/exe")) {
        if let Ok(c_path) = CString::new(exe.to_string_lossy().as_bytes()) {
            unsafe {
                let _ = zeta_prewarm_file(c_path.as_ptr());
            }
        }
    }
    if let Ok(maps) = fs::read_to_string(format!("/proc/{pid}/maps")) {
        let mut count = 0usize;
        for line in maps.lines() {
            if count >= 16 {
                break;
            }
            if let Some(path) = line.split_whitespace().last() {
                if path.starts_with('/')
                    && (path.contains("vulkan")
                        || path.contains("radeonsi")
                        || path.contains("nvidia")
                        || path.contains("dxvk")
                        || path.contains("llvm")
                        || path.contains("rustc"))
                {
                    if let Ok(c_path) = CString::new(path) {
                        unsafe {
                            let _ = zeta_prewarm_file(c_path.as_ptr());
                        }
                        count += 1;
                    }
                }
            }
        }
    }
}

fn boost_pid(pid: u32, cpu_range: Option<&str>, is_game: bool) {
    let pid_str = pid.to_string();
    let _ = fs::write(format!("/proc/{pid}/oom_score_adj"), "-1000");
    prewarm_process_libs(pid);
    if let Some(range) = cpu_range {
        let _ = Command::new("taskset")
            .args(["-apc", range, &pid_str])
            .output();
    }
    let _ = Command::new("renice")
        .args(["-n", "-20", "-p", &pid_str])
        .output();
    unsafe {
        let _ = zeta_set_rt_io(pid as i32);
    }

    if is_game {
        // Direct C syscall for SCHED_RR real-time priority 10
        unsafe {
            let _ = zeta_set_rt_rr(pid as i32, 10);
        }
        if let Ok(devs) = fs::read_dir("/sys/bus/usb/devices") {
            for dev in devs.flatten() {
                let ctrl = dev.path().join("power/control");
                if ctrl.exists() {
                    let _ = fs::write(ctrl, "on");
                }
            }
        }
    }
}

fn main() {
    println!("[tskkZX.m] starting ZETA EXTREME performance daemon (Rust + C + COBOL + Kotlin)");
    unsafe {
        zeta_lock_memory();
        zeta_zero_timerslack();
        zeta_disable_spec_mitigations();
        zeta_warm_hugepages();
        zeta_cpu_payload();
        if zeta_hold_dma_latency() == 1 {
            println!("[tskkZX.m] /dev/cpu_dma_latency = 0us locked (C0 poll)");
        }
    }
    apply_zeta_tuning();
    let cpu_range = detect_cpu_range();
    let mut boosted: Vec<u32> = Vec::new();
    let mut current_mode = "INIT";

    loop {
        boosted.retain(|pid| Path::new(&format!("/proc/{pid}")).exists());

        let mut detected = "ZETA_READY";
        if let Ok(entries) = fs::read_dir("/proc") {
            for entry in entries.flatten() {
                let fname = entry.file_name();
                let pid_str = fname.to_string_lossy();
                if let Ok(pid) = pid_str.parse::<u32>() {
                    if is_kernel_thread(&entry.path()) {
                        continue;
                    }
                    if let Ok(comm) = fs::read_to_string(entry.path().join("comm")) {
                        let c = comm.trim().to_ascii_lowercase();
                        let is_game = GAME_TRIGGERS.iter().any(|t| c.contains(t));
                        let is_code = CODE_TRIGGERS.iter().any(|t| c == *t);
                        let is_comp = COMPOSITOR_TRIGGERS.iter().any(|t| c.contains(t));
                        if is_game {
                            detected = "ZETA_GAMING_ACTIVE";
                        } else if is_code && detected == "ZETA_READY" {
                            detected = "ZETA_CODING_ACTIVE";
                        }
                        if (is_game || is_code) && !boosted.contains(&pid) {
                            boost_pid(pid, cpu_range.as_deref(), is_game);
                            boosted.push(pid);
                        } else if is_comp && !boosted.contains(&pid) {
                            let pid_str = pid.to_string();
                            let _ = fs::write(format!("/proc/{pid}/oom_score_adj"), "-500");
                            let _ = Command::new("renice").args(["-n", "-15", "-p", &pid_str]).output();
                            unsafe {
                                let _ = zeta_set_rt_rr(pid as i32, 5);
                            }
                            boosted.push(pid);
                        }
                    }
                }
            }
        }

        if detected != current_mode {
            current_mode = detected;
            let _ = fs::write("/run/tskkZX-status", format!("{detected}\n"));
            println!("[tskkZX.m] State -> {detected}");
        }

        thread::sleep(Duration::from_millis(200));
    }
}
