"""With real WireGuard up: reach this Mac at 10.7.0.1, as PhoneDive reaches the iPhone."""
import hashlib, os, socket, subprocess, sys, threading, time
server = sys.argv[1]

def start():
    return subprocess.Popen([server])

def trip(data, timeout):
    listener = socket.socket(); listener.bind(("0.0.0.0", 0)); listener.listen(1); listener.settimeout(timeout)
    got = {}
    def serve():
        try:
            c, got["peer"] = listener.accept(); c.settimeout(timeout); h = hashlib.sha256(); n = 0
            while n < len(data):
                part = c.recv(1 << 16)
                if not part: break
                h.update(part); n += len(part)
            c.sendall(h.digest()); c.close()
        except OSError as e: got["error"] = repr(e)
    t = threading.Thread(target=serve); t.start(); began = time.time()
    try:
        s = socket.create_connection(("10.7.0.1", listener.getsockname()[1]), timeout); s.sendall(data)
        ok = s.recv(32) == hashlib.sha256(data).digest(); s.close()
    except OSError as e: ok = False; got["error"] = repr(e)
    took = time.time() - began; t.join(); listener.close()
    return ok, took, got

def until(limit):
    began = time.time()
    while time.time() - began < limit:
        if trip(b"hi", 0.7)[0]: return time.time() - began
    raise SystemExit("never came back")

p = start(); print("first connection after %.2f s" % until(8))
ok, took, got = trip(os.urandom(25_000_000), 60)
print("25 MB:", ok, "%.0f MB/s" % (25 / took), got); assert ok and got["peer"][0] == "10.7.0.1"
trips = sorted(trip(b"x", 3)[1] for _ in range(50)); print("median connect and reply: %.1f ms" % (trips[25] * 1000))
p.kill(); p.wait(); time.sleep(1); p = start()
back = until(12); print("takes over after another app in %.2f s" % back); assert back < 5
time.sleep(130); print("after 130 s, past WireGuard's rekey: %.2f s" % until(5))
p.kill()
