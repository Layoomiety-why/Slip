"""Repeat launches against two isolated libraries on an interactive desktop."""
import ctypes
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from check_ui import gui, launch, user


def hotkey():
    # Simulate a launcher receiving a hotkey before starting the app.
    assert user.RegisterHotKey(None, 10, 0, 0x87)  # F24
    try:
        user.keybd_event(0x87, 0, 0, 0)
        user.keybd_event(0x87, 0, 2, 0)
        from ctypes.wintypes import MSG
        msg = MSG()
        for _ in range(50):
            if user.PeekMessageW(ctypes.byref(msg), None, 0x312, 0x312, 1):
                break
            time.sleep(.01)
        else:
            raise AssertionError("Hotkey was not delivered")
    finally:
        user.UnregisterHotKey(None, 10)


def check_hidden(exe):
    info = subprocess.STARTUPINFO()
    info.dwFlags = subprocess.STARTF_USESHOWWINDOW
    info.wShowWindow = 0  # SW_HIDE
    with tempfile.TemporaryDirectory() as tmp:
        with launch(exe, Path(tmp), "--toggle", startupinfo=info) as ui:
            assert not gui.IsIconic(ui.w)
            for args in ([], ["--toggle"]):
                gui.ShowWindow(ui.w, 0)
                assert not gui.IsWindowVisible(ui.w)
                subprocess.run([exe, *args], startupinfo=info, check=True, timeout=5,
                               env=dict(os.environ, SLIP_DATA_DIR=tmp))
                time.sleep(.45)
                assert gui.IsWindowVisible(ui.w) and not gui.IsIconic(ui.w)
    print("Hidden startup and recovery with both launch modes passed")


def check(exe):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        hotkey()
        with launch(exe, root, "--toggle") as ui:
            def repeat(*args):
                hotkey()
                subprocess.run([exe, *args], env=dict(os.environ, SLIP_DATA_DIR=str(root)),
                               check=True, timeout=5)
                time.sleep(.45)

            def active():
                assert not gui.IsIconic(ui.w)
                for _ in range(20):
                    if gui.GetForegroundWindow() == ui.w:
                        return
                    time.sleep(.05)
                raise AssertionError(("Slip did not get foreground", gui.GetClassName(gui.GetForegroundWindow())))

            active()
            gui.SendMessage(ui.editor, 12, 0, "draft text")
            gui.SendMessage(ui.editor, 177, 2, 6)
            repeat()
            active()
            repeat("--toggle")
            assert gui.IsIconic(ui.w)
            repeat("--toggle")
            active()
            repeat("--toggle")
            assert gui.IsIconic(ui.w)
            repeat()
            active()
            hotkey()
            with launch(exe, root / "other") as other:
                user.SetForegroundWindow(other.w)
                time.sleep(.2)
                assert gui.GetForegroundWindow() == other.w
                repeat("--toggle")
                active()
                assert not gui.IsIconic(other.w)
            buf = ctypes.create_unicode_buffer(32)
            gui.SendMessage(ui.editor, 13, len(buf), ctypes.addressof(buf))
            assert buf.value == "draft text"
            assert gui.SendMessage(ui.editor, 176, 0, 0) == (6 << 16) + 2
            print("Activation, toggle, separate libraries and draft selection passed")


if __name__ == "__main__":
    exe = Path(sys.argv[1]).resolve(strict=True)
    check_hidden(exe)
    check(exe)
