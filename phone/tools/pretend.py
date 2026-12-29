"""Pretends to be a Hue bridge, for trying lamp without one: five bulbs like on a dice and a strip of seven pieces.
   pretend.py [web port] [stream port]     then in lamp: 127.0.0.1:8443:2100
The button counts as pressed at the third question. What's streamed to it is read by OpenSSL and counted."""
import http.server, json, os, ssl, struct, subprocess, sys, tempfile, threading
WEB, STREAM = int((sys.argv + [8443])[1]), int((sys.argv + [0, 2100])[2] if len(sys.argv) > 2 else 2100)
USER, KEY, APP = "pretend-user", "00112233445566778899AABBCCDDEEFF", "11111111-2222-3333-4444-555555555555"
AREA = "1a8d99cc-967b-44f2-9202-43f976c0fa6b"
OPENSSL = os.environ.get("OPENSSL", "openssl")
bulbs = [(-0.55, 0.5), (0.52, 0.55), (0.5, -0.5), (-0.5, -0.52), (0.02, 0.0)]
asked, server, frames, last = 0, None, 0, b""
def ref(i, t): return {"rid": i, "rtype": t}
def devices(): return [{"id": f"d{i}", "metadata": {"name": f"Hue spot {i + 1}", "archetype": "single_spot"}} for i in range(5)] + [{"id": "d5", "metadata": {"name": "Hue Flux", "archetype": "hue_lightstrip"}}]
def services(): return [{"id": f"e{i}", "owner": ref(f"d{i}", "device"), "renderer": True, "segments": {"segments": [{"start": 0, "length": 1}]}} for i in range(5)] + [{"id": "e5", "owner": ref("d5", "device"), "renderer": True, "segments": {"segments": [{"start": k, "length": 1} for k in range(7)]}}]
def area():
    c = [{"channel_id": i, "position": {"x": x, "y": y, "z": 1.0}, "members": [{"service": ref(f"e{i}", "entertainment"), "index": 0}]} for i, (x, y) in enumerate(bulbs)]
    c += [{"channel_id": 5 + k, "position": {"x": -1 + k / 3, "y": 1.0, "z": 1.0}, "members": [{"service": ref("e5", "entertainment"), "index": k}]} for k in range(7)]
    return [{"id": AREA, "metadata": {"name": "Bedroom"}, "configuration_type": "music", "status": "active" if server else "inactive", "channels": c}]
def listen():
    global server
    stop()
    server = subprocess.Popen([OPENSSL, "s_server", "-dtls1_2", "-accept", str(STREAM), "-nocert", "-psk_identity", APP, "-psk", KEY, "-cipher", "PSK-AES128-GCM-SHA256", "-listen", "-quiet"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    def read(p):
        global frames, last
        rest = b""
        while (b := os.read(p.stdout.fileno(), 65536)):
            parts = (rest + b).split(b"HueStream")
            rest = b"HueStream" + parts[-1]
            for f in parts[1:-1]:
                frames, last = frames + 1, f
                if frames % 50 == 0: show()
    threading.Thread(target=read, args=(server,), daemon=True).start()
def show():
    f = last[7:]
    ch = [struct.unpack(">BHHH", f[36 + i:43 + i]) for i in range(0, len(f) - 42, 7)]
    print(f"stream: {frames} pictures, area {f[:36].decode(errors='replace')}, how bright " + " ".join(f"{c[0]}:{c[3] * 100 // 65535}" for c in ch), flush=True)
def stop():
    global server
    if server: server.kill(); server.wait(); server = None
class H(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def say(self, v, code=200, more={}):
        b = json.dumps(v).encode()
        self.send_response(code)
        for k, x in {"Content-Type": "application/json", "Content-Length": len(b), **more}.items(): self.send_header(k, str(x))
        self.end_headers(); self.wfile.write(b)
    def body(self): return json.loads(self.rfile.read(int(self.headers.get("Content-Length") or 0)) or b"{}")
    def log_message(self, f, *a): print("web:", f % a, flush=True)
    def do_POST(self):
        global asked
        b = self.body()
        if self.path == "/api":
            asked += 1
            if asked < 3 or not b.get("generateclientkey"): return self.say([{"error": {"type": 101, "address": "", "description": "link button not pressed"}}])
            return self.say([{"success": {"username": USER, "clientkey": KEY}}])
        self.say({"errors": [{"description": "not here"}], "data": []}, 404)
    def do_GET(self):
        if self.headers.get("hue-application-key") != USER: return self.say({"errors": [{"description": "unauthorized"}]}, 403)
        if self.path == "/auth/v1": return self.say({}, more={"hue-application-id": APP})
        d = {"device": devices, "entertainment": services, "entertainment_configuration": area}.get(self.path.rsplit("/", 1)[-1])
        self.say({"errors": [], "data": d()} if d else {"errors": [{"description": "not here"}], "data": []}, 200 if d else 404)
    def do_PUT(self):
        b = self.body()
        if self.headers.get("hue-application-key") != USER or not self.path.endswith(AREA): return self.say({"errors": [{"description": "not here"}]}, 404)
        listen() if b.get("action") == "start" else stop()
        self.say({"errors": [], "data": [ref(AREA, "entertainment_configuration")]})
d = tempfile.mkdtemp()
subprocess.run([OPENSSL, "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes", "-days", "3", "-subj", "/CN=ecb5fafffe000000", "-keyout", d + "/k", "-out", d + "/c"], check=True, capture_output=True)
s = http.server.ThreadingHTTPServer(("127.0.0.1", WEB), H)
c = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); c.load_cert_chain(d + "/c", d + "/k"); s.socket = c.wrap_socket(s.socket, server_side=True)
print("bridge: ready", flush=True)
s.serve_forever()
