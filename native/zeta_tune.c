#define _GNU_SOURCE
#include <fcntl.h>
#include <sched.h>
#include <stdint.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <unistd.h>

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

/* Direct C syscall to set SCHED_RR real-time priority without spawning chrt */
int zeta_set_rt_rr(int pid, int prio) {
    struct sched_param sp;
    sp.sched_priority = prio;
    return sched_setscheduler(pid, SCHED_RR, &sp);
}
