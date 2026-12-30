"""Run from 开发 with the path of the release exe. Only uses temporary fixtures."""
import io, json, sqlite3, statistics, subprocess, sys, tempfile, time
from pathlib import Path
import psutil
from PIL import Image

exe = Path(sys.argv[1]).resolve(strict=True)
schema = Path("src/storage/mod.rs").read_text("utf8").split('SCHEMA:&str="')[1].split('";')[0]
def seed(root, n):
    (root / "fixture").touch()
    db = root / "data/slip.sqlite3"
    if n:
        db.parent.mkdir()
        c = sqlite3.connect(db)
        c.executescript(schema)
        img = io.BytesIO()
        Image.new("RGB", (800,480), "#92dfba").save(img,"PNG")
        c.execute("INSERT INTO images VALUES(1,?)",(img.getvalue(),))
        for i in range(n):
            tag = 'collection' if i%3==0 else f'灵感/主题{i%32}'
            raw = f'#{tag}\n\n第 {i} 条散步记录。今天沿河走了半小时，**记住这段路**。'
            if i==0: raw += '\n\n![图片](slip:1)'
            c.execute('INSERT INTO notes VALUES(?,?,?,0,0)',(i+1,raw,int(time.time()*1000)-864000*i-5000))
            c.execute('INSERT INTO tags VALUES(?,?)',(tag,i+1))
        c.commit()
        c.close()
    return db

def run(n, exercise):
    with tempfile.TemporaryDirectory(prefix="slip-bench-") as tmp:
        root=Path(tmp)
        db=seed(root,n)
        t=time.perf_counter()
        p=subprocess.Popen([str(exe),"--measure"]+(["--exercise"] if exercise else []),cwd=root)
        ready=root/"ready"
        while not ready.exists() or not ready.stat().st_size:
            assert p.poll() is None and time.perf_counter()-t<15
            time.sleep(.001)
        elapsed=round((time.perf_counter()-t)*1000,2)
        values=ready.read_text().split()
        proc=psutil.Process(p.pid)
        samples=[]
        while p.poll() is None:
            dt=time.perf_counter()-t
            assert dt<15
            try:
                children=proc.children(recursive=True)
                m=proc.memory_full_info()
                samples.append([round(dt,3),len(children)]+[round(v/1048576,3) for v in (m.uss,m.rss,m.private,m.peak_wset)])
            except psutil.NoSuchProcess:
                break
            time.sleep(.1)
        assert p.wait(timeout=2)==0 and all(row[1]==0 for row in samples)
        identity=(root/"identity").read_text()
        assert identity=="true true true",identity
        c=sqlite3.connect(db)
        assert c.execute("select count(*) from notes").fetchone()[0]==n+int(exercise)
        if exercise:
            assert (root/"exercised").exists()
            print("picker,query:",(root/"tag").read_text(),(root/"query").read_text(),flush=True)
            assert (root/"query").read_text().split()[1]==str(n)
            assert c.execute("select body from notes order by id desc limit 1").fetchone()[0]=="#练习/模拟\n\n更新内容"
        c.close()
        cols=list(zip(*(row for row in samples if .3<row[0]-elapsed/1000<3.55))) if exercise else list(zip(*(row for row in samples if row[0]-elapsed/1000>1.2)))
        result=dict(picker=(root/"tag").read_text() if exercise else None,query=(root/"query").read_text() if exercise else None,identity=identity,n=n,exercise=exercise,launch_ms=elapsed,main_us=values,median=[round(statistics.median(x),2) for x in cols[2:5]],peak_uss=max(cols[2]),peak_ws=max(cols[5]),exit=p.returncode)
        print(result,flush=True)
        result['samples']=samples
        return result
out=[]
for n,exercise in [(0,False)]+[(n,e) for n,e in [(34,False),(1000,False),(1000,True)] for _ in range(3)]+[(10000,True)]:
    out.append(run(n,exercise))
    Path("src/win32/installed-results.json").write_text(json.dumps(out,indent=1))
