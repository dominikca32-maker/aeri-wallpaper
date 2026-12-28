"""Plays Aeri with made-up songs and covers and draws the background for each into a picture,
without Aeri, without sound and without touching the desktop. Then runs the program on a hidden
desktop of its own with a stand-in for Explorer's window and checks it starts, switches and ends.
Usage: python covers.py <aeri-wallpaper.exe> <empty working folder>"""
import ctypes, json, math, os, shutil, socket, struct, subprocess, sys, threading, time
from ctypes import wintypes as wt
from PIL import Image, ImageDraw, ImageFilter
work = os.path.abspath(sys.argv[2]); os.makedirs(work, exist_ok=True)
assert not os.listdir(work), "the working folder has to be empty"
exe = shutil.copy(sys.argv[1], work)
N = 544
def mix(a, b, k): return tuple(round(x + (y - x) * k) for x, y in zip(a, b))
def dusk():
    im = Image.new("RGB", (N, N)); d = ImageDraw.Draw(im)
    for y in range(N): d.line((0, y, N, y), mix((38, 20, 92), (255, 128, 74), (y / N) ** 1.3))
    d.ellipse((190, 210, 354, 374), fill=(255, 214, 140))
    for i, c in enumerate(((96, 34, 96), (58, 22, 74), (26, 12, 44))):
        d.polygon([(0, N)] + [(x, 380 + i * 48 + 26 * math.sin(x / (60 + 25 * i) + i * 2)) for x in range(0, N + 8, 8)] + [(N, N)], fill=c)
    return im
def reef():
    im = Image.new("RGB", (N, N), (6, 40, 66)); d = ImageDraw.Draw(im)
    for i in range(11): d.ellipse((272 - 30 * (11 - i), 300 - 30 * (11 - i), 272 + 30 * (11 - i), 300 + 30 * (11 - i)), fill=mix((8, 58, 92), (70, 235, 190), i / 10))
    return im.filter(ImageFilter.GaussianBlur(3))
def paper():
    im = Image.new("RGB", (N, N), (246, 244, 240)); d = ImageDraw.Draw(im)
    d.ellipse((150, 150, 394, 394), outline=(40, 40, 40), width=10); d.line((272, 90, 272, 454), fill=(40, 40, 40), width=10)
    return im
SONGS = [("dusk", "Paper Lanterns", "The Example Band", dusk), ("reef", "Slow Current", "Sample Artist", reef), ("paper", "Blank Page", "Nobody", paper)]
for name, *_, make in SONGS: make().save(os.path.join(work, name + ".png"))
srv = socket.create_server(("127.0.0.1", 26597)); srv.settimeout(15)
env = dict(os.environ, AERI_PORT="26597"); os.environ["AERI_PORT"] = "26597"
def accept():
    con, _ = srv.accept(); con.recv(4096); con.sendall(b"HTTP/1.1 101 X\r\n\r\n"); return con
def say(con, name, title, artist, playing=True):
    m = json.dumps(dict(id=name, title=title, artist=artist, playing=playing, cover_url="file:///" + os.path.join(work, name + ".png").replace("\\", "/"))).encode()
    con.sendall(b"\x81" + (bytes([len(m)]) if len(m) < 126 else b"\x7e" + struct.pack(">H", len(m))) + m)
bad = 0
def check(what, ok, seen=""):
    global bad
    bad += not ok; print("ok    " if ok else "WRONG ", what, seen, flush=True)
