import json
import socket
import time
from pathlib import Path

base = Path("/run/faced")
server = socket.socket(socket.AF_UNIX)
server.bind(str(base / "faced.sock"))
(base / "faced.sock").chmod(0o666)
server.listen()
while True:
    connection, _ = server.accept()
    with connection:
        with connection.makefile("rb") as stream:
            request = json.loads(stream.readline(1024))
        assert request["op"] == "auth" and request["user"] == "alice"
        assert 0 < request["timeout_ms"] <= 3000
        mode = Path("/run/face-test/mode").read_text()
        with (base / "requests").open("a") as log:
            print(mode, file=log)
        if mode == "timeout":
            time.sleep(1.3)
        elif mode == "malformed":
            connection.sendall(b"invalid\n")
        elif mode in ("accept", "reject"):
            connection.sendall(b'{"ev":"camera"}\n{"ev":"face"}\n')
            time.sleep(0.55)
            result = {"ev": "result", "ok": mode == "accept", "ms": 10}
            connection.sendall(json.dumps(result).encode() + b"\n")
