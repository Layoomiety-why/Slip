"""Windows UI regression check using only a temporary Slip database.
Run python tests/check_ui.py path/to/slip-win32.exe [--screenshots DIR]
Requires Pillow, pywin32 and an interactive desktop.
"""
import argparse
import ctypes
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
import time
from contextlib import contextmanager

import win32gui as gui
import win32process
import win32ui
from PIL import Image, ImageChops

user = ctypes.windll.user32
user.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))


def capture(hwnd):
    """Capture this process's client DC only, never the desktop."""
    size = gui.GetClientRect(hwnd)[2:]
    dc = gui.GetDC(hwnd)
    src = win32ui.CreateDCFromHandle(dc)
    dst = src.CreateCompatibleDC()
    bitmap = win32ui.CreateBitmap()
    bitmap.CreateCompatibleBitmap(src, *size)
    old = dst.SelectObject(bitmap)
    try:
        dst.BitBlt((0, 0), size, src, (0, 0), 0xCC0020)
        return Image.frombytes("RGB", size, bitmap.GetBitmapBits(True), "raw", "BGRX")
    finally:
        dst.SelectObject(old)
        dst.DeleteDC()
        gui.ReleaseDC(hwnd, dc)
        gui.DeleteObject(bitmap.GetHandle())


@contextmanager
def launch(exe, root, *args, startupinfo=None):
    proc = subprocess.Popen([exe, *args], startupinfo=startupinfo, env=dict(os.environ, SLIP_DATA_DIR=str(root)))
    wins = []
    try:
        def collect(w, _):
            if (win32process.GetWindowThreadProcessId(w)[1] == proc.pid
                    and gui.GetClassName(w) == "SlipDesktopUI" and gui.IsWindowVisible(w)):
                wins.append(w)
        for _ in range(100):
            gui.EnumWindows(collect, None)
            if wins:
                break
            time.sleep(.1)
        assert wins, "No visible Slip window"
        time.sleep(.45)
        yield Window(wins[0])
    finally:
        if wins:
            gui.PostMessage(wins[0], 16, 0, 0)
        if not wins:
            proc.terminate()
        assert proc.wait(timeout=6) == 0


