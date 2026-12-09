#include <stdio.h>
#include "net/sock.h"

static int verbose = 1;

int main(int argc, char **argv) {
    int fd = sock_open(argc > 1 ? argv[1] : "localhost", 8080);
    for (int i = 0; i < argc; i++) {
        if (verbose) printf("%s\n", argv[i]);
    }
    return sock_close(fd);
}
