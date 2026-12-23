// Disposable API 1 tool for the signed helper tests. Never contact a remote host.
#include <arpa/inet.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
int main(void) {
    char line[512];
    if (!fgets(line, sizeof(line), stdin)) return 1;
    int port = atoi(line);
    if (port == 0) return 7;
    if (port == 2) {
        puts("bad JSON");
        puts("{\"cmd\":\"window_assets\",\"req\":17}");
        fflush(stdout);
        for (int i = 0; i < 2; ++i) {
            if (!fgets(line, sizeof(line), stdin)) return 1;
            fputs(line, stdout);
        }
        puts("{\"cmd\":\"play\"}");
    } else if (port == 1) {
        fputs("{", stdout);
    } else {
        int fd = socket(AF_INET, SOCK_STREAM, 0);
        struct sockaddr_in addr = { .sin_family = AF_INET, .sin_port = htons(port),
                                    .sin_addr.s_addr = htonl(INADDR_LOOPBACK) };
        int allowed = fd >= 0 && connect(fd, (struct sockaddr *)&addr, sizeof(addr)) == 0;
        printf("{\"cmd\":\"status\",\"connected\":%s}\n", allowed ? "true" : "false");
        if (fd >= 0) close(fd);
    }
    fflush(stdout);
    for (;;) pause();
}
