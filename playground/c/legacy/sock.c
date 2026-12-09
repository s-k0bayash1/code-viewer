/* 旧版。net/sock.c と同じ名前の関数がある */
int sock_open(const char *host, int port) {
    (void)host;
    (void)port;
    return -1;
}
