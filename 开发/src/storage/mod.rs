use crate::notes::*;
use anyhow::{ensure, Result};
use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension};
use std::{collections::BTreeMap, path::Path};
pub struct Store(pub Connection);
#[derive(Default)]
pub struct Stats {
    pub count: i64,
    pub untagged: i64,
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
pub fn date_range(s: &str) -> Option<(String, String)> {
    let (a, b) = s.split_once("..")?;
    let a = a.parse::<chrono::NaiveDate>().ok()?;
    let b = b.parse::<chrono::NaiveDate>().ok()?;
    Some((a.min(b).to_string(), a.max(b).to_string()))
}
impl Store {
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let conn = Connection::open(dir.join("slip.sqlite3"))?;
        // SplitMix64 finalizer distributes consecutive row ids across the whole ranking.
        conn.create_scalar_function(
            "review_rank",
            2,
            rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC
                | rusqlite::functions::FunctionFlags::SQLITE_UTF8,
            |ctx| {
                let mut x = (ctx.get::<i64>(0)? as u64)
                    .wrapping_add((ctx.get::<i64>(1)? as u64).wrapping_mul(0x9e3779b97f4a7c15));
                x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
                x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
                Ok((x ^ (x >> 31)) as i64)
            },
        )?;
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
    pub fn add_tags(&mut self, ids: &std::collections::BTreeSet<usize>, input: &str) -> Result<()> {
        ensure!(!ids.is_empty(), "未选择笔记");
        let names = batch_tags(input)?;
        let tx = self.0.transaction()?;
        for &id in ids {
            let body: String = tx
                .query_row("SELECT body FROM notes WHERE id=? AND trash=0", [id], |r| {
                    r.get(0)
                })
                .optional()?
                .ok_or_else(|| anyhow::anyhow!("笔记已变化，未添加标签"))?;
            let next = append_tags(&body, &names)?;
            if next != body {
                tx.execute("UPDATE notes SET body=? WHERE id=?", params![next, id])?;
                tx.execute("DELETE FROM tags WHERE note=?", [id])?;
                for name in tags(&next) {
                    tx.execute("INSERT INTO tags VALUES(?,?)", params![name, id])?;
                }
            }
            let key = format!("edit:{id}");
            if let Some(draft) = tx
                .query_row("SELECT body FROM drafts WHERE name=?", [&key], |r| {
                    r.get::<_, String>(0)
                })
                .optional()?
            {
                tx.execute(
                    "UPDATE drafts SET body=? WHERE name=?",
                    params![append_tags(&draft, &names)?, key],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }
    pub fn trash_selected(&mut self, ids: &std::collections::BTreeSet<usize>) -> Result<()> {
        let tx = self.0.transaction()?;
        {
            let mut update = tx.prepare("UPDATE notes SET trash=1 WHERE id=? AND trash=0")?;
            for &id in ids {
                ensure!(
                    update.execute([id as i64])? == 1,
                    "笔记已变化，本次未删除任何笔记"
                );
            }
        }
        tx.commit()?;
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
    pub fn change_tag(&mut self, old: &str, new: Option<&str>) -> Result<()> {
        let tx = self.0.transaction()?;
        if let Some(name) = new {
            ensure!(
                tags(&format!("#{name}")).contains(name) && !name.contains(' '),
                "标签名称无效"
            );
            ensure!(
                !tx.prepare(
                    "SELECT 1 FROM tags JOIN notes ON notes.id=note WHERE trash=0 AND tag=?"
                )?
                .exists([name])?,
                "同级已有此标签"
            );
        }
        let mut query =
            tx.prepare("SELECT id,body FROM notes JOIN tags ON note=id WHERE trash=0 AND tag=?")?;
        let rows = query
            .query_map([old], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(query);
        for (id, body) in rows {
            let updated = change_body(&body, old, new)?;
            ensure!(updated != body, "标签索引与正文不一致，操作已取消");
            tx.execute("UPDATE notes SET body=? WHERE id=?", params![updated, id])?;
            tx.execute("DELETE FROM tags WHERE note=?", [id])?;
            for tag in tags(&updated) {
                tx.execute("INSERT INTO tags VALUES(?,?)", params![tag, id])?;
            }
        }
        let mut query = tx.prepare("SELECT tag FROM favorites")?;
        let pins = query
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(query);
        for pin in pins {
            let next = change_path(&pin, old, new);
            if next.as_ref() == Some(&pin) {
                continue;
            }
            tx.execute("DELETE FROM favorites WHERE tag=?", [&pin])?;
            if let Some(t) = next {
                tx.execute("INSERT OR IGNORE INTO favorites VALUES(?)", [t])?;
            }
        }
        let mut query = tx.prepare("SELECT name,body FROM drafts")?;
        let drafts = query
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(query);
        for (key, body) in drafts {
            let dest = key
                .strip_prefix("new:")
                .map(|t| format!("new:{}", change_path(t, old, new).unwrap_or_default()))
                .unwrap_or_else(|| key.clone());
            let updated = change_body(&body, old, new)?;
            if key != dest {
                ensure!(
                    !tx.prepare("SELECT 1 FROM drafts WHERE name=?")?
                        .exists([&dest])?,
                    "目标页也有草稿，请先保存草稿再操作"
                );
            }
            tx.execute(
                "UPDATE drafts SET name=?,body=? WHERE name=?",
                params![dest, updated, key],
            )?;
        }
        tx.commit()?;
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
            untagged: self.0.query_row("SELECT count(*) FROM notes WHERE trash=0 AND NOT EXISTS (SELECT 1 FROM tags WHERE note=notes.id)", [], |r| r.get(0))?,
            first,
            tags,
            days,
        })
    }
    fn select(q: &Query) -> (String, Vec<rusqlite::types::Value>, &'static str, i64) {
        let day = if let View::Day(d) = &q.view {
            d.as_str()
        } else {
            ""
        };
        let seed = match q.view {
            View::Random(seed) => seed,
            _ => 0,
        };
        let order = if seed != 0 {
            "review_rank(id,?)"
        } else if q.oldest {
            "created,id"
        } else {
            "pin DESC,created DESC,id DESC"
        };
        let mut sql=" FROM notes WHERE trash=? AND created>=? AND (?='' OR id IN (SELECT note FROM tags WHERE tag=?)) AND (?='' OR date(created/1000,'unixepoch','localtime')=?) AND (?=0 OR instr(body,'](slip:')>0)".to_string();
        if q.view == View::Untagged {
            sql.push_str(" AND NOT EXISTS (SELECT 1 FROM tags WHERE note=notes.id)");
        }
        let mut args: Vec<rusqlite::types::Value> = vec![
            (q.view == View::Trash).into(),
            q.since.into(),
            q.view.tag().to_string().into(),
            q.view.tag().to_string().into(),
            day.to_string().into(),
            day.to_string().into(),
            q.photos.into(),
        ];
        for word in q.search.split_whitespace() {
            if let Some(tag) = word.strip_prefix('#').filter(|t| !t.is_empty()) {
                sql.push_str(" AND id IN (SELECT note FROM tags WHERE tag=? COLLATE NOCASE)");
                args.push(tag.to_string().into());
            } else if let Some((from, to)) = date_range(word) {
                sql.push_str(" AND date(created/1000,'unixepoch','localtime') BETWEEN ? AND ?");
                args.push(from.into());
                args.push(to.into());
            } else {
                sql.push_str(" AND instr(lower(body),?)>0");
                args.push(word.to_ascii_lowercase().into());
            }
        }
        (sql, args, order, seed)
    }
    pub fn matching_ids(&self, q: &Query) -> Result<std::collections::BTreeSet<usize>> {
        let (sql, args, _, _) = Self::select(q);
        let mut stmt = self.0.prepare(&format!("SELECT id{sql}"))?;
        let ids = stmt.query_map(rusqlite::params_from_iter(args), |r| r.get(0))?;
        Ok(ids.collect::<rusqlite::Result<_>>()?)
    }
    pub fn matches(&self, q: &Query) -> Result<usize> {
        let (sql, args, _, _) = Self::select(q);
        Ok(self.0.query_row(
            &format!("SELECT count(*){sql}"),
            rusqlite::params_from_iter(args),
            |r| r.get(0),
        )?)
    }
    pub fn list(&self, q: &Query, limit: i64, offset: i64) -> Result<Vec<Note>> {
        let (sql, mut args, order, seed) = Self::select(q);
        if seed != 0 {
            args.push(seed.into());
        }
        args.extend([rusqlite::types::Value::from(limit), offset.into()]);
        let sql = format!("SELECT id,body,created,pin{sql} ORDER BY {order} LIMIT ? OFFSET ?");
        let mut stmt = self.0.prepare_cached(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(args), |r| {
            Ok(Note {
                id: r.get(0)?,
                body: r.get(1)?,
                time: r.get(2)?,
                pin: r.get(3)?,
            })
        })?;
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

#[test]
fn manage_tags() -> Result<()> {
    let db = Connection::open_in_memory()?;
    db.execute_batch(SCHEMA)?;
    let mut store = Store(db);
    let id = store.save(0, "#父/子 #父 #父母 文本 ", "")?;
    let code = "`#父` [#父](url)\n\n~~~\n#父\n~~~";
    store.save(0, code, "")?;
    let trash = store.save(0, "#父 回收", "")?;
    store.toggle(trash, true)?;
    store.favorite("父/子")?;
    store.write_draft("new:父/子", "#父/子 草稿")?;
    store.save(0, "#父 唯一", "")?;
    let mut q = Query {
        view: View::Untagged,
        ..Default::default()
    };
    assert_eq!(store.stats()?.untagged, 1);
    assert_eq!(store.list(&q, 10, 0)?[0].body, code);
    assert!(store.change_tag("父", Some("父母")).is_err());
    store.change_tag("父", Some("新"))?;
    assert_eq!(store.favorites()?, ["新/子"]);
    assert_eq!(
        store.stats()?.tags.iter().find(|p| p.0 == "新").unwrap().1,
        2
    );
    store.write_draft("new:子", "冲突")?;
    assert!(store.change_tag("新", None).is_err());
    assert_eq!(store.favorites()?, ["新/子"]);
    store.write_draft("new:子", "")?;
    store.change_tag("新", None)?;
    assert_eq!(store.favorites()?, ["子"]);
    assert_eq!(store.draft("new:子")?.as_deref(), Some("#子 草稿"));
    assert_eq!(store.stats()?.untagged, 2);
    q.search = "唯一".into();
    assert_eq!(store.list(&q, 10, 0)?.len(), 1);
    store.toggle(trash, true)?;
    let all = store.list(&Query::default(), 10, 0)?;
    assert_eq!(
        all.iter().find(|n| n.id == id).unwrap().body,
        "#子  #父母 文本"
    );
    assert_eq!(all.iter().find(|n| n.id == trash).unwrap().body, "#父 回收");
    Ok(())
}