class Window:
    def __init__(self, hwnd):
        self.w = hwnd
        self.editor = gui.FindWindowEx(hwnd, 0, "RICHEDIT50W", None)
        self.search = gui.FindWindowEx(hwnd, 0, "EDIT", None)
        self.d = user.GetDpiForWindow(hwnd) / 96
        self.width, self.height = (round(x/self.d) for x in gui.GetClientRect(hwnd)[2:])
        self.left = min(380, max(234, self.width*24//100))

    def px(self, v):
        return round(self.d*v)

    def click(self, x, y, double=False):
        point = (self.px(y) << 16) | self.px(x)
        for msg in ((515, 514) if double else (513, 514)):
            gui.PostMessage(self.w, msg, 0, point)
        time.sleep(.2)

    def image(self):
        result = capture(self.w)
        for child in self.editor, self.search:
            if gui.IsWindowVisible(child):
                origin = gui.ScreenToClient(self.w, gui.ClientToScreen(child, (0, 0)))
                result.paste(capture(child), origin)
        return result

    def area(self, image, x, y, w, h):
        return image.crop(tuple(map(self.px, (x, y, x+w, y+h))))

    def editor_box(self):
        # Hide the caret by moving focus before measuring glyphs.
        for msg in (513,514):
            gui.PostMessage(self.search,msg,0,5 | (5<<16))
        time.sleep(.1)
        return ink(self.area(capture(self.editor), 0, 0, 240, 35))

    def body_box(self):
        return ink(self.area(capture(self.w), self.left+14, 225, 240, 30))


def ink(img):
    bg = Image.new("RGB", img.size, img.getpixel((img.width-1, 0)))
    mask = ImageChops.difference(img, bg).convert("L").point(lambda x: 255 if x > 80 else 0)
    box = mask.getbbox()
    assert box, "Blank text region"
    return box[2]-box[0], box[3]-box[1]


def seed(root, bodies):
    sql = (Path(__file__).resolve().parents[1]/"src/storage/mod.rs").read_text("utf8")
    schema = sql.split('SCHEMA:&str="')[1].split('";')[0]
    db = sqlite3.connect(root/"slip.sqlite3")
    db.executescript(schema)
    for i, body in enumerate(bodies):
        stamp = int(time.time()*1000) - (i*86400 + 3600)*1000
        db.execute("INSERT INTO notes VALUES(?,?,?,0,0)", (i+1, body, stamp))
        for word in body.split():
            if word.startswith("#"):
                parts = word[1:].split("/")
                for end in range(1, len(parts)+1):
                    db.execute("INSERT OR IGNORE INTO tags VALUES(?,?)", ("/".join(parts[:end]), i+1))
    db.commit()
    db.close()


def compare(exe, sample):
    with tempfile.TemporaryDirectory(prefix="slip-font-") as tmp:
        root = Path(tmp)
        seed(root, [sample])
        with launch(exe, root) as ui:
            body = ui.body_box()
            for ch in sample:
                gui.PostMessage(ui.editor, 258, ord(ch), 1)
                time.sleep(.045)
            time.sleep(.15)
            check_caret(ui)
            new = ui.editor_box()
            top = gui.GetWindowRect(ui.editor)[1]
            ui.click(ui.left+50, 239, True)
            assert gui.GetWindowRect(ui.editor)[1] > top, "Card editing did not open"
            check_caret(ui)
            editing = ui.editor_box()
            print(f"{ui.d*100:g}% {sample!r} body={body}, new={new}, editing={editing}", flush=True)
            return all(abs(a-b) <= 1 for pair in (new, editing) for a,b in zip(body, pair))


DEMO = [
    "#灵感/设计\n\n把常用的东西放在伸手就能碰到的地方。界面也是一样。",
    "#生活/散步\n\n傍晚沿着河堤走了四公里，发现桥下新开了一家旧书店。",
    "#阅读/摘记\n\n今天试着只留一个问题：**这段话改变了我的哪个想法？**",
    "#计划/周末\n\n1. 去花市挑一盆薄荷\n2. 整理上个月的照片\n3. 给老朋友寄明信片",
    "#灵感/写作\n\n用一个具体的动作开头，比如推开窗、打开信封。",
    "#阅读/摘记\n\n重读时，把上次没留意的地方记下来。",
    "#生活/散步\n\n雨停以后，石板路上的灯光像一条小河。",
    "#灵感/设计\n\n试试把两处留白调成一样宽。",
    "#计划/周末\n\n骑车去看日落。",
]


def library_menu(ui, out, name):
    ui.click(ui.left-65, 30)
    owned = []
    def collect(w, _):
        if gui.GetWindow(w, 4) == ui.w and gui.GetClassName(w) == "SlipCardActions":
            owned.append(w)
    gui.EnumWindows(collect, None)
    assert owned, "Library menu missing"
    popup = owned[0]
    assert popup != ui.w and gui.GetClassName(popup) == "SlipCardActions"
    assert gui.GetClientRect(popup)[2:] == (ui.px(212), ui.px(164))
    gui.SendMessage(popup, 256, 40, 0)  # Down
    time.sleep(.1)
    first = capture(popup)
    assert first.getpixel((ui.px(10), ui.px(23))) != first.getpixel((ui.px(10), ui.px(59)))
    if out:
        first.save(out / f"menu-{name}.png")
    gui.SendMessage(popup, 256, 38, 0)  # Up wraps to last row
    time.sleep(.1)
    assert capture(popup).getpixel((ui.px(10), ui.px(139))) == first.getpixel((ui.px(10), ui.px(23)))
    gui.SendMessage(popup, 256, 27, 0)
    time.sleep(.15)
    assert not gui.IsWindow(popup)


def check_caret(ui, first=True):
    class Info(ctypes.Structure):
        _fields_ = [("size", ctypes.c_uint), ("flags", ctypes.c_uint),
                    ("handles", ctypes.c_void_p * 6), ("rect", ctypes.c_long * 4)]
    info = Info()
    info.size = ctypes.sizeof(info)
    thread = win32process.GetWindowThreadProcessId(ui.w)[0]
    for _ in range(20):
        time.sleep(.03)
        assert user.GetGUIThreadInfo(thread, ctypes.byref(info))
        if info.handles[5] == ui.editor and info.flags & 1:
            break
    assert info.handles[5] == ui.editor
    _, top, _, bottom = info.rect
    assert bottom-top == int(ui.d*19+.5) and info.rect[2]-info.rect[0] == int(ui.d*2+.5), list(info.rect)
    if first:
        assert abs(top+bottom-2*ui.px(13)) <= 2, list(info.rect)
    else:
        assert top > ui.px(26), list(info.rect)


def check_settings(ui):
    ui.click(32, ui.height-36)
    assert not gui.IsWindowVisible(ui.editor) and not gui.IsWindowVisible(ui.search)
    gui.PostMessage(ui.w, 256, 27, 1)
    time.sleep(.25)
    assert gui.IsWindowVisible(ui.editor)
    check_caret(ui)


def check_hint(ui):
    # Ignore the blinking caret and the first typed glyph.
    def hint_visible():
        time.sleep(.15)
        area = ui.area(capture(ui.editor), 22, 0, 88, 26).convert("L")
        low, high = area.getextrema()
        return high - low > 65

    check_settings(ui)
    assert gui.SendMessage(ui.editor, 14, 0, 0) == 0 and hint_visible()
    for _ in range(25):
        if (0, 201, 119) in capture(ui.editor).crop((0, 0, ui.px(2), ui.px(26))).getdata():
            break
        time.sleep(.05)
    else:
        raise AssertionError("No green caret")
    gui.PostMessage(ui.editor, 258, ord("测"), 1)
    assert not hint_visible()
    check_caret(ui)
    gui.PostMessage(ui.editor, 256, 8, 1)
    gui.PostMessage(ui.editor, 257, 8, 1)
    assert hint_visible() and gui.SendMessage(ui.editor, 14, 0, 0) == 0


def check_card_selection(exe):
    blue = (51, 103, 209)
    with tempfile.TemporaryDirectory(prefix="slip-read-") as tmp:
        root = Path(tmp)
        seed(root, ["朋友要是没来派对，你会很失望\nhttps://example.org/api/mail"])
        with launch(exe, root) as ui:
            top = gui.GetWindowRect(ui.editor)[1]
            def drag(x, y, end_x, end_y):
                for msg, a, b in [(513, x, y), (512, end_x, end_y), (514, end_x, end_y)]:
                    gui.PostMessage(ui.w, msg, int(msg != 514), ui.px(ui.left+a) | (ui.px(b) << 16))
                    time.sleep(.08)
                assert gui.GetWindowRect(ui.editor)[1] == top
                return ui.area(capture(ui.w), ui.left+10, 220, 300, 80)

            def height(im):
                return sum(blue in im.crop((0, y, im.width, y+1)).getdata() for y in range(im.height))

            assert abs(height(drag(72, 239, 212, 239))-ui.px(25)) <= 1
            assert abs(height(drag(185, 272, 72, 239))-2*ui.px(25)) <= 2
            ui.click(ui.left+70, 239, True)
            assert gui.GetWindowRect(ui.editor)[1] > top
            gui.SendMessage(ui.editor, 177, 4, 14)
            time.sleep(.2)
            if user.GetSysColor(13) == 0xD77800 and user.GetSysColor(14) == 0xFFFFFF:
                assert abs(height(capture(ui.editor))-ui.px(25)) <= 1
    print("Card drag, reverse selection and inline editing OK")


def check_selection(exe):
    from itertools import groupby
    if user.GetSysColor(13) != 0xD77800 or user.GetSysColor(14) != 0xFFFFFF:
        return  # Custom Windows selection palette
    blue = (51, 103, 209)
    with tempfile.TemporaryDirectory(prefix="slip-selection-") as tmp, launch(exe, tmp) as ui:
        for night in (False, True):
            if night:
                ui.click(ui.left-66, ui.height-36)
                time.sleep(.2)
            e = ui.editor
            for text in ("中文测试 #标签\r\nhttps://example.org", "换行" * (gui.GetClientRect(e)[2] // ui.px(20))):
                gui.SendMessage(e, 12, 0, text)
                time.sleep(.2)
                gui.SendMessage(e, 177, 0, -1)
                time.sleep(.15)
                im = capture(e)
                rows = [blue in im.crop((0, y, im.width, y+1)).getdata() for y in range(im.height)]
                bands = [len(list(group)) for active, group in groupby(rows) if active]
                assert len(bands) >= 2 and all(abs(n-ui.px(25)) <= 1 for n in bands), bands
                assert (255, 255, 255) in im.crop((0, 0, ui.px(40), ui.px(23))).getdata()
                gui.SendMessage(e, 177, 0, 0)
                time.sleep(.15)
                assert blue not in capture(e).getdata()
    print("Selection, paragraphs, wrapping and deselection OK")


def themes(exe, out):
    with tempfile.TemporaryDirectory(prefix="slip-theme-") as tmp:
        root = Path(tmp)
        seed(root, DEMO)
        if out:
            out.mkdir(parents=True, exist_ok=True)
        with launch(exe, root) as ui:
            light = ui.image()
            assert light.getpixel((1, 1))[0] > 220
            check_hint(ui)
            library_menu(ui, out, "light")
            assert light.getpixel((ui.px(ui.left-66), ui.px(ui.height-36))) == (255,)*3
            ui.click(ui.left-66, ui.height-36)
            time.sleep(.15)
            night = ui.image()
            assert night.getpixel((1, 1))[0] < 65
            check_hint(ui)
            assert night.getpixel((ui.px(ui.left-34), ui.px(ui.height-36))) == (255,)*3
            library_menu(ui, out, "dark")
            assert capture(ui.editor).getpixel((10, 10))[0] < 65
            assert capture(ui.search).getpixel((10, 10))[0] < 80
            assert ui.area(night, ui.left+10, 222, 160, 95).convert("L").getextrema()[1] > 180
            ui.click(ui.width-max(15,ui.width*105//10000)-24, 207)
            popups = []
            def owned_menu(w, _):
                if gui.GetWindow(w, 4) == ui.w and gui.GetClassName(w) == "SlipCardActions":
                    popups.append(w)
            gui.EnumWindows(owned_menu, None)
            assert popups, "Card menu missing"
            assert capture(popups[0]).getpixel((15, 15))[0] < 75
            gui.PostMessage(popups[0], 256, 27, 0)
            time.sleep(.15)
            for ch in 'dfd中文':
                gui.PostMessage(ui.editor, 258, ord(ch), 1)
                time.sleep(.05)
            time.sleep(.15)
            assert ui.editor_box()[0] >= ui.px(45), "Night editor has invisible text"
            if out:
                for name, image in (("light", light), ("dark", night)):
                    image.save(out / f"{name}.png")
        with launch(exe, root) as ui:
            assert ui.image().getpixel((1, 1))[0] < 65
            check_settings(ui)
            night_box = ui.editor_box()
            ui.click(ui.left-34, ui.height-36)
            assert ui.editor_box() == night_box, "Draft text changed after switching"
            assert ui.image().getpixel((1, 1))[0] > 220
        print("Theme switch and restart OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("exe", type=Path)
    parser.add_argument("--screenshots", type=Path)
    args = parser.parse_args()
    exe = args.exe.resolve(strict=True)
    check_card_selection(exe)
    check_selection(exe)
    themes(exe, args.screenshots)
    assert all([compare(exe, text) for text in ("dj", "dfd", "轻笺中文", "Ab9中文42")]), "Font mismatch"
