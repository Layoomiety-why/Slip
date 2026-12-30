use chrono::NaiveDate;
use pulldown_cmark::{Event, Tag, TagEnd};

#[derive(Default, Clone, Debug)]
pub enum Piece {
    #[default]
    Break,
    Text(String, i32),
    Tag(String),
    Img(String),
}
#[derive(Clone, Default)]
pub struct Note {
    pub id: usize,
    pub body: String,
    pub date: NaiveDate,
    pub time: String,
    pub pinned: bool,
    pub trash: bool,

    pub parts: Vec<Piece>,
}
impl Note {
    pub fn parse(&mut self, body: String) {
        self.body = body;
        self.parts.clear();

        let mut code = false;
        let mut img = false;
        let mut style = 0;
        let mut list = vec![];
        for ev in crate::notes::markdown(&self.body) {
            match ev {
                Event::Start(Tag::Image { dest_url, .. }) => {
                    img = true;
                    if let Some(s) = dest_url.strip_prefix("slip:") {
                        self.parts.push(Piece::Img(s.to_string()))
                    }
                }
                Event::End(TagEnd::Image) => img = false,
                _ if img => {}
                Event::Start(Tag::Heading { level, .. }) => {
                    style = match level {
                        pulldown_cmark::HeadingLevel::H1 => 2,
                        pulldown_cmark::HeadingLevel::H2 => 7,
                        _ => 8,
                    }
                }
                Event::Start(Tag::Emphasis) => style = 5,
                Event::Start(Tag::Strikethrough) => style = 6,
                Event::End(TagEnd::Emphasis | TagEnd::Strikethrough) => style = 0,
                Event::Start(Tag::Strong) => style = 1,
                Event::Start(Tag::Link { .. }) => style = 4,
                Event::End(TagEnd::Strong | TagEnd::Link) => style = 0,
                Event::Start(Tag::CodeBlock(_)) => code = true,
                Event::End(TagEnd::CodeBlock) => {
                    code = false;
                    self.parts.push(Piece::Break)
                }
                Event::Start(Tag::List(n)) => list.push(n),
                Event::End(TagEnd::List(_)) => {
                    list.pop();
                }
                Event::Start(Tag::Item) => self.parts.push(Piece::Text(
                    if let Some(Some(n)) = list.last_mut() {
                        *n += 1;
                        format!("{}.  ", *n - 1)
                    } else {
                        "•  ".into()
                    },
                    0,
                )),
                Event::Start(Tag::BlockQuote(_)) => self.parts.push(Piece::Text("│  ".into(), 4)),
                Event::TaskListMarker(x) => self
                    .parts
                    .push(Piece::Text(if x { "[x] " } else { "[ ] " }.into(), 0)),
                Event::End(TagEnd::Heading(_) | TagEnd::Paragraph | TagEnd::Item)
                | Event::HardBreak
                | Event::SoftBreak => {
                    style = 0;
                    self.parts.push(Piece::Break)
                }
                Event::Code(t) => self.parts.push(Piece::Text(t.to_string(), 3)),
                Event::Text(t) if code => {
                    for line in t.lines() {
                        self.parts.push(Piece::Text(line.into(), 3));
                        self.parts.push(Piece::Break)
                    }
                }
                Event::Text(t) if style == 4 => {
                    self.parts.push(Piece::Text(t.into_string(), style))
                }
                Event::Text(t) => {
                    for (text, tag) in crate::notes::chunks(&t) {
                        self.parts.push(if tag {
                            Piece::Tag(text[1..].into())
                        } else {
                            Piece::Text(text.into(), style)
                        });
                    }
                }
                _ => {}
            }
        }
    }
    pub fn has_img(&self) -> bool {
        self.parts.iter().any(|x| matches!(x, Piece::Img(_)))
    }
}
