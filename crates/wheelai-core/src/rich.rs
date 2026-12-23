//! Formatted text: what an app's own Copy gives, as a small tree the AI can be shown and an edit
//! can be rebuilt from.
//!
//! The AI sees only the words and a few plain tags (`<ol>`, `<li>`, `<b>`, `<a id="1">`). Link
//! addresses, mentions, pictures, fonts and colours stay here, by number. Its answer is untrusted:
//! only those tags are read back (`rich/answer.rs`), each link and mention must return once, and
//! the HTML is written from this tree, never copied from the answer.
mod answer;
mod read;

pub use read::linked;

use std::fmt::Write;

/// What to put in place of a selection: the words, and the same with its formatting.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edit {
    pub text: String,
    pub html: Option<String>,
    /// The words as the field will read them, when its app reads a table as one [`OBJECT`].
    pub read: Option<String>,
}
/// What apps give in place of something that isn't text: a picture, or in Notes a table.
pub const OBJECT: char = '\u{fffc}';
impl Edit {
    /// The words the field should read once the edit is in.
    pub fn reads(&self) -> &str {
        self.read.as_deref().unwrap_or(&self.text)
    }
}
impl From<&str> for Edit {
    fn from(text: &str) -> Self {
        Self {
            text: text.into(),
            html: None,
            read: None,
        }
    }
}

/// An element as the app wrote it.
#[derive(Clone, Debug, PartialEq)]
struct Raw {
    name: String,
    attrs: Vec<(String, String)>,
    /// The emphasis it brings, from its name, its style or the style sheet.
    marks: Vec<Mark>,
}
impl Raw {
    fn plain(name: &str) -> Self {
        Self {
            name: name.into(),
            attrs: vec![],
            marks: MARKS.iter().copied().filter(|m| *m == name).collect(),
        }
    }
}
/// Emphasis the AI may move around, in the order its tags nest.
type Mark = &'static str;
const MARKS: [Mark; 8] = ["b", "i", "u", "s", "code", "mark", "sub", "sup"];
/// A stretch of text in one style, or something kept whole.
#[derive(Clone, Debug, PartialEq)]
struct Run {
    text: String,
    marks: Vec<Mark>,
    /// The link it's part of, by its number.
    link: Option<usize>,
    /// The number of its colour, size or font, when that differs from the text around it.
    style: Option<usize>,
    /// The elements around it, outermost first, as indexes into [`Rich::raws`].
    chain: Vec<usize>,
    /// A mention, picture or anything else kept whole, by its number.
    kept: Option<usize>,
}
impl Run {
    fn is_break(&self) -> bool {
        self.kept.is_none() && self.text == "\n"
    }
}
#[derive(Clone, Debug, PartialEq)]
enum Block {
    /// A line or paragraph: `p`, `h1` to `h6`, `pre`, or bare text.
    Para {
        tag: &'static str,
        raw: Option<usize>,
        /// HTML kept as it was at the start, such as the number Word writes before an item.
        lead: String,
        runs: Vec<Run>,
    },
    /// `ul`, `ol`, `li`, `blockquote`, `table`, `tr` or `td`.
    Group {
        tag: &'static str,
        raw: Option<usize>,
        lead: String,
        kids: Vec<Block>,
    },
}
impl Block {
    fn tag(&self) -> &'static str {
        match self {
            Block::Para { tag, .. } | Block::Group { tag, .. } => tag,
        }
    }
    fn is_empty(&self) -> bool {
        matches!(self, Block::Para { runs, lead, .. } if lead.is_empty()
            && runs.iter().all(|r| r.kept.is_none() && r.text.trim().is_empty()))
    }
}
/// Every block in `blocks`, at any depth.
fn walk<'a>(blocks: &'a [Block], f: &mut impl FnMut(&'a Block)) {
    for b in blocks {
        f(b);
        if let Block::Group { kids, .. } = b {
            walk(kids, f)
        }
    }
}
fn runs(blocks: &[Block]) -> Vec<&Run> {
    let mut out = vec![];
    walk(blocks, &mut |b| {
        if let Block::Para { runs, .. } = b {
            out.extend(runs)
        }
    });
    out
}
fn count(blocks: &[Block], tag: &str) -> usize {
    let mut n = 0;
    walk(blocks, &mut |b| n += usize::from(b.tag() == tag));
    n
}

