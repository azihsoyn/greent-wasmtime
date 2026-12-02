/* Thread-per-connection TCP echo server, written the plain blocking way.
 * Serves CONNECTIONS connections (one pthread each, joined at the end) and exits.
 *
 *   WASI:   greent --tcplisten 127.0.0.1:PORT echo.wasm CONNECTIONS
 *           (the listening socket is fd 3, handed in by the runtime)
 *   native: ./echo-native CONNECTIONS PORT
 */
#include <errno.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>
#ifndef __wasi__
#include <arpa/inet.h>
#include <netinet/in.h>
#endif

#define STACK_SIZE (64 * 1024)
#define BUF_SIZE 4096
#define WASI_LISTEN_FD 3
#define BACKLOG 4096

static void *serve(void *arg) {
    int fd = (int)(long)arg;
    char buf[BUF_SIZE];
    long total = 0;
    for (;;) {
        ssize_t n = recv(fd, buf, sizeof buf, 0);
        if (n == 0) break;
        if (n < 0) { perror("recv"); exit(1); }
        for (ssize_t off = 0; off < n;) {
            ssize_t w = send(fd, buf + off, n - off, 0);
            if (w < 0) { perror("send"); exit(1); }
            off += w;
        }
        total += n;
    }
    close(fd);
    return (void *)total;
}

static int listener(int argc, char **argv) {
#ifdef __wasi__
    (void)argc; (void)argv;
    return WASI_LISTEN_FD;
#else
    if (argc < 3) { fprintf(stderr, "usage: echo-native CONNECTIONS PORT\n"); exit(2); }
    int l = socket(AF_INET, SOCK_STREAM, 0);
    int one = 1;
    setsockopt(l, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one);
    struct sockaddr_in a = { .sin_family = AF_INET, .sin_port = htons(atoi(argv[2])) };
    a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    if (bind(l, (struct sockaddr *)&a, sizeof a) || listen(l, BACKLOG)) { perror("listen"); exit(1); }
    return l;
#endif
}

int main(int argc, char **argv) {
    int connections = argc > 1 ? atoi(argv[1]) : 1;
    int l = listener(argc, argv);
    pthread_t *threads = calloc(connections, sizeof *threads);
    pthread_attr_t attr;
    pthread_attr_init(&attr);
    pthread_attr_setstacksize(&attr, STACK_SIZE);
    for (int i = 0; i < connections; i++) {
        int c = accept(l, NULL, NULL);
        if (c < 0) { perror("accept"); return 1; }
        int err = pthread_create(&threads[i], &attr, serve, (void *)(long)c);
        if (err) { fprintf(stderr, "pthread_create failed at connection %d: %s\n", i, strerror(err)); return 1; }
    }
    long bytes = 0;
    for (int i = 0; i < connections; i++) {
        void *r;
        pthread_join(threads[i], &r);
        bytes += (long)r;
    }
    printf("served connections=%d bytes=%ld\n", connections, bytes);
    return 0;
}
