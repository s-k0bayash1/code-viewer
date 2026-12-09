#ifndef NET_SOCK_H
#define NET_SOCK_H

int sock_open(const char *host, int port);
int sock_close(int fd);

#endif
