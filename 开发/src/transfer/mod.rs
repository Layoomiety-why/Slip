use crate::{
    notes::Note,
    storage::{Store, SCHEMA},
};
use anyhow::{ensure, Result};
use rusqlite::{backup::Backup, Connection, DatabaseName, OpenFlags};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};
fn schema(db: &Connection) -> Result<Vec<String>> {
    let mut stmt=db.prepare("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL AND name NOT LIKE 'sqlite_%' ORDER BY name")?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
fn checked(path: &Path) -> Result<Connection> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; BEGIN;")?;
    let valid=db.query_row("SELECT (SELECT application_id FROM pragma_application_id)=1397508432 AND (SELECT user_version FROM pragma_user_version)=1",[],|r|r.get::<_,bool>(0))?;
    ensure!(valid, "不是支持的轻笺备份");
    let model = Connection::open_in_memory()?;
    model.execute_batch(SCHEMA)?;
    ensure!(schema(&db)? == schema(&model)?, "备份表结构不匹配");
    ensure!(
        db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? == "ok",
        "备份损坏"
    );
    ensure!(
        !db.prepare("PRAGMA foreign_key_check")?.exists([])?,
        "备份缺少关联数据"
    );
    Ok(db)
}
pub fn inspect(path: &Path) -> Result<(i64, i64)> {
    Ok(checked(path)?.query_row(
        "SELECT (SELECT COUNT(*) FROM notes WHERE trash=0),(SELECT COUNT(*) FROM images)",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}
impl Store {
    pub fn backup(&self, dir: &Path) -> Result<PathBuf> {
        fs::create_dir_all(dir)?;
        let dest = dir.join(format!(
            "Slip-{}.sqlite3",
            chrono::Local::now().format("%Y%m%d-%H%M%S-%f")
        ));
        let tmp = dest.with_extension("pending");
        fs::File::create_new(&tmp)?;
        self.0.backup(DatabaseName::Main, &tmp, None)?;
        checked(&tmp)?;
        fs::rename(tmp, &dest)?;
        Ok(dest)
    }
    pub fn restore(&mut self, src: &Path, safety: &Path) -> Result<PathBuf> {
        let source = checked(src)?;
        let previous = self.backup(safety)?;
        let backup = Backup::new(&source, &mut self.0)?;
        backup.run_to_completion(128, Duration::from_millis(1), None)?;
        Ok(previous)
    }
    pub fn export(&self, dir: &Path, notes: &[Note]) -> Result<PathBuf> {
        ensure!(!notes.is_empty(), "没有可导出的笔记");
        let root = dir.join(format!(
            "轻笺-{}",
            chrono::Local::now().format("%Y%m%d-%H%M%S-%f")
        ));
        fs::create_dir(&root)?;
        let dest = root.join("笔记.md");
        let mut out = fs::File::create_new(&dest)?;
        for note in notes {
            let mut s = note.body.clone();

            for tail in note.body.split("](slip:").skip(1) {
                if let Some((num, _)) = tail.split_once(')') {
                    if let Ok(id) = num.parse::<i64>() {
                        let dir = root.join("images");
                        fs::create_dir_all(&dir)?;
                        fs::write(dir.join(format!("{id}.png")), self.image(id)?)?;
                        s = s.replace(&format!("](slip:{id})"), &format!("](images/{id}.png)"));
                    }
                }
            }
            writeln!(out, "## {}\n\n{}\n\n---\n", crate::stamp(note.time), s)?;
        }
        out.sync_all()?;
        Ok(dest)
    }
}
#[test]
fn round_trip() -> Result<()> {
    use crate::notes::*;
    let root = std::env::temp_dir().join(format!(
        "slip-test-{}",
        chrono::Local::now().timestamp_nanos_opt().unwrap()
    ));
    let mut a = Store::open(&root.join("原库"))?;
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::new(3, 4).write_to(&mut png, image::ImageFormat::Png)?;
    let img = a.store_image(png.get_ref())?;
    let body = format!("#中文/一 #中文/二\n![截图](slip:{img})");
    let id = a.save(0, "原稿", "")?;
    let created = a.list(&Query::default(), 1, 0)?[0].time;
    a.save(id, &body, "")?;
    a.toggle(id, false)?;
    let other = a.save(0, "待恢复", "")?;
    a.toggle(other, true)?;
    a.write_draft("new", "草稿")?;
    drop(a);
    let a = Store::open(&root.join("原库"))?;
    let backup = a.backup(&root)?;
    assert_eq!(inspect(&backup)?, (1, 1));
    let mut b = Store::open(&root.join("新库"))?;
    b.restore(&backup, &root.join("安全副本"))?;
    assert_eq!(b.draft("new")?.as_deref(), Some("草稿"));
    let mut q = Query {
        view: View::Tag("中文".into()),
        search: "截图".into(),
        photos: true,
        ..Default::default()
    };
    let rows = b.list(&q, 20, 0)?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].body, body);
    assert!(rows[0].pin);
    assert_eq!(rows[0].time, created);
    b.change_tag("中文", Some("项目"))?;
    b.change_tag("项目/二", None)?;
    q.view = View::Tag("项目".into());
    let rows = b.list(&q, 20, 0)?;
    assert_eq!(rows[0].time, created);
    assert!(rows[0].pin);
    let file = b.export(&root, &rows)?;
    assert!(fs::read_to_string(&file)?.contains("#项目/一"));
    assert!(fs::read_to_string(&file)?.contains("images/1.png"));
    assert_eq!(
        image::open(file.parent().unwrap().join("images/1.png"))?.height(),
        4
    );
    q = Query {
        view: View::Trash,
        ..Default::default()
    };
    assert_eq!(b.list(&q, 5, 0)?.len(), 1);
    b.toggle(other, true)?;
    assert_eq!(b.stats()?.count, 2);
    fs::write(root.join("bad"), b"broken")?;
    assert!(b.restore(&root.join("bad"), &root).is_err());
    assert_eq!(b.stats()?.count, 2);
    drop(b);
    drop(a);
    fs::remove_dir_all(root)?;
    Ok(())
}