seen = {}
for name, title, artist, _ in SONGS:
    p = subprocess.Popen([exe, "--picture", os.path.join(work, name + ".bmp"), "--bars"], env=env)
    con = accept(); say(con, name, title, artist); p.wait(20); con.close()
    im = Image.open(os.path.join(work, name + ".bmp")).convert("RGB"); im.resize((1280, 1280 * im.height // im.width), Image.LANCZOS).save(os.path.join(work, name + "-shown.png"))
    seen[name] = im.resize((1, 1), box=(0, 0, im.width // 4, im.height // 2)).getpixel((0, 0))
check("reef is blue-green", seen["reef"][2] > 1.5 * seen["reef"][0], seen["reef"])
check("a white cover is dark and warm", max(seen["paper"]) < 140 and seen["paper"][0] > 1.5 * seen["paper"][2], seen["paper"])

u, k = ctypes.WinDLL("user32", use_last_error=True), ctypes.WinDLL("kernel32", use_last_error=True)
for f in (u.CreateDesktopW, u.FindWindowW, u.FindWindowExW, u.CreateWindowExW): f.restype = wt.HANDLE
u.CreateDesktopW.argtypes = [wt.LPCWSTR, wt.LPCWSTR, ctypes.c_void_p, wt.DWORD, wt.DWORD, ctypes.c_void_p]; u.SetThreadDesktop.argtypes = [wt.HANDLE]
u.FindWindowW.argtypes = [wt.LPCWSTR] * 2; u.FindWindowExW.argtypes = [wt.HWND, wt.HWND, wt.LPCWSTR, wt.LPCWSTR]
u.CreateWindowExW.argtypes = [wt.DWORD, wt.LPCWSTR, wt.LPCWSTR, wt.DWORD] + [ctypes.c_int] * 4 + [wt.HWND, wt.HMENU, wt.HINSTANCE, ctypes.c_void_p]
Proc = ctypes.WINFUNCTYPE(ctypes.c_ssize_t, wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM); u.DefWindowProcW.restype = ctypes.c_ssize_t; u.DefWindowProcW.argtypes = [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM]
class Class(ctypes.Structure): _fields_ = [("style", wt.UINT), ("proc", Proc), ("a", ctypes.c_int), ("b", ctypes.c_int), ("inst", wt.HINSTANCE), ("icon", wt.HANDLE), ("cursor", wt.HANDLE), ("brush", wt.HANDLE), ("menu", wt.LPCWSTR), ("name", wt.LPCWSTR)]
class Startup(ctypes.Structure): _fields_ = [("cb", wt.DWORD), ("r", wt.LPWSTR), ("desktop", wt.LPWSTR), ("rest", ctypes.c_byte * 88)]
class Process(ctypes.Structure): _fields_ = [("process", wt.HANDLE), ("thread", wt.HANDLE), ("pid", wt.DWORD), ("tid", wt.DWORD)]
desk = u.CreateDesktopW("WallpaperTest", None, None, 0, 0x10000000, None); ready = threading.Event()
proc = Proc(lambda *a: u.DefWindowProcW(*a))
def explorer():
    u.SetThreadDesktop(desk)
    for n in ("Progman", "SHELLDLL_DefView"): u.RegisterClassW(ctypes.byref(Class(proc=proc, name=n)))
    top = u.CreateWindowExW(0, "Progman", None, 0x90000000, 0, 0, u.GetSystemMetrics(78), u.GetSystemMetrics(79), None, None, None, None)
    u.CreateWindowExW(0, "SHELLDLL_DefView", None, 0x50000000, 0, 0, 500, 500, top, None, None, None); ready.set()
    m = wt.MSG()
    while u.GetMessageW(ctypes.byref(m), None, 0, 0) > 0: u.DispatchMessageW(ctypes.byref(m))
threading.Thread(target=explorer, daemon=True).start(); ready.wait(); u.SetThreadDesktop(desk)
def start(*args):
    s, p = Startup(cb=ctypes.sizeof(Startup), desktop="WallpaperTest"), Process()
    assert k.CreateProcessW(None, ctypes.create_unicode_buffer(" ".join([f'"{exe}"', *args])), None, None, False, 0, None, None, ctypes.byref(s), ctypes.byref(p)); return p.process
def ended(p, ms=6000):
    c = wt.DWORD(); k.WaitForSingleObject(wt.HANDLE(p), ms); k.GetExitCodeProcess(wt.HANDLE(p), ctypes.byref(c)); return c.value
def screens():
    n, w = 0, None; top = u.FindWindowW("Progman", None)
    while w := u.FindWindowExW(top, w, "AeriWallpaperScreen", None): n += bool(u.IsWindowVisible(wt.HWND(w)))
    return n
def cpu(p):
    t = [ctypes.c_ulonglong() for _ in range(4)]; k.GetProcessTimes(wt.HANDLE(p), *map(ctypes.byref, t)); return (t[2].value + t[3].value) / 1e7
ini = lambda: open(os.path.join(work, "aeri-wallpaper.ini")).read().split()
p = start("--always")
try:
    con = accept(); say(con, *SONGS[0][:3]); time.sleep(3); check("a window for each screen, behind the icons", screens() == u.GetSystemMetrics(80), screens())
    a = cpu(p); time.sleep(4); check("load while playing", cpu(p) - a < 1, f"{(cpu(p) - a) / 4 * 100:.1f} % of one core")
    say(con, *SONGS[0][:3], False); time.sleep(2); a = cpu(p); time.sleep(3); check("paused: no load", cpu(p) - a < 0.05, f"{cpu(p) - a:.3f} s")
    codes = [ended(start("--switch", w)) for w in ("bars", "cover", "pulse", "nonsense")]; time.sleep(0.5)
    check("--switch", codes == [0, 0, 0, 2] and {"bars=0", "cover=0", "pulse=0"} <= set(ini()), (codes, ini()))
    ended(start("--switch", "background")); say(con, *SONGS[1][:3]); time.sleep(2.5); check("switched off: gone", screens() == 0, screens())
    ended(start("--switch", "background")); time.sleep(2); check("and back", screens() > 0, screens())
    con.close(); time.sleep(2.5); check("Aeri closed: the ordinary wallpaper", screens() == 0, screens())
    ended(start("--exit")); check("ends", ended(p) == 0)
    print(open(os.path.join(work, "aeri-wallpaper.log")).read())
finally:
    if ended(p, 0) == 259: k.TerminateProcess(wt.HANDLE(p), 9)
print("all well" if not bad else f"{bad} wrong"); sys.exit(bad)
