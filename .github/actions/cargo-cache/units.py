"""Cargo's messages (JSON lines) of stdin into the file given, the rest
(a test's own output) on."""
import sys

with open(sys.argv[1], "ab") as used:
    for line in sys.stdin.buffer:
        if line.startswith(b'{"reason":'):
            used.write(line)
        else:
            sys.stdout.buffer.write(line)
            sys.stdout.buffer.flush()
