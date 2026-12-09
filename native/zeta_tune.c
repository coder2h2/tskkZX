#define _GNU_SOURCE
#include <fcntl.h>
#include <sched.h>
#include <stdint.h>
#include <sys/mman.h>
#include <sys/prctl.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

#ifndef PR_SET_SPECULATION_CTRL
#define PR_SET_SPECULATION_CTRL 53
#endif
#ifndef PR_SPEC_STORE_BYPASS
#define PR_SPEC_STORE_BYPASS 0
#endif
#ifndef PR_SPEC_INDIRECT_BRANCH
#define PR_SPEC_INDIRECT_BRANCH 1
#endif
#ifndef PR_SPEC_ENABLE
#define PR_SPEC_ENABLE 2
#endif

static int dma_latency_fd = -1;

/* Hold /dev/cpu_dma_latency at 0 us so the kernel keeps all CPUs in C0 */
int zeta_hold_dma_latency(void) {
    if (dma_latency_fd >= 0) {
        return 1;
    }
    int fd = open("/dev/cpu_dma_latency", O_WRONLY);
    if (fd < 0) {
        return 0;
    }
    int32_t zero = 0;
    if (write(fd, &zero, sizeof(zero)) != sizeof(zero)) {
        close(fd);
        return 0;
    }
    dma_latency_fd = fd;
    return 1;
}

/* Lock daemon memory pages in RAM and unlock memlock rlimit */
void zeta_lock_memory(void) {
    struct rlimit rl;
    rl.rlim_cur = RLIM_INFINITY;
    rl.rlim_max = RLIM_INFINITY;
    setrlimit(RLIMIT_MEMLOCK, &rl);
    mlockall(MCL_CURRENT | MCL_FUTURE);
}

/* Set kernel timer slack to 1ns instead of default 50,000ns */
void zeta_zero_timerslack(void) {
    prctl(PR_SET_TIMERSLACK, 1UL, 0, 0, 0);
}

/* Direct C syscall for SCHED_RR real-time priority */
int zeta_set_rt_rr(int pid, int prio) {
    struct sched_param sp;
    sp.sched_priority = prio;
    return sched_setscheduler(pid, SCHED_RR, &sp);
}

/* Direct C syscall for Real-Time I/O priority (IOPRIO_CLASS_RT = 1, level 0) */
int zeta_set_rt_io(int pid) {
    int ioprio = (1 << 13) | 0;
    return (int)syscall(SYS_ioprio_set, 1, pid, ioprio);
}

/* Warm up kernel 2MB Transparent HugePage allocator at startup */
void zeta_warm_hugepages(void) {
    size_t sz = 2UL * 1024UL * 1024UL;
    void *p = mmap(NULL, sz, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p != MAP_FAILED) {
        madvise(p, sz, MADV_HUGEPAGE);
        volatile char *c = (volatile char *)p;
        c[0] = 1;
        c[sz - 1] = 1;
        munmap(p, sz);
    }
}

/* Pre-fault an executable or Vulkan/compiler .so into RAM page cache before first stall */
int zeta_prewarm_file(const char *path) {
    int fd = open(path, O_RDONLY);
    if (fd < 0) {
        return -1;
    }
    struct stat st;
    if (fstat(fd, &st) == 0 && st.st_size > 0 && st.st_size <= (256L * 1024L * 1024L)) {
        posix_fadvise(fd, 0, st.st_size, POSIX_FADV_WILLNEED);
    }
    close(fd);
    return 0;
}

/* Disable per-process Spectre v2/v4 speculation barriers on UEFI boots */
void zeta_disable_spec_mitigations(void) {
    prctl(PR_SET_SPECULATION_CTRL, PR_SPEC_STORE_BYPASS, PR_SPEC_ENABLE, 0, 0);
    prctl(PR_SET_SPECULATION_CTRL, PR_SPEC_INDIRECT_BRANCH, PR_SPEC_ENABLE, 0, 0);
}

/* Custom CPU payload: wake turbo PLLs and warm L1/L2 caches & branch predictor */
void zeta_cpu_payload(void) {
    volatile uint64_t acc = 0x9E3779B97F4A7C15ULL;
    uint64_t buf[64];
    for (int i = 0; i < 64; i++) {
        buf[i] = (uint64_t)i * 0xBF58476D1CE4E5B9ULL;
    }
    for (int round = 0; round < 4096; round++) {
        int idx = (int)(acc & 63);
        __builtin_prefetch(&buf[(idx + 8) & 63], 0, 3);
        acc ^= buf[idx] + (uint64_t)round;
        acc = (acc << 13) | (acc >> 51);
    }
}
