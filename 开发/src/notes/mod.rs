use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::collections::BTreeSet;
pub fn markdown(s: &str) -> Parser<'_> {
    Parser::new_ext(s, Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS)
}
pub fn word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '/')
}
pub fn chunks(s: &str) -> Vec<(&str, bool)> {
    let mut out = vec![];
    let mut last = 0;
    for (i, _) in s.match_indices('#') {
        if i > 0 && !s[..i].ends_with(|c: char| c.is_whitespace() || "（(，。、！？".contains(c))
        {
            continue;
        }
        let end = i + 1 + s[i + 1..].find(|c| !word(c)).unwrap_or(s.len() - i - 1);
        let t = &s[i + 1..end];
        if t.split('/').any(str::is_empty) {
            continue;
        }
        if i > last {
            out.push((&s[last..i], false))
        }
        out.push((&s[i..end], true));
        last = end;
    }
    if last < s.len() {
        out.push((&s[last..], false))
    }
    out
}
pub fn tags(s: &str) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    visit_tags(s, |mut tag, _| loop {
        all.insert(tag.to_string());
        if let Some((p, _)) = tag.rsplit_once('/') {
            tag = p
        } else {
            break;
        }
    });
    all
}

fn visit_tags(s: &str, mut visit: impl FnMut(&str, usize)) {
    let mut skip = 0;
    for (ev, range) in markdown(s).into_offset_iter() {
        match ev {
            Event::Start(Tag::CodeBlock(_) | Tag::Link { .. } | Tag::Image { .. }) => skip += 1,
            Event::End(TagEnd::CodeBlock | TagEnd::Link | TagEnd::Image) => skip -= 1,
            Event::Text(text) if skip == 0 => {
                let mut pos = range.start;
                for (t, is_tag) in chunks(&text) {
                    if is_tag {
                        let tag = &t[1..];
                        visit(tag, pos);
                    }
                    pos += t.len();
                }
            }
            _ => {}
        }
    }
}

pub fn change_path(path: &str, old: &str, new: Option<&str>) -> Option<String> {
    if path == old {
        return new.map(str::to_owned);
    }
    if let Some(child) = path.strip_prefix(old).and_then(|s| s.strip_prefix('/')) {
        let parent = new.or_else(|| old.rsplit_once('/').map(|p| p.0));
        return Some(parent.map_or_else(|| child.into(), |p| format!("{p}/{child}")));
    }
    Some(path.to_owned())
}

// Replace only source spans reported by the Markdown parser. Keep all other bytes intact.
pub fn change_body(body: &str, old: &str, new: Option<&str>) -> anyhow::Result<String> {
    let mut result = String::new();
    let mut start = 0;
    let mut valid = true;
    visit_tags(body, |tag, pos| {
        let replacement = change_path(tag, old, new);
        if replacement.as_deref() == Some(tag) {
            return;
        }
        let end = pos + 1 + tag.len();
        if pos < start || body.get(pos..end).and_then(|t| t.strip_prefix('#')) != Some(tag) {
            valid = false;
            return;
        }
        result.push_str(&body[start..pos]);
        if let Some(t) = replacement {
            result.push('#');
            result.push_str(&t);
        }
        start = end;
    });
    anyhow::ensure!(valid, "无法安全定位标签，未修改笔记");
    result.push_str(&body[start..]);
    Ok(result)
}
#[derive(Clone, Default, Debug)]
pub struct Note {
    pub id: i64,
    pub body: String,
    pub time: i64,
    pub pin: bool,
}
#[derive(Default, Clone, PartialEq)]
pub enum View {
    #[default]
    All,
    Untagged,
    Tag(String),
    Day(String),
    Random(i64),
    Trash,
}
impl View {
    pub fn title(&self) -> String {
        match self {
            Self::Untagged => "无标签".into(),
            Self::All => "全部笔记".into(),
            Self::Tag(t) => t.replace('/', "  /  "),
            Self::Day(d) => d.clone(),
            Self::Random(_) => "随机漫步".into(),
            Self::Trash => "回收站".into(),
        }
    }
    pub fn tag(&self) -> &str {
        if let Self::Tag(t) = self {
            t
        } else {
            ""
        }
    }
    pub fn initial(&self) -> String {
        if self.tag().is_empty() {
            String::new()
        } else {
            format!("#{}\n\n", self.tag())
        }
    }
}
#[derive(Default, Clone)]
pub struct Query {
    pub view: View,
    pub search: String,
    pub since: i64,
    pub photos: bool,
    pub oldest: bool,
}
#[test]
fn tag_rules() {
    let t = tags("# 标题\n\n#中国/读书 #中国/读书 `#ignore`\n\n```\n#skip\n```");
    assert_eq!(t.into_iter().collect::<Vec<_>>(), ["中国", "中国/读书"]);
}

#[test]
fn rewrite_only_markdown_tags() -> anyhow::Result<()> {
    let extra = "。#甲乙 （#甲/乙/丙） [#甲](url) ![#甲](slip:1) `#甲`\n\n~~~\n#甲\n~~~";
    let body = format!("中文 **#甲** #甲{extra}");
    assert_eq!(
        change_body(&body, "甲", Some("新"))?,
        format!("中文 **#新** #新{}", extra.replacen("#甲/乙", "#新/乙", 1))
    );
    assert_eq!(
        change_body(&body, "甲/乙", None)?,
        body.replace("#甲/乙", "#甲")
    );
    Ok(())
}