/// A formatted selection.
#[derive(Clone, Debug)]
pub struct Rich {
    raws: Vec<Raw>,
    /// The HTML of each mention, picture and so on, by number.
    kept: Vec<(usize, String)>,
    /// The app's style sheet, which its class names refer to.
    sheet: String,
    /// Elements around the whole selection.
    wraps: Vec<usize>,
    blocks: Vec<Block>,
    text: String,
    marked: String,
    /// The app reads each table as one [`OBJECT`].
    apart: bool,
}
impl Rich {
    /// Reads an app's HTML. `None` when it holds no formatting worth keeping, or can't be read.
    pub fn read(html: &str) -> Option<Self> {
        read::read(html)
    }
    /// Reads the HTML an app copied for a selection reading `words`. `None` also when the copy is
    /// of something else, as when an app copies the whole line.
    pub fn of(html: &str, words: &str) -> Option<Self> {
        let own = crate::same::untailed(words);
        let alike = |text: &str| crate::alike(text, words) || crate::alike(text, own);
        let mut rich = Self::read(html)?;
        let objects = words.matches(OBJECT).count();
        let tables = rich.blocks.iter().filter(|b| b.tag() == "table").count();
        if objects > 0 && objects == tables && alike(&text(&rich.blocks, true)) {
            rich.apart = true;
            return Some(rich);
        }
        // An object the copy hasn't got would be lost.
        (alike(rich.text()) && objects <= rich.kept.len()).then_some(rich)
    }
    /// Leaves out an empty line at the end, which editors copy when a selection reaches the start
    /// of the next line, as a triple click does, and would add when it's pasted back.
    pub fn trim(&mut self) -> bool {
        let extra = self.blocks.len() > 1 && self.blocks.last().is_some_and(Block::is_empty);
        if extra {
            self.blocks.pop();
            self.text = text(&self.blocks, false);
            self.marked = marked(&self.blocks);
        }
        extra
    }
    /// Whether it starts or ends in a table. Unless that's the whole field, the selection stops
    /// inside a cell, and pasting there puts a table in the cell instead of replacing anything.
    pub fn cuts_table(&self) -> bool {
        let mut seen = self.blocks.iter().filter(|b| !b.is_empty());
        let first = seen.next();
        [first, seen.next_back().or(first)]
            .into_iter()
            .flatten()
            .any(|b| b.tag() == "table")
    }
    /// Whether it's one list item's words and nothing more, so they can change without its list.
    pub fn one_item(&self) -> bool {
        let runs = runs(&self.blocks);
        count(&self.blocks, "li") == 1
            && !self.text.contains('\n')
            && runs.iter().all(|r| {
                r.marks.is_empty() && r.link.is_none() && r.style.is_none() && r.kept.is_none()
            })
    }
    /// The selection as it was.
    pub fn original(&self) -> Edit {
        Edit {
            text: self.text.clone(),
            html: Some(self.html(&self.blocks)),
            read: self.apart.then(|| text(&self.blocks, true)),
        }
    }
    /// The words, with a list's numbers written out.
    pub fn text(&self) -> &str {
        &self.text
    }
    /// The words with their formatting as plain tags, for the AI.
    pub fn marked(&self) -> &str {
        &self.marked
    }
    /// The edit an AI's answer to [`Rich::marked`] makes. `Err` when the answer damaged the
    /// formatting; the flag says whether only some emphasis went missing.
    pub fn fill(&self, answer: &str) -> Result<(Edit, bool), &'static str> {
        let (blocks, faded) = answer::build(self, answer)?;
        Ok((
            Edit {
                text: text(&blocks, false),
                html: Some(self.html(&blocks)),
                read: self.apart.then(|| text(&blocks, true)),
            },
            faded,
        ))
    }
    /// The words of an answer whose tags can't be used, a line per paragraph or item.
    pub fn words(&self, answer: &str) -> String {
        answer::words(answer)
    }
    fn html(&self, blocks: &[Block]) -> String {
        let mut out = String::from("<html><head><meta charset=\"utf-8\">");
        if !self.sheet.is_empty() {
            let _ = write!(out, "<style>{}</style>", self.sheet);
        }
        out.push_str("</head><body>");
        for w in &self.wraps {
            open(&mut out, &self.raws[*w])
        }
        self.write(&mut out, blocks);
        for w in self.wraps.iter().rev() {
            close(&mut out, &self.raws[*w])
        }
        out.push_str("</body></html>");
        out
    }
    fn write(&self, out: &mut String, blocks: &[Block]) {
        for b in blocks {
            let (Block::Para { tag, raw, lead, .. } | Block::Group { tag, raw, lead, .. }) = b;
            let plain = Raw::plain(tag);
            let raw = match raw {
                Some(r) => Some(&self.raws[*r]),
                None => (!tag.is_empty()).then_some(&plain),
            };
            if let Some(r) = raw {
                open(out, r)
            }
            out.push_str(lead);
            match b {
                Block::Group { kids, .. } => self.write(out, kids),
                Block::Para { runs, tag, .. } => {
                    self.write_runs(out, runs, *tag == "pre");
                    // An empty paragraph shows as a blank line only with something in it.
                    if runs.is_empty() && lead.is_empty() {
                        out.push_str("<br>")
                    }
                }
            }
            if let Some(r) = raw {
                close(out, r)
            }
        }
    }
    fn write_runs(&self, out: &mut String, runs: &[Run], pre: bool) {
        // Runs sharing their outer elements stay inside one copy of them, so a link that is
        // partly bold is still one link.
        let mut at: Vec<Raw> = vec![];
        for r in runs {
            let mut want: Vec<Raw> = r.chain.iter().map(|c| self.raws[*c].clone()).collect();
            for m in &r.marks {
                if !want.iter().any(|w| w.marks.contains(m)) {
                    want.push(Raw::plain(m))
                }
            }
            let same = at.iter().zip(&want).take_while(|(a, b)| a == b).count();
            for gone in at.drain(same..).rev() {
                close(out, &gone)
            }
            for new in &want[same..] {
                open(out, new)
            }
            at = want;
            match r.kept {
                Some(id) => {
                    if let Some((_, html)) = self.kept.iter().find(|k| k.0 == id) {
                        out.push_str(html)
                    }
                }
                None if r.is_break() && !pre => out.push_str("<br>"),
                None => escape_spaces(out, &r.text, pre),
            }
        }
        for gone in at.iter().rev() {
            close(out, gone)
        }
    }
}

