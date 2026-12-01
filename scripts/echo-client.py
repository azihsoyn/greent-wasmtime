#!/usr/bin/env python3
"""Client for guests/net-echo: opens CONNECTIONS connections at once, then sends
SIZE bytes on each and checks the echo. All connections are open before any
data flows, so the server holds every one of them in a blocking read at the
same time; with one greent worker that only works if a blocked read parks just
its green thread.

usage: scripts/echo-client.py PORT CONNECTIONS [SIZE]
"""
import socket, sys, threading, time

CONNECT_TIMEOUT_S = 10


def connect(port):
    deadline = time.monotonic() + CONNECT_TIMEOUT_S
    while True:
        try:
            return socket.create_connection(("127.0.0.1", port), timeout=CONNECT_TIMEOUT_S)
        except ConnectionRefusedError:
            if time.monotonic() > deadline:
                raise
            time.sleep(0.05)


def main():
    port, n = int(sys.argv[1]), int(sys.argv[2])
    size = int(sys.argv[3]) if len(sys.argv) > 3 else 100_000
    conns = [connect(port) for _ in range(n)]
    errors = []

    def run(i, s):
        try:
            payload = bytes((i + k) % 251 for k in range(size))
            sender = threading.Thread(target=lambda: (s.sendall(payload), s.shutdown(socket.SHUT_WR)))
            sender.start()
            got = bytearray()
            while chunk := s.recv(65536):
                got += chunk
            sender.join()
            if bytes(got) != payload:
                errors.append(f"connection {i}: got {len(got)} bytes, want {size}")
        except Exception as e:  # report every failing connection
            errors.append(f"connection {i}: {e}")
        finally:
            s.close()

    threads = [threading.Thread(target=run, args=(i, s)) for i, s in enumerate(conns)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    if errors:
        print("\n".join(errors))
        sys.exit(1)
    print(f"echo ok connections={n} bytes={n * size}")


if __name__ == "__main__":
    main()
