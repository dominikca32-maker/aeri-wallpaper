"""Films a mix between made-up songs for the README, without Aeri and without touching the desktop.
Usage: python film.py <aeri-wallpaper.exe> <folder> <look: stack, grow or line> <width> <height> <rate>
Needs Pillow and ffmpeg. Makes <look>.mkv (lossless) and <look>.gif."""
import json, math, os, random, socket, struct, subprocess, sys, threading, time
from PIL import Image, ImageDraw, ImageFilter
exe, work, look, w, h, rate = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2]), sys.argv[3], *sys.argv[4:7]
os.makedirs(work, exist_ok=True); N = 544
mixed = lambda a, b, k: tuple(round(x + (y - x) * k) for x, y in zip(a, b))
def sky(top, low, sun, hills):
    im = Image.new("RGB", (N, N)); d = ImageDraw.Draw(im)
    for y in range(N): d.line((0, y, N, y), mixed(top, low, (y / N) ** 1.3))
    d.ellipse((190, 190, 354, 354), fill=sun)
    for i, c in enumerate(hills): d.polygon([(0, N)] + [(x, 370 + i * 50 + 26 * math.sin(x / (60 + 25 * i) + i * 2)) for x in range(0, N + 8, 8)] + [(N, N)], fill=c)
    return im
def rings(back, a, b, y=300):
    im = Image.new("RGB", (N, N), back); d = ImageDraw.Draw(im)
    for i in range(11): r = 30 * (11 - i); d.ellipse((272 - r, y - r, 272 + r, y + r), fill=mixed(a, b, i / 10))
    return im.filter(ImageFilter.GaussianBlur(2))
def petals(back, a, b):
    im = Image.new("RGB", (N, N), back)
    for i in range(12):
        leaf = Image.new("RGBA", (N, N)); ImageDraw.Draw(leaf).ellipse((232, 60, 312, 272), fill=mixed(a, b, i % 3 / 2) + (190,)); leaf = leaf.rotate(i * 30, Image.BICUBIC); im.paste(leaf, (0, 0), leaf)
    ImageDraw.Draw(im).ellipse((232, 232, 312, 312), fill=(255, 224, 150)); return im
SONGS = {"stack": [("Paper Lanterns", "The Example Band", sky((38, 20, 92), (255, 128, 74), (255, 214, 140), ((96, 34, 96), (58, 22, 74), (26, 12, 44)))), ("Slow Current", "Sample Artist", rings((6, 40, 66), (8, 58, 92), (70, 235, 190)))],
         "grow": [("Slow Current", "Sample Artist", rings((6, 40, 66), (8, 58, 92), (70, 235, 190))), ("Night Bloom", "Placeholder", petals((44, 10, 46), (236, 60, 130), (150, 60, 220)))],
         "line": [("Night Bloom", "Placeholder", petals((44, 10, 46), (236, 60, 130), (150, 60, 220))), ("Paper Lanterns", "The Example Band", sky((38, 20, 92), (255, 128, 74), (255, 214, 140), ((96, 34, 96), (58, 22, 74), (26, 12, 44))))]}[look]
port = 26590 + ["stack", "grow", "line"].index(look) + (3 if float(w) > 1000 else 0)
url = []
for i, (*_, im) in enumerate(SONGS): f = os.path.join(work, f"{look}{port}-{i}.png"); im.save(f); url.append("file:///" + f.replace("\\", "/"))
frame = lambda b, kind=1: bytes([0x80 | kind]) + (bytes([len(b)]) if len(b) < 126 else b"\x7e" + struct.pack(">H", len(b))) + b
text = lambda m: frame(json.dumps(m, separators=(",", ":")).encode())
LEAD, AHEAD, LEN, TAIL = 1.0, 2.6, 5.0, 1.6
total = LEAD + AHEAD + LEN + TAIL
srv = socket.create_server(("127.0.0.1", port)); srv.settimeout(10); raw = os.path.join(work, f"{look}{port}.raw")
p = subprocess.Popen([exe, "--film", raw, w, h, str(total), rate], env=dict(os.environ, AERI_PORT=str(port), AERI_ENGLISH="1"))
con, _ = srv.accept(); con.recv(4096); con.sendall(b"HTTP/1.1 101 X\r\n\r\n"); lock = threading.Lock()
def send(b):
    with lock: con.sendall(b)
def bars():
    level, t0, rnd = [0.0] * 24, time.time(), random.Random(4)
    aim = [0.0] * 24
    try:
        while True:
            t = time.time() - t0; beat = math.exp(-(t % 0.5) * 7)
            if rnd.random() < .22: aim = [rnd.uniform(.25, 1) for _ in range(24)]
            for i in range(24):
                to = (.75 * beat + .2) * (1 - i / 9) if i < 7 else aim[i] * (.62 - .018 * i) * (.6 + .4 * beat); to = max(to, .06)
                level[i] = max(to, level[i] - .035) if to < level[i] else level[i] + (to - level[i]) * .5
            send(frame(bytes(int(min(v, 1) * 255) for v in level) + bytes([int(40 + 60 * beat)]), 2)); time.sleep(.025)
    except OSError: pass
threading.Thread(target=bars, daemon=True).start()
send(text(dict(id="a", title=SONGS[0][0], artist=SONGS[0][1], cover_url=url[0], playing=True)))
time.sleep(LEAD + .15)
send(text(dict(mix={"from": "a", "id": "b", "title": SONGS[1][0], "artist": SONGS[1][1], "cover_url": url[1], "look": look, "in": AHEAD, "len": LEN, "swap": LEN / 2})))
p.wait(60); con.close()
ff = ["ffmpeg", "-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "bgr0", "-s", f"{w}x{h}", "-r", rate, "-i", raw]
out = os.path.join(work, look)
subprocess.run(ff + ["-c:v", "libx264rgb", "-qp", "0", "-preset", "veryfast", out + ".mkv"], check=True)
subprocess.run(["ffmpeg", "-y", "-v", "error", "-i", out + ".mkv", "-filter_complex", "fps=12,hqdn3d=2:2:6:6,split[a][b];[a]palettegen=stats_mode=full[p];[b][p]paletteuse=dither=bayer:bayer_scale=5", out + ".gif"], check=True)
os.remove(raw); print(look, os.path.getsize(out + ".gif") / 1e6, "MB", flush=True)
