use super::*;
// Private hidden host for control state. Render only the app's own draw calls into a fresh bitmap.
unsafe fn host() -> HWND {
    let w = CreateWindowExW(
        0,
        wide("STATIC").as_ptr(),
        null(),
        WS_POPUP,
        0,
        0,
        1440,
        878,
        null_mut(),
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    );
    assert!(!w.is_null());
    w
}

fn fixture(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "轻笺-{}-{}-{}",
        name,
        std::process::id(),
        Local::now().timestamp_nanos_opt().unwrap()
    ));
    std::fs::create_dir(&dir).unwrap();
    dir
}
#[test]
fn interactions() -> anyhow::Result<()> {
    let dir = fixture("存储");
    unsafe {
        let w = host();
        let mut app = App::init(w, Library::open(&dir)?);
        assert!(Library::open(&dir).is_err());
        set(app.editor, "#计划/读书\n\n初稿");
        app.act(Act::Save, false, false);
        let id = app.notes[0].id;
        app.act(Act::Edit(id), false, true);
        assert_eq!(read(app.editor), "#计划/读书\n初稿");
        assert!(app.remember());
        assert!(app.lib.db.draft(&app.key())?.is_none());
        set(app.editor, "#计划/读书\n\n**更新**");
        app.save();
        set(app.search, "更新");
        app.refresh();
        assert_eq!(app.list.len(), 1);
        set(app.search, "初稿");
        app.refresh();
        assert!(app.list.is_empty());
        MoveWindow(app.editor, 0, 0, 720, 180, 0);
        app.act(Act::Go("计划".into()), false, false);
        assert_eq!(app.list.len(), 1);
        assert_eq!(read(app.editor), "#计划\n");
        assert_eq!(SendMessageW(app.editor, EM_GETLINECOUNT, 0, 0), 2);
        app.toggle(id, true);
        assert!(app.list.is_empty());
        app.act(Act::Go("@trash".into()), false, false);
        assert_eq!(app.list.len(), 1);
        app.act(Act::Restore(id), false, false);
        assert!(app.list.is_empty());
        app.act(Act::Go("@all".into()), false, false);
        set(app.editor, "未提交的草稿");
        assert!(app.remember());
        drop(app);
        DestroyWindow(w);
        let w = host();
        let mut app = App::init(w, Library::open(&dir)?);
        assert_eq!(read(app.editor), "未提交的草稿");
        assert_eq!(app.notes[0].body, "#计划/读书\n\n**更新**");
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(33, 12, image::Rgb([123, 14, 95]))
            .write_to(&mut bytes, image::ImageFormat::Png)?;
        let pic = Photo::decode(bytes.get_ref(), false)?;
        let png = pic.png()?;
        assert_eq!(
            image::load_from_memory(&png)?.to_rgb8().get_pixel(1, 1).0,
            [123, 14, 95]
        );
        let key = app.lib.db.store_image(&png)?;
        set(app.editor, &format!("![图片](slip:{key})"));
        app.save();
        app.only_img = true;
        app.refresh();
        assert_eq!(app.list.len(), 1);
        assert!(app.ensure_pic(&key.to_string()));
        let path = app.lib.db.backup(&dir)?;
        assert_eq!(transfer::inspect(&path)?, (2, 1));
        let dest = app.lib.db.export(&dir, &app.selected()?)?;
        assert_eq!(
            std::fs::read(dest.parent().unwrap().join(format!("images/{key}.png")))?,
            png
        );
        app.toggle(app.notes[0].id, true);
        app.lib.db.restore(&path, &dir.join("恢复前"))?;
        app.refresh();
        assert_eq!(app.list.len(), 1);
        drop(app);
        DestroyWindow(w);
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
#[test]
fn save_button_clearance() -> anyhow::Result<()> {
    let dir = fixture("布局");
    unsafe {
        let win = host();
        let mut app = App::init(win, Library::open(&dir)?);
        set(app.editor, "测试");
        app.save();
        for d in [96, 120, 144, 192] {
            let dc = CreateCompatibleDC(null_mut());
            let bmp = CreateBitmap(px(1180, d), px(780, d), 1, 32, null());
            let old = SelectObject(dc, bmp);
            let fonts = Fonts::new(d);
            let c = Canvas {
                dc,
                d,
                f: fonts.handles.clone(),
            };
            for edit in [false, true] {
                if edit {
                    app.act(Act::Edit(app.notes[0].id), false, true);
                } else {
                    app.reset();
                }
                for text in ["文字", "第一行\n第二行\n第三行\n第四行"] {
                    set(app.editor, text);
                    app.draw(&c, 1180, 780);
                    assert!(!app.hits.iter().any(|h| h.4 == Act::Filter));
                    let Hit(x, y, _, _, _) =
                        *app.hits.iter().find(|hit| hit.4 == Act::Save).unwrap();
                    let mut rc: RECT = std::mem::zeroed();
                    assert_ne!(GetWindowRect(app.editor, &mut rc), 0);
                    let mut pt = POINT {
                        x: rc.left,
                        y: rc.bottom,
                    };
                    ScreenToClient(win, &mut pt);
                    assert!(
                        px(y, d) - pt.y >= px(4, d) - 1,
                        "dpi {d}, bottom {}, top {}",
                        pt.y,
                        px(y, d)
                    );
                    assert_eq!(GetPixel(dc, px(x + 12, d), px(y + 1, d)), rgb(GREEN));
                    assert_eq!(app.hit(x + 12, y + 1), Some(Act::Save));
                    if d == 192 && !edit && text == "文字" {
                        assert_eq!(px(y, d) - pt.y, 8);
                        if let Some(dest) = std::env::var_os("SLIP_BUTTON_RENDER") {
                            // Composite the hidden EDIT onto our own GDI test surface.
                            let state = SaveDC(dc);
                            SetViewportOrgEx(dc, pt.x, pt.y - (rc.bottom - rc.top), null_mut());
                            SendMessageW(app.editor, WM_PRINTCLIENT, dc as _, PRF_CLIENT as isize);
                            RestoreDC(dc, state);
                            let (w, h) = (268, 184);
                            let out = CreateCompatibleDC(dc);
                            let photo = Photo {
                                handle: CreateBitmap(w, h, 1, 32, null()),
                                w,
                                h,
                            };
                            let prev = SelectObject(out, photo.handle);
                            BitBlt(out, 0, 0, w, h, dc, px(x, d) - 156, px(y, d) - 70, SRCCOPY);
                            SelectObject(out, prev);
                            DeleteDC(out);
                            std::fs::write(dest, photo.png()?)?;
                        }
                    }
                }
            }
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
        }
        DestroyWindow(win);
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn shortcuts_and_search() -> anyhow::Result<()> {
    let dir = fixture("快捷键");
    unsafe {
        let w = host();
        let mut app = App::init(w, Library::open(&dir)?);
        let e = app.editor;
        for (key, shift, expected) in [
            (VK_B, false, "**你好**"),
            (VK_I, false, "*你好*"),
            (VK_X, true, "~~你好~~"),
            (VK_1, false, "# 你好"),
            (VK_2, false, "## 你好"),
            (VK_3, false, "### 你好"),
            (VK_7, true, "1. 你好"),
            (VK_8, true, "- 你好"),
            (VK_9, true, "> 你好"),
        ] {
            set(e, "你好");
            SendMessageW(e, EM_SETSEL, 0, -1);
            assert!(input::format_key(e, key, shift));
            assert_eq!(read(e), expected);
            input::format_key(e, key, shift);
            assert_eq!(read(e), "你好");
        }
        set(e, "🌿");
        input::format_key(e, VK_B, false);
        assert_eq!(input::range(e).1, 4);
        let t = "🌿\r\n#读尾 继续";
        let v = t.encode_utf16().collect::<Vec<_>>();
        assert_eq!(picker::token(&v, 6), Some((5, 7, "读".into())));
        assert!(picker::token(&[35, 32], 2).is_none());
        for i in 0..45 {
            app.lib
                .db
                .save(0, &format!("#记录/阅读 中文 Slip {i}"), "new:")?;
        }
        app.index();
        app.refresh();
        app.scroll = 140;
        set(app.search, "sLIP 中文 #记录");
        app.search_now();
        assert_eq!(app.total, 45);
        assert_eq!(app.notes.len(), 20);
        app.load(true);
        assert_eq!(app.notes.len(), 40);
        app.oldest = true;
        app.refresh();
        assert_eq!(app.notes[0].id, 1);
        set(app.search, "2000-01-01..2001-01-01");
        app.search_now();
        assert_eq!(app.total, 0);
        app.filter = 3;
        app.only_img = true;
        app.act(Act::Clear, false, false);
        assert_eq!(app.scroll, 140);
        assert_eq!(
            (app.filter, app.oldest, app.only_img, app.searching),
            (0, false, false, false)
        );
        assert_eq!(app.notes.len(), 20);
        app.act(Act::Go("记录".into()), false, false);
        set(app.search, "中文");
        app.search_now();
        app.only_img = true;
        app.filter = 2;
        app.oldest = true;
        app.refresh();
        assert!(app.notes.is_empty());
        set(app.search, "");
        app.search_now();
        assert_eq!(app.view, "记录");
        assert_eq!(app.notes.len(), 20);
        assert_eq!(
            (app.filter, app.oldest, app.only_img, app.searching),
            (0, false, false, false)
        );
        drop(app);
        DestroyWindow(w);
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
#[test]
fn previews() -> anyhow::Result<()> {
    let Some(root) = std::env::var_os("SLIP_PREVIEWS") else {
        return Ok(());
    };
    let dir = fixture("预览");
    unsafe {
        let w = host();
        let mut app = App::init(w, Library::open(&dir)?);
        for s in [
            "#日常/城市\n\n下班后换了一条路。原来小巷子里还藏着一家唱片店。",
            "#阅读/摘记\n\n写日记时，试着少下一点结论，多记几个散步途中看到的细节。",
            "#日常/散步\n\n周六的散步路线：沿河向南，过第二座桥，到旧书店坐一会儿。",
            "#灵感/设计\n\n**散步时想到的事**\n\n记录一个念头，只需要打开、写下、按回车。",
        ] {
            app.lib.db.save(0, s, "new:")?;
        }
        app.index();
        app.reset();
        let dc = CreateCompatibleDC(null_mut());
        let fonts = Fonts::new(96);
        let c = Canvas {
            dc,
            d: 96,
            f: fonts.handles.clone(),
        };
        let photo = Photo {
            handle: CreateBitmap(1080, 720, 1, 32, null()),
            w: 1080,
            h: 720,
        };
        for search in [false, true] {
            let old = SelectObject(dc, photo.handle);
            SetBkMode(dc, TRANSPARENT as _);
            if search {
                set(app.search, "散步");
                app.search_now();
            } else {
                set(app.editor, "#");
            }
            app.draw(&c, 1080, 720);
            let mut point = POINT { x: 0, y: 0 };
            for edit in [app.search, app.editor] {
                if search && edit == app.editor {
                    continue;
                }
                let mut r = std::mem::zeroed();
                GetWindowRect(edit, &mut r);
                point = POINT {
                    x: r.left,
                    y: r.top,
                };
                ScreenToClient(w, &mut point);
                if edit == app.search {
                    c.text(
                        point.x,
                        30,
                        if search { "散步" } else { "搜索" },
                        0,
                        if search { INK } else { GRAY },
                    );
                    continue;
                }
                let st = SaveDC(dc);
                SetViewportOrgEx(dc, point.x, point.y, null_mut());
                SendMessageW(edit, WM_PRINTCLIENT, dc as _, PRF_CLIENT as _);
                RestoreDC(dc, st);
            }
            if !search {
                app.picker.rows = app.tags.keys().cloned().collect();
                let st = SaveDC(dc);
                SetViewportOrgEx(dc, point.x, point.y + 24, null_mut());
                app.picker.paint(&c);
                RestoreDC(dc, st);
            }
            SelectObject(dc, old);
            std::fs::write(
                std::path::PathBuf::from(&root).join(if search {
                    "search.png"
                } else {
                    "tags.png"
                }),
                photo.png()?,
            )?;
        }
        DeleteDC(dc);
        DestroyWindow(w);
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn rich_edit_styles_and_undo() -> anyhow::Result<()> {
    let dir = fixture("排版");
    unsafe {
        let w = host();
        let app = App::init(w, Library::open(&dir)?);
        let e = app.editor;
        let doc = rich::document(e).unwrap();
        let color = |i| {
            doc.Range(i, i + 1)
                .unwrap()
                .GetFont()
                .unwrap()
                .GetForeColor()
                .unwrap() as u32
        };
        let text = "🌿\n#中文/测试 正文\n`#代码` [#链接](url)\n# 标题";
        set(e, text);
        assert_eq!(read(e), text);
        assert_eq!(color(3), rgb(BLUE));
        assert_eq!(color(8), rgb(BLUE));
        for i in [9, 10, 14, 20, 31] {
            assert_eq!(color(i), rgb(INK), "index {i}");
        }
        let para = doc.Range(0, 1)?.GetPara()?;
        assert_eq!(doc.Range(3, 4)?.GetFont()?.GetSize()?, 10.5);
        assert_eq!(para.GetLineSpacingRule()?, 5);
        assert_eq!(para.GetSpaceAfter()?, 3.75);
        input::replace(e, 3, 4, "");
        rich::style(e);
        assert_eq!(color(3), rgb(INK));
        assert_eq!(input::range(e).1, 3);
        SendMessageW(e, windows_sys::Win32::UI::Controls::EM_UNDO, 0, 0);
        assert_eq!(read(e), text);
        set(e, "一\n二");
        SendMessageW(e, EM_SETSEL, 0, -1);
        input::format_key(e, VK_7, true);
        assert_eq!(read(e), "1. 一\n2. 二");
        DestroyWindow(w);
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn walk_navigation() -> anyhow::Result<()> {
    let dir = fixture("漫步");
    unsafe {
        let w = host();
        let mut app = App::init(w, Library::open(&dir)?);
        for i in 0..11 {
            app.lib.db.save(0, &format!("样本{i}"), "")?;
        }
        app.lib.db.0.execute_batch("UPDATE notes SET created=created-86400000 WHERE id=1; UPDATE notes SET trash=1 WHERE id=11;")?;
        app.index();
        let ids = |a: &App| a.notes.iter().map(|n| n.id).collect::<BTreeSet<_>>();
        app.act(Act::Go("@rand".into()), false, false);
        for _ in 0..10 {
            let before = ids(&app);
            assert_eq!(before.len(), 5);
            app.act(Act::Shuffle, false, false);
            let after = ids(&app);
            assert_eq!(
                before.union(&after).copied().collect::<BTreeSet<_>>(),
                (1..=10).collect()
            );
            assert!(before.is_disjoint(&after));
        }
        app.act(Act::Go("@all".into()), false, false);
        app.previous_batch.clear();
        app.lib
            .db
            .0
            .execute("UPDATE notes SET trash=1 WHERE id>7", [])?;
        app.act(Act::Go("@rand".into()), false, false);
        let before = ids(&app);
        app.act(Act::Shuffle, false, false);
        assert_eq!(app.notes.len(), 2);
        assert!(before.is_disjoint(&ids(&app)));
        app.act(Act::Shuffle, false, false);
        assert_eq!(ids(&app), before);
        set(app.search, "样本");
        app.search_now();
        assert_eq!(app.total, 7);
        assert_eq!(app.notes.len(), 7);
        app.lib.db.0.execute("UPDATE notes SET trash=1", [])?;
        app.act(Act::Go("@rand".into()), false, false);
        assert!(app.notes.is_empty());
        DestroyWindow(w);
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn sidebar_and_small_walk() -> anyhow::Result<()> {
    let dir = fixture("侧栏");
    unsafe {
        let w = host();
        let mut app = App::init(w, Library::open(&dir)?);
        for i in 0..4 {
            app.lib.db.save(0, &format!("今天{i}"), "")?;
        }
        app.index();
        app.refresh();
        set(app.editor, "#测试 内容");
        let dc = CreateCompatibleDC(null_mut());
        let bmp = CreateBitmap(1180, 780, 1, 32, null());
        let old = SelectObject(dc, bmp);
        let fonts = Fonts::new(96);
        let c = Canvas {
            dc,
            d: 96,
            f: fonts.handles.clone(),
        };
        for collapsed in [false, true] {
            app.draw(&c, 1180, 780);
            assert_eq!(app.collapsed, collapsed);
            assert_eq!(
                app.hits.iter().any(|h| h.4 == Act::Go("@rand".into())),
                !collapsed
            );
            let Hit(x, y, _, _, _) = *app.hits.iter().find(|h| h.4 == Act::Sidebar).unwrap();
            let hit = app.hit(x + 10, y + 10).unwrap();
            assert_eq!(hit, Act::Sidebar);
            app.act(hit, false, false);
            assert_eq!(read(app.editor), "#测试 内容");
        }
        app.act(Act::Go("@rand".into()), false, false);
        app.draw(&c, 1180, 780);
        assert_eq!(app.notes.len(), 4);
        assert!(!app.hits.iter().any(|h| h.4 == Act::Shuffle));
        app.lib.db.save(0, "#工作/会议 记录", "")?;
        app.index();
        app.act(Act::Go("@untagged".into()), false, false);
        app.draw(&c, 1180, 780);
        assert_eq!((app.untagged, app.notes.len()), (4, 4));
        let row = Act::TagRow("工作/会议".into(), false);
        let Hit(x, y, _, _, _) = *app.hits.iter().find(|h| h.4 == row).unwrap();
        assert_eq!(app.hit(x + 30, y + 15), Some(row.clone()));
        app.hover_at(Some(row));
        app.draw(&c, 1180, 780);
        let x = app.left - 28;
        assert_eq!(
            app.hit(x, y + 15),
            Some(Act::TagMenu("工作/会议".into(), false))
        );
        for dy in [9, 15, 21] {
            assert_ne!(GetPixel(dc, x, y + dy), GetPixel(dc, x, y + dy + 3));
        }
        app.menu_tag = ("工作/会议".into(), false);
        app.tag_choice(2);
        app.draw(&c, 1180, 780);
        assert_eq!(read(app.rename), "会议");
        assert_eq!(
            SendMessageW(
                app.rename,
                windows_sys::Win32::UI::Controls::EM_GETSEL,
                0,
                0
            ),
            2 << 16
        );
        set(app.rename, "");
        assert!(!app.finish_rename(true));
        assert!(app.finish_rename(false));
        app.menu_tag = ("工作/会议".into(), false);
        app.tag_choice(2);
        set(app.rename, "周会");
        assert!(app.finish_rename(true));
        assert!(app.tags.contains_key("工作/周会"));
        app.lib
            .db
            .write_draft("new:工作/周会", "#工作/周会\n\n旧草稿\n\n下一段")?;
        app.act(Act::Go("工作/周会".into()), false, false);
        assert_eq!(read(app.editor), "#工作/周会\n旧草稿\n\n下一段");
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        DestroyWindow(w);
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn batch_trash_and_restore() -> anyhow::Result<()> {
    let dir = fixture("批量删除");
    unsafe {
        let w = host();
        let mut app = App::init(w, Library::open(&dir)?);
        for i in 0..25 {
            app.lib.db.save(0, &format!("#测试 样本{i}"), "")?;
        }
        app.lib.db.save(0, "保留", "")?;
        app.index();
        app.act(Act::Go("@rand".into()), false, false);
        app.act(Act::Batch, false, false);
        assert_eq!(app.sel.as_ref().unwrap().len(), 5);
        app.act(Act::Go("测试".into()), false, false);
        assert_eq!(app.notes.len(), 20);
        app.act(Act::Batch, false, false);
        assert_eq!(app.sel.as_ref().unwrap().len(), 25);
        app.act(Act::Select(1), false, false);
        assert!(app
            .lib
            .db
            .trash_selected(&BTreeSet::from([1, 999]))
            .is_err());
        assert_eq!(app.lib.db.stats()?.count, 26);
        app.delete_selected();
        assert!(app.sel.is_none());
        assert_eq!(app.count, 2);
        assert_eq!(app.notes[0].id, 1);
        drop(app);
        DestroyWindow(w);

        let w = host();
        let mut app = App::init(w, Library::open(&dir)?);
        app.act(Act::Go("@trash".into()), false, false);
        assert_eq!(app.lib.db.matches(&app.query())?, 24);
        app.act(Act::Restore(2), false, false);
        app.act(Act::Go("测试".into()), false, false);
        let rows = app.selected()?;
        assert_eq!(rows.len(), 2);
        let exported = app.lib.db.export(&dir, &rows)?;
        let text = std::fs::read_to_string(exported)?;
        assert!(text.contains("样本0") && text.contains("样本1"));
        drop(app);
        DestroyWindow(w);
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
#[test]
fn reading_selection() -> anyhow::Result<()> {
    let dir = fixture("正文选区");
    unsafe {
        let win = host();
        let mut app = App::init(win, Library::open(&dir)?);
        set(app.editor, "前缀**加粗**测试 #标签\n第二行");
        app.save();
        let dc = CreateCompatibleDC(null_mut());
        let d = app.fonts.dpi;
        let bmp = CreateBitmap(px(1180, d), px(780, d), 1, 32, null());
        let old = SelectObject(dc, bmp);
        let c = Canvas {
            dc,
            d,
            f: app.fonts.handles.clone(),
        };
        app.draw(&c, 1180, 780);
        let Hit(x, y, _, _, _) = *app
            .hits
            .iter()
            .find(|h| matches!(h.4, Act::Edit(_)))
            .unwrap();
        let left = x + 16;
        let first = y + 58;
        app.start_selection(left + c.width("前缀", 0), first);
        assert!(app.drag_selection(left + c.width("第二", 0), first + 33, true));
        assert_eq!(app.selected_text(), Some("加粗测试 #标签\r\n第二"));
        app.start_selection(left + c.width("第二", 0), first + 33);
        app.drag_selection(left, first, true);
        assert_eq!(app.selected_text(), Some("前缀加粗测试 #标签\r\n第二"));
        app.clear_selection();
        assert_eq!(app.selected_text(), None);
        let id = app.notes[0].id;
        let body = &app.notes[0].body;
        let card = &app.cards[&id];
        assert_eq!(card.edit_end(body, first), body.find('\n'));
        assert_eq!(card.edit_end(body, first + 33), Some(body.len()));
        app.edit_note(id, Some(first + 33));
        let pos = SendMessageW(app.editor, windows_sys::Win32::UI::Controls::EM_GETSEL, 0, 0);
        assert_eq!(pos & 65535, read(app.editor).encode_utf16().count() as isize);
        assert_eq!(pos >> 16, pos & 65535);
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        drop(app);
        DestroyWindow(win);
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn clicked_row_end() {
    let body = "#标签\n\n😀一二三四\n下一行";
    let text = backend::editor_text(body);
    let mut card = selection::CardText::default();
    card.row(0, body.find('😀').unwrap());
    card.row(0, body.find('一').unwrap());
    card.row(24, body.find('三').unwrap());
    card.row(57, body.find('下').unwrap());
    for (y, prefix) in [(12, "#标签\n😀一二"), (36, "#标签\n😀一二三四"), (69, text.as_ref())] {
        let end = card.edit_end(body, y).unwrap();
        assert_eq!(backend::edit_position(body, end, &text), prefix.encode_utf16().count());
    }
    assert_eq!(backend::edit_position("a\nb", 1, "abc\nb"), 3);
}

#[test]
fn legacy_tag_spacing() {
    use backend::editor_text;
    assert_eq!(editor_text("#A/子\n\n正文\n\n段落"), "#A/子\n正文\n\n段落");
    for s in [
        "# 标题\n\n段落",
        "正文\n\n段落",
        "#A\n\n\n空行",
        "#A #B\n\n正文",
        "#A\n正文",
    ] {
        assert_eq!(editor_text(s), s);
    }
}

#[test]
fn first_line_layout() {
    for (body, header) in [
        ("#科研/问题 #读书\n正文", true),
        ("#标签\n正文 #末尾", true),
        ("#标签 混排\n正文", false),
        ("正文 #标签\n正文", false),
        ("正文\n#标签", false),
        ("# 标题\n正文", false),
        ("#单独", false),
        ("~~~\n#代码\n~~~", false),
    ] {
        let mut n = Note::default();
        n.parse(body.into());
        assert_eq!(n.header_end().is_some(), header, "{body}");
        assert_eq!(n.body, body);
    }
}

#[test]
fn batch_tagging() -> anyhow::Result<()> {
    let dir = fixture("批量添加");
    unsafe {
        let w = host();
        let mut app = App::init(w, Library::open(&dir)?);
        let db = &mut app.lib.db;
        let image = db.store_image(&[1, 2, 3])?;
        let original = format!("#分类/甲\n**原文** ![图片](slip:{image})");
        db.save(0, &original, "")?;
        db.save(0, "第二条", "")?;
        db.save(0, "~~~\n#未闭合", "")?;
        db.write_draft("edit:1", "草稿")?;
        let before: i64 =
            db.0.query_row("SELECT created FROM notes WHERE id=1", [], |r| r.get(0))?;
        assert!(db.add_tags(&BTreeSet::from([1, 3]), "#回滚").is_err());
        assert_eq!(db.draft("edit:1")?.as_deref(), Some("草稿"));
        assert!(db.add_tags(&BTreeSet::from([1]), "错误//标签").is_err());
        app.index();
        app.act(Act::Go("@untagged".into()), false, false);
        app.sel = Some(BTreeSet::from([2]));
        app.tag_action(Act::AddTags);
        app.tag_action(Act::CancelTags);
        assert_eq!(app.untagged, 2);
        app.tag_action(Act::AddTags);
        app.tag_action(Act::PickTag("分类/甲".into()));
        app.tag_action(Act::ApplyTags);
        assert_eq!(app.untagged, 1);
        assert_eq!(app.notes[0].id, 3);
        app.act(Act::Go("分类".into()), false, false);
        app.act(Act::Batch, false, false);
        app.tag_action(Act::AddTags);
        set(app.rename, "#分类/甲 #新/签 新/签");
        app.tag_action(Act::ApplyTags);
        assert_eq!(app.tags["新/签"], 2);
        assert_eq!(
            app.lib.db.draft("edit:1")?.unwrap(),
            "草稿\n#分类/甲 #新/签"
        );
        app.act(Act::Heat, false, false);
        drop(app);
        DestroyWindow(w);
        let w = host();
        let mut app = App::init(w, Library::open(&dir)?);
        assert!(app.heat_hidden);
        app.act(Act::Go("新/签".into()), false, false);
        app.toggle(1, true);
        assert_eq!(app.selected()?.len(), 1);
        app.act(Act::Go("@trash".into()), false, false);
        app.act(Act::Restore(1), false, false);
        app.act(Act::Go("新/签".into()), false, false);
        let rows = app.selected()?;
        let first = rows.iter().find(|n| n.id == 1).unwrap();
        assert_eq!(first.time, before);
        assert_eq!(first.body, format!("{original}\n#新/签"));
        let path = app.lib.db.export(&dir, &rows)?;
        let text = std::fs::read_to_string(path)?;
        assert!(text.contains("**原文**") && text.contains("#新/签"));
        drop(app);
        DestroyWindow(w);
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