fn escape(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
}
/// As [`escape`], keeping the second of two spaces, which HTML would drop.
fn escape_spaces(out: &mut String, text: &str, pre: bool) {
    if pre || !text.contains("  ") {
        return escape(out, text);
    }
    let mut spaced = false;
    for part in text.split_inclusive(' ') {
        let word = part.strip_suffix(' ');
        if word == Some("") && spaced {
            out.push_str("&nbsp;")
        } else {
            escape(out, part)
        }
        spaced = word.is_some()
    }
}
fn open(out: &mut String, raw: &Raw) {
    let _ = write!(out, "<{}", raw.name);
    for (k, v) in &raw.attrs {
        let _ = write!(out, " {k}=\"");
        let mut value = String::new();
        escape(&mut value, v);
        out.push_str(&value.replace('"', "&quot;"));
        out.push('"')
    }
    out.push('>')
}
fn close(out: &mut String, raw: &Raw) {
    let _ = write!(out, "</{}>", raw.name);
}

/// The words of `blocks` as plain text: a line per paragraph, and numbers and dashes for lists.
/// With `apart`, a table is one [`OBJECT`].
fn text(blocks: &[Block], apart: bool) -> String {
    let mut out = String::new();
    lines(&mut out, blocks, 0, apart);
    out.trim_end_matches('\n').to_string()
}
fn lines(out: &mut String, blocks: &[Block], depth: usize, apart: bool) {
    for b in blocks {
        match b {
            Block::Group { tag: "table", .. } if apart => {
                out.push(OBJECT);
                out.push('\n')
            }
            Block::Para { runs, .. } => {
                for r in runs {
                    out.push_str(&r.text)
                }
                out.push('\n')
            }
            Block::Group { tag, kids, .. } if matches!(*tag, "ul" | "ol") => {
                let mut n = 0;
                for k in kids {
                    if k.tag() != "li" {
                        lines(out, std::slice::from_ref(k), depth + 1, apart);
                        continue;
                    }
                    n += 1;
                    out.push_str(&"  ".repeat(depth));
                    if *tag == "ol" {
                        let _ = write!(out, "{n}. ");
                    } else {
                        out.push_str("- ")
                    }
                    lines(out, std::slice::from_ref(k), depth + 1, apart)
                }
            }
            Block::Group {
                tag: "tr", kids, ..
            } => {
                for (i, k) in kids.iter().enumerate() {
                    if i > 0 {
                        out.push('\t')
                    }
                    out.push_str(&text(std::slice::from_ref(k), apart))
                }
                out.push('\n')
            }
            Block::Group { kids, .. } => lines(out, kids, depth, apart),
        }
    }
}

