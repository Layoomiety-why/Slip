use crate::notes::*;
use anyhow::{ensure, Result};
use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension};
use std::{collections::BTreeMap, path::Path};
pub struct Store(pub Connection);
#[derive(Default)]
pub struct Stats {
    pub count: i64,
    pub first: i64,
    pub tags: Vec<(String, i64)>,
    pub days: BTreeMap<String, i64>,
}
pub const SCHEMA:&str="
CREATE TABLE IF NOT EXISTS notes(id INTEGER PRIMARY KEY,body TEXT NOT NULL,created INTEGER NOT NULL,pin INTEGER NOT NULL DEFAULT 0,trash INTEGER NOT NULL DEFAULT 0);
CREATE INDEX IF NOT EXISTS timeline ON notes(trash,pin DESC,created DESC,id DESC);
CREATE TABLE IF NOT EXISTS tags(tag TEXT,note INTEGER REFERENCES notes(id),PRIMARY KEY(tag,note));
CREATE INDEX IF NOT EXISTS by_note ON tags(note);
CREATE TABLE IF NOT EXISTS images(id INTEGER PRIMARY KEY AUTOINCREMENT,png BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS drafts(name TEXT PRIMARY KEY,body TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS favorites(tag TEXT PRIMARY KEY);
PRAGMA user_version=1; PRAGMA application_id=1397508432;";
impl Store {
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let conn = Connection::open(dir.join("slip.sqlite3"))?;
        conn.busy_timeout(std::time::Duration::from_secs(2))?;
        conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;")?;
        let id: i64 = conn.query_row("PRAGMA application_id", [], |r| r.get(0))?;
        let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if id == 0 && v == 0 {
            ensure!(
                conn.query_row("SELECT COUNT(*) FROM sqlite_master", [], |r| r
                    .get::<_, i64>(0))?
                    == 0,
                "目录中已有其他数据库"
            );
            conn.execute_batch(&format!("BEGIN;{SCHEMA}COMMIT;"))?;
        } else {
            ensure!(id == 1397508432 && v == 1, "无法识别的数据库版本");
        }
        Ok(Self(conn))
    }
    pub fn save(&mut self, id: i64, body: &str, key: &str) -> Result<i64> {
        let body = body.trim();
        ensure!(!body.is_empty(), "请输入内容");
        let tx = self.0.transaction()?;
        let id = if id == 0 {
            tx.execute(
                "INSERT INTO notes(body,created) VALUES(?,?)",
                params![body, Local::now().timestamp_millis()],
            )?;
            tx.last_insert_rowid()
        } else {
            ensure!(
                tx.execute(
                    "UPDATE notes SET body=? WHERE id=? AND trash=0",
                    params![body, id]
                )? == 1,
                "笔记不存在"
            );
            tx.execute("DELETE FROM tags WHERE note=?", [id])?;
            id
        };
        for tag in tags(body) {
            tx.execute("INSERT INTO tags VALUES(?,?)", params![tag, id])?;
        }
        tx.execute("DELETE FROM drafts WHERE name=?", [key])?;
        tx.commit()?;
        Ok(id)
    }
    pub fn draft(&self, k: &str) -> Result<Option<String>> {
        Ok(self
            .0
            .query_row("SELECT body FROM drafts WHERE name=?", [k], |r| r.get(0))
            .optional()?)
    }
    pub fn write_draft(&self, k: &str, s: &str) -> Result<()> {
        if s.is_empty() {
            self.0.execute("DELETE FROM drafts WHERE name=?", [k])?;
        } else {
            self.0
                .execute("INSERT OR REPLACE INTO drafts VALUES(?,?)", [k, s])?;
        }
        Ok(())
    }
    pub fn toggle(&self, id: i64, trash: bool) -> Result<()> {
        self.0.execute(
            if trash {
                "UPDATE notes SET trash=1-trash WHERE id=?"
            } else {
                "UPDATE notes SET pin=1-pin WHERE id=?"
            },
            [id],
        )?;
        Ok(())
    }
    pub fn favorite(&self, t: &str) -> Result<()> {
        if self.0.execute("DELETE FROM favorites WHERE tag=?", [t])? == 0 {
            self.0.execute("INSERT INTO favorites VALUES(?)", [t])?;
        }
        Ok(())
    }
    pub fn favorites(&self) -> Result<Vec<String>> {
        let mut stmt = self.0.prepare("SELECT tag FROM favorites ORDER BY tag")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn store_image(&self, b: &[u8]) -> Result<i64> {
        self.0.execute("INSERT INTO images(png) VALUES(?)", [b])?;
        Ok(self.0.last_insert_rowid())
    }
    pub fn image(&self, id: i64) -> Result<Vec<u8>> {
        Ok(self
            .0
            .query_row("SELECT png FROM images WHERE id=?", [id], |r| r.get(0))?)
    }
    pub fn stats(&self) -> Result<Stats> {
        let (count, first) = self.0.query_row(
            "SELECT count(*),coalesce(min(created),0) FROM notes WHERE trash=0",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let mut stmt=self.0.prepare("SELECT tag,count(*) FROM tags JOIN notes ON notes.id=note WHERE trash=0 GROUP BY tag ORDER BY tag")?;
        let tags = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut stmt=self.0.prepare("SELECT date(created/1000,'unixepoch','localtime'),count(*) FROM notes WHERE trash=0 AND created>? GROUP BY 1")?;
        let days = stmt
            .query_map([Local::now().timestamp_millis() - 85 * 86400000], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Stats {
            count,
            first,
            tags,
            days,
        })
    }
    pub fn list(&self, q: &Query, limit: i64, offset: i64) -> Result<Vec<Note>> {
        let day = if let View::Day(d) = &q.view {
            d.as_str()
        } else {
            ""
        };
        let seed = match q.view {
            View::Daily => Local::now().timestamp() / 86400,
            View::Random(seed) => seed,
            _ => 0,
        };
        let order = if seed != 0 {
            "((id*48271+?7)*((?7%773)+1023))%2147483647"
        } else {
            "pin DESC,created DESC,id DESC"
        };
        let sql = format!(
            "SELECT id,body,created,pin FROM notes WHERE trash=?1 AND created>=?2
 AND (?3='' OR instr(lower(body),lower(?3))>0)
 AND (?4='' OR id IN (SELECT note FROM tags WHERE tag=?4))
 AND (?5='' OR date(created/1000,'unixepoch','localtime')=?5)
 AND (?6=0 OR instr(body,'](slip:')>0)
 AND (?7=0 OR created < strftime('%s','now','localtime','start of day','utc')*1000)
 ORDER BY {order} LIMIT ?8 OFFSET ?9"
        );
        let mut stmt = self.0.prepare_cached(&sql)?;
        let rows = stmt.query_map(
            params![
                q.view == View::Trash,
                q.since,
                q.search.trim(),
                q.view.tag(),
                day,
                q.photos,
                seed,
                limit,
                offset
            ],
            |r| {
                Ok(Note {
                    id: r.get(0)?,
                    body: r.get(1)?,
                    time: r.get(2)?,
                    pin: r.get(3)?,
                })
            },
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[test]
fn paging_and_pinning() -> Result<()> {
    let db = Connection::open_in_memory()?;
    db.execute_batch(SCHEMA)?;
    let mut store = Store(db);
    for i in 0..42 {
        store.save(0, &format!("#计划/明天 第{i}条"), "draft")?;
    }
    store.toggle(1, false)?;
    let q = Query {
        view: View::Tag("计划".into()),
        ..Default::default()
    };
    let mut ids = Vec::new();
    for page in 0..3 {
        ids.extend(store.list(&q, 20, page * 20)?.into_iter().map(|n| n.id));
    }
    assert_eq!(ids[0], 1);
    assert_eq!(ids.len(), 42);
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 42);
    assert_eq!(store.stats()?.tags[0].1, 42);
    Ok(())
}
