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
    let mut skip = false;
    for ev in markdown(s) {
        match ev {
            Event::Start(Tag::CodeBlock(_) | Tag::Link { .. } | Tag::Image { .. }) => skip = true,
            Event::End(TagEnd::CodeBlock | TagEnd::Link | TagEnd::Image) => skip = false,
            Event::Text(text) if !skip => {
                for (t, is_tag) in chunks(&text) {
                    if is_tag {
                        let mut tag = &t[1..];
                        loop {
                            all.insert(tag.to_string());
                            if let Some((p, _)) = tag.rsplit_once('/') {
                                tag = p
                            } else {
                                break;
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    all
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
    Tag(String),
    Day(String),
    Daily,
    Random(i64),
    Trash,
}
impl View {
    pub fn title(&self) -> String {
        match self {
            Self::All => "全部笔记".into(),
            Self::Tag(t) => t.replace('/', "  /  "),
            Self::Day(d) => d.clone(),
            Self::Daily => "每日回顾".into(),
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
