"""Run on an isolated desktop with a temporary Slip library."""
import ctypes
import sqlite3
import sys
import tempfile
import time
from contextlib import closing
from pathlib import Path

from check_ui import gui, launch, seed, user


def check(exe, inline, count):
    body = "\n".join(f"模拟训练记录 {i:02}" for i in range(count))
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        seed(root, [body] if inline else [])
        with launch(exe, root) as ui:
            e = ui.editor
            gui.MoveWindow(ui.w, 0, 0, ui.px(1180), ui.px(780), True)
            time.sleep(.2)
            if inline:
                ui.click(ui.left + 50, 239, True)
            else:
                # Insert a single block without changing the system clipboard.
                gui.SendMessage(e, 0xC2, 1, body.replace("\n", "\r\n"))
            time.sleep(.35)

            def first():
                return gui.SendMessage(e, 0xCE, 0, 0)

            def wheel(delta):
                x, y = gui.ClientToScreen(e, (26, 26))
                gui.PostMessage(e, 0x20A, (delta & 0xffff) << 16, (y << 16) | x)
                time.sleep(.2)
                return first()

            text = ctypes.create_unicode_buffer(4096)
            user.SendMessageW(e, 13, len(text), text)
            assert text.value.splitlines() == body.splitlines()
            start = first()
            down = wheel(-120)
            up = wheel(120)
            print(f"inline={inline} lines={count} first={start} down={down} up={up}", flush=True)
            if inline or count <= 4:
                assert start == 0
            else:
                assert count - 9 <= start <= count - 5
            if count > 4:
                assert up < down
                if inline:
                    assert down > start
                bottom = wheel(-120 * count)
                assert count - 9 <= bottom <= count - 5
                assert wheel(-120) == bottom
                assert wheel(120 * count) == 0
                if not inline:
                    gui.PostMessage(e, 258, ord("!"), 1)
                    time.sleep(.3)
                    body += "!"
                    assert first() >= count - 9
            else:
                assert down == up == 0
            x, y = gui.ScreenToClient(ui.w, gui.ClientToScreen(e, gui.GetClientRect(e)[2:]))
            ui.click(round(x / ui.d) - 15, round(y / ui.d) + 17)
            with closing(sqlite3.connect(root / "slip.sqlite3")) as db:
                assert db.execute("SELECT body FROM notes").fetchall() == [(body,)]
                assert gui.SendMessage(e, 14, 0, 0) == 0


if __name__ == "__main__":
    for size in (10, 40, 4):
        for editing in (True, False):
            check(Path(sys.argv[1]), editing, size)
