#include "sock.h"

int sock_open(const char *host, int port) {
    (void)host;
    return port > 0 ? 3 : -1;
}

int sock_close(int fd) {
    return fd >= 0 ? 0 : -1;
}
