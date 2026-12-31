"""Run the actual .app executable with generated notes in a temporary data directory."""
import argparse
import ctypes
import datetime
import os
from pathlib import Path
import platform
import selectors
import sqlite3
import statistics
import struct
import subprocess
import tempfile
import time
import zlib

root = Path(__file__).resolve().parents[1]
binary = root / 'dist/轻笺.app/Contents/MacOS/Slip'


def landscape():
    def chunk(tag, data):
        return struct.pack('>I', len(data)) + tag + data + struct.pack('>I', zlib.crc32(tag + data))
    pixels = b''.join(b'\0' + bytes([80+y//6, 160+y//8, 180+y//10])*800 for y in range(480))
    return (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', 800, 480, 8, 2, 0, 0, 0))
            + chunk(b'IDAT', zlib.compress(pixels)) + chunk(b'IEND', b''))


def seed(directory, many_tags=False):
    sql = (root.parent / 'src/storage/mod.rs').read_text().split('pub const SCHEMA:&str="')[1].split('";')[0]
    now = int(time.time()*1000)
    db = sqlite3.connect(directory/'slip.sqlite3')
    db.executescript(sql)
    samples = [
        ('灵感/设计', '把常用的东西放在伸手就能碰到的地方。界面也是一样。'),
        ('生活/散步', '傍晚沿着河堤走了四公里，发现桥下新开了一家旧书店。'),
        ('阅读/摘记', '今天试着只留一个问题。**这段话改变了我的哪个想法？**'),
        ('计划/周末', '1. 去花市挑一盆薄荷\n2. 整理上个月的照片\n3. 给老朋友寄明信片'),
        ('灵感/写作', '- [x] 在公园里听一次雨\n- [ ] 写下听到的声音'),
    ]
    for i in range(1000):
        tag, body = samples[i % len(samples)]
        if many_tags:
            tag = f'项目/条目{i:04d}'
        if i % 50 == 2:
            image_id = db.execute('INSERT INTO images(png) VALUES(?)', (landscape(),)).lastrowid
            body += f'\n![图片](slip:{image_id})'
        note = db.execute('INSERT INTO notes(body,created) VALUES(?,?)',
                          (f'#{tag}\n\n{body}', now - i*10368000)).lastrowid
        for item in [tag.split('/')[0], tag]:
            db.execute('INSERT INTO tags VALUES(?,?)', (item, note))
    if not many_tags:
        db.execute("INSERT INTO favorites VALUES('灵感/设计')")
    db.commit()
    db.close()


def read(*args):
    return subprocess.check_output(args, text=True).strip()


# Darwin sys/resource.h, rusage_info_v0. RSS includes shared mappings.
class Usage(ctypes.Structure):
    _fields_ = [('uuid', ctypes.c_uint8 * 16)] + [(name, ctypes.c_uint64) for name in (
        'user_time', 'system_time', 'pkg_idle_wkups', 'interrupt_wkups', 'pageins',
        'wired_size', 'resident_size', 'phys_footprint', 'proc_start_abstime', 'proc_exit_abstime')]


def memory(pid):
    info = Usage()
    lib = ctypes.CDLL('/usr/lib/libproc.dylib', use_errno=True)
    if lib.proc_pid_rusage(pid, 0, ctypes.byref(info)) != 0:
        raise OSError(ctypes.get_errno(), 'proc_pid_rusage')
    return info.resident_size / 2**20, info.phys_footprint / 2**20


def run(directory, executable):
    start = time.perf_counter()
    proc = subprocess.Popen([executable,'--measure'], env=dict(os.environ, SLIP_DATA_DIR=str(directory)), stdout=subprocess.PIPE)
    try:
        with selectors.DefaultSelector() as selector:
            selector.register(proc.stdout, selectors.EVENT_READ)
            if not selector.select(timeout=15):
                raise RuntimeError('等待编辑器回读超时')
            ready = proc.stdout.readline().strip()
            if ready != b'SLIP_READY':
                raise RuntimeError(f'未收到编辑器回读结果 {ready!r}, exit {proc.poll()}')
        elapsed = (time.perf_counter() - start)*1000
        time.sleep(1)
        samples = []
        for _ in range(5):
            samples.append(memory(proc.pid))
            time.sleep(.1)
        code = proc.wait(timeout=10)
        if code != 0:
            raise RuntimeError(f'关窗退出码 {code}')
        rss, footprint = map(statistics.median, zip(*samples))
        print(f'{elapsed:.2f} ms / {rss:.2f} MiB RSS / {footprint:.2f} MiB footprint / exit {code}', flush=True)
        return elapsed, rss, footprint
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--demo',action='store_true',help='启动单个交互测试窗口')
    parser.add_argument('--many-tags', action='store_true', help='使用 1,001 个不同的层级标签')
    parser.add_argument('--compare', type=Path, help='用指定的旧版 .app 交替测量')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='slip-sample-') as temp:
        directory = Path(temp)
        seed(directory, args.many_tags)
        if args.demo:
            subprocess.run([binary], env=dict(os.environ, SLIP_DATA_DIR=temp), check=True)
        else:
            print(platform.mac_ver()[0], read('sysctl','-n','machdep.cpu.brand_string'),
                  int(read('sysctl','-n','hw.memsize'))//(1024**3), 'GiB', datetime.date.today())
            (directory/'.measure').write_text('Slip test only')
            builds = [('当前', binary)]
            if args.compare:
                builds.insert(0, ('对照', args.compare.resolve() / 'Contents/MacOS/Slip'))
            warm = {name: [] for name,_ in builds}
            print('首次启动，各运行一次，未清空系统文件缓存')
            for i in range(6):
                for name, exe in builds:
                    print(name, i, end=' ', flush=True)
                    result = run(directory, exe)
                    if i:
                        warm[name].append(result)
                builds.reverse()
            for name, runs in warm.items():
                print(name, '五轮中位数', [round(statistics.median(x), 2) for x in zip(*runs)])
            db = sqlite3.connect(directory/'slip.sqlite3')
            assert db.execute('SELECT count(*) FROM notes').fetchone() == (1000,)
            assert db.execute('SELECT count(*) FROM drafts').fetchone() == (0,)
            assert db.execute('SELECT count(*) FROM images').fetchone() == (20,)
            db.close()
