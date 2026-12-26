"""YouTube Music plays one song on one <video> and the next on another, and may go back to the first. Whatever it does, lamp
has to hear the one that's playing, and only that one. `switch.py [sound.js]`: made-up tones on three elements."""
import sys, os, wave, struct, math, tempfile, pathlib, http.server, threading, functools
from playwright.sync_api import sync_playwright
here = pathlib.Path(__file__).resolve().parents[2]
js = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else here / "crates/lamp-webplay/src/sound.js").read_text()
d = tempfile.mkdtemp()
for n, hz in (("a", 90), ("b", 440), ("c", 1500)):
    with wave.open(f"{d}/{n}.wav", "wb") as w:
        w.setparams((1, 2, 24000, 0, "NONE", ""))
        w.writeframes(b"".join(struct.pack("<h", int(14000 * math.sin(2 * math.pi * hz * i / 24000))) for i in range(24000 * 30)))
open(f"{d}/index.html", "w").write("<body>" + "".join(f'<video id={n} src="{n}.wav" preload=auto></video>' for n in "abc") + "<script>window.got=[];window.deaf=0;" + js + "\nwindow.S=lampSound((o)=>{if(o.ev==='levels')got.push(o)},()=>deaf++,1500);S.look(true);</script>")
class Q(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Q, directory=d)); threading.Thread(target=srv.serve_forever, daemon=True).start()
bad = 0
with sync_playwright() as p:
    b = p.chromium.launch(executable_path=os.environ.get("CHROME"), args=["--autoplay-policy=no-user-gesture-required"])
    g = b.new_page(); g.goto(f"http://127.0.0.1:{srv.server_port}/")
    g.evaluate("""()=>{window.play=(n,at)=>{for(const v of document.querySelectorAll('video'))if(!v.paused){v.pause();v.currentTime=0}
        window.now=document.getElementById(n);now.currentTime=at;now.play();}
        setInterval(()=>{if(window.now&&!now.paused)S.tap(now);S.watch(window.now)},100)}""")
    for n, at, hz in (("a", 5, 90), ("b", 12, 440), ("a", 3, 90), ("c", 8, 1500), ("b", 2, 440)):
        g.evaluate("([n,at])=>play(n,at)", [n, at]); g.wait_for_timeout(900); g.evaluate("()=>{got.length=0;deaf=0}"); g.wait_for_timeout(1800)
        r = g.evaluate("""(hz)=>{const t=now.currentTime,k=Math.floor(Math.log(hz/34)/Math.log(15000/34)*32);
            return {n:got.length,far:got.filter(o=>o.p<t-2.3||o.p>t+.1).length,back:got.filter((o,i)=>i&&o.p<got[i-1].p-.05).length,
            heard:got.filter(o=>o.s[k]>120).length,deaf}}""", hz)
        ok = r["n"] > 40 and r["far"] == 0 and r["back"] == 0 and r["heard"] == r["n"] and r["deaf"] == 0; bad += not ok
        print(n, "fine" if ok else "WRONG", r)
    # quieter in the page, the same for lamp
    v = g.evaluate("""async()=>{const m=()=>{const k=got.slice(-10);return k.reduce((a,o)=>a+Math.max(...o.s),0)/k.length};const a=m();now.volume=.2;await new Promise(r=>setTimeout(r,900));return [a,m()]}""")
    ok = abs(v[0] - v[1]) < 8; bad += not ok; print("volume", "fine" if ok else "WRONG", [round(x) for x in v])
    b.close()
sys.exit(bool(bad))
