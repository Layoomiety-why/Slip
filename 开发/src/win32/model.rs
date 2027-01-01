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
    // Markdown byte offset for each rendered piece.
    pub starts: Vec<usize>,
}
impl Note {
    // Only promote an entire line of plain tags, never Markdown or an inline tag.
    pub fn header_end(&self) -> Option<usize> {
        let (line, rest) = self.body.split_once('\n')?;
        if rest.trim().is_empty()
            || !line.starts_with('#')
            || !crate::notes::chunks(line)
                .iter()
                .all(|(s, tag)| *tag || s.trim().is_empty())
        {
            return None;
        }
        let end = self.parts.iter().position(|p| matches!(p, Piece::Break))?;
        let mut seen = false;
        for part in &self.parts[..end] {
            match part {
                Piece::Tag(_) => seen = true,
                Piece::Text(t, _) if t.trim().is_empty() => {}
                _ => return None,
            }
        }
        seen.then_some(end)
    }
    pub fn parse(&mut self, body: String) {
        self.body = body;
        self.parts.clear();
        self.starts.clear();

        let mut code = false;
        let mut img = false;
        let mut style = 0;
        let mut list = vec![];
        for (ev, span) in crate::notes::markdown(&self.body).into_offset_iter() {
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
                    let mut pos = span.start;
                    for line in t.lines() {
                        self.starts.extend([pos, pos + line.len()]);
                        pos += line.len() + 1;
                        self.parts.push(Piece::Text(line.into(), 3));
                        self.parts.push(Piece::Break)
                    }
                }
                Event::Text(t) if style == 4 => {
                    self.parts.push(Piece::Text(t.into_string(), style))
                }
                Event::Text(t) => {
                    let mut pos = span.start;
                    for (text, tag) in crate::notes::chunks(&t) {
                        self.starts.push(pos);
                        pos += text.len();
                        self.parts.push(if tag {
                            Piece::Tag(text[1..].into())
                        } else {
                            Piece::Text(text.into(), style)
                        });
                    }
                }
                _ => {}
            }
            self.starts.resize(self.parts.len(), span.start);
        }
    }
    pub fn has_img(&self) -> bool {
        self.parts.iter().any(|x| matches!(x, Piece::Img(_)))
    }
}
