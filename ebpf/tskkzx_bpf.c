#include <linux/bpf.h>
#include <linux/tcp.h>
#include <linux/types.h>

#define SEC(name) __attribute__((section(name), used))

static int (*bpf_setsockopt)(void *ctx, int level, int optname, void *optval, int optlen) =
    (void *)BPF_FUNC_setsockopt;
static int (*bpf_get_current_comm)(void *buf, __u32 size) =
    (void *)BPF_FUNC_get_current_comm;
static void *(*bpf_map_lookup_elem)(void *map, const void *key) =
    (void *)BPF_FUNC_map_lookup_elem;

struct bpf_map_def {
    __u32 type;
    __u32 key_size;
    __u32 value_size;
    __u32 max_entries;
    __u32 map_flags;
};

SEC("maps")
struct bpf_map_def tskkzx_counters = {
    .type = BPF_MAP_TYPE_ARRAY,
    .key_size = sizeof(__u32),
    .value_size = sizeof(__u64),
    .max_entries = 2,
    .map_flags = 0,
};

/*
 * In-kernel sockops eBPF payload:
 * Forces TCP_NODELAY=1 and TCP_QUICKACK=1 on every new TCP connection
 * (works even for static binaries where LD_PRELOAD does not apply).
 */
SEC("sockops")
int tskkzx_sockops(struct bpf_sock_ops *skops)
{
    if (skops->op == BPF_SOCK_OPS_ACTIVE_ESTABLISHED_CB ||
        skops->op == BPF_SOCK_OPS_PASSIVE_ESTABLISHED_CB) {
        int one = 1;
        bpf_setsockopt(skops, 6 /* IPPROTO_TCP */, TCP_NODELAY, &one, sizeof(one));
        bpf_setsockopt(skops, 6 /* IPPROTO_TCP */, TCP_QUICKACK, &one, sizeof(one));

        __u32 key = 0;
        __u64 *cnt = bpf_map_lookup_elem(&tskkzx_counters, &key);
        if (cnt)
            __sync_fetch_and_add(cnt, 1);
    }
    return 1;
}

/*
 * In-kernel sched_process_exec tracepoint payload:
 * Tracks process execs in-kernel with zero polling overhead.
 */
SEC("tracepoint/sched/sched_process_exec")
int tskkzx_exec_trace(void *ctx)
{
    char comm[16] = {};
    bpf_get_current_comm(comm, sizeof(comm));

    __u32 key = 1;
    __u64 *cnt = bpf_map_lookup_elem(&tskkzx_counters, &key);
    if (cnt)
        __sync_fetch_and_add(cnt, 1);
    return 0;
}

char _license[] SEC("license") = "GPL";