/// The words of `blocks` with their formatting as plain tags.
fn marked(blocks: &[Block]) -> String {
    let mut out = String::new();
    // One paragraph is shown as its words alone.
    if let [
        Block::Para {
            tag: "p" | "",
            runs,
            ..
        },
    ] = blocks
    {
        mark_runs(&mut out, runs, false);
    } else {
        mark(&mut out, blocks, true);
    }
    out
}
fn mark(out: &mut String, blocks: &[Block], top: bool) {
    let paras = blocks
        .iter()
        .filter(|b| matches!(b, Block::Para { tag: "p" | "", .. }))
        .count();
    for b in blocks {
        let tag = match b.tag() {
            // A list item's or cell's only paragraph goes without its tag.
            "p" | "" if paras == 1 && !top => "",
            "" => "p",
            t => t,
        };
        if !tag.is_empty() {
            let _ = write!(out, "<{tag}>");
        }
        match b {
            Block::Para { runs, .. } => mark_runs(out, runs, tag == "pre"),
            Block::Group { kids, .. } => mark(out, kids, false),
        }
        if !tag.is_empty() {
            let _ = write!(out, "</{tag}>");
        }
        if top {
            out.push('\n')
        }
    }
    if top {
        out.truncate(out.trim_end().len())
    }
}
fn mark_runs(out: &mut String, runs: &[Run], pre: bool) {
    let tags = |r: &Run| -> Vec<String> {
        let link = r.link.map(|n| format!("a id=\"{n}\""));
        let style = r.style.map(|n| format!("span id=\"{n}\""));
        link.into_iter()
            .chain(style)
            .chain(r.marks.iter().map(|m| m.to_string()))
            .collect()
    };
    let end = |out: &mut String, tag: &str| {
        let _ = write!(out, "</{}>", tag.split(' ').next().unwrap_or(tag));
    };
    let mut at: Vec<String> = vec![];
    for r in runs {
        let want = tags(r);
        let same = at.iter().zip(&want).take_while(|(a, b)| a == b).count();
        for gone in at.drain(same..).rev() {
            end(out, &gone)
        }
        for new in &want[same..] {
            let _ = write!(out, "<{new}>");
        }
        at = want;
        match r.kept {
            Some(n) if r.text.is_empty() => {
                let _ = write!(out, "<x id=\"{n}\"/>");
            }
            Some(n) => {
                let _ = write!(out, "<x id=\"{n}\">");
                escape(out, &r.text);
                out.push_str("</x>")
            }
            None if r.is_break() && !pre => out.push_str("<br/>"),
            None => escape(out, &r.text),
        }
    }
    for gone in at.iter().rev() {
        end(out, gone)
    }
}

#[cfg(test)]
#[path = "rich/tests.rs"]
mod tests;
