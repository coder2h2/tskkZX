#define _GNU_SOURCE
#include <dlfcn.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <sys/prctl.h>
#include <sys/socket.h>

static int (*real_socket)(int domain, int type, int protocol) = 0;

__attribute__((constructor))
static void tskkzx_hook_init(void) {
    real_socket = dlsym(RTLD_NEXT, "socket");
    /* Drop timer slack to 1ns for every launched game/app */
    prctl(PR_SET_TIMERSLACK, 1UL, 0, 0, 0);
}

int socket(int domain, int type, int protocol) {
    if (!real_socket) {
        real_socket = dlsym(RTLD_NEXT, "socket");
    }
    int fd = real_socket(domain, type, protocol);
    if (fd >= 0 && (domain == AF_INET || domain == AF_INET6) && (type & SOCK_STREAM)) {
        int one = 1;
        int busy = 50;
        setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof(one));
        setsockopt(fd, SOL_SOCKET, SO_BUSY_POLL, &busy, sizeof(busy));
    }
    return fd;
}
