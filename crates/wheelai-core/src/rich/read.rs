//! Reading the HTML an app puts on the clipboard. Browsers, Office, Google Docs and Cocoa each
//! write it their own way; what comes out is the same small tree.
use super::{Block, MARKS, Mark, Raw, Rich, Run, close, count, marked, open, runs, text};
use html5ever::{parse_document, tendril::TendrilSink};
use markup5ever_rcdom::{Handle, NodeData, RcDom};

/// The most HTML read, and the most text with tags sent to an AI.
const HTML_MAX: usize = 4 << 20;
const MARKED_MAX: usize = 24_000;
const DEPTH_MAX: usize = 120;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Skip,
    Break,
    /// Kept whole: a mention, a picture, a widget.
    Kept,
    Para(&'static str),
    Group(&'static str),
    /// A `div` and the like: a paragraph, or a box around some.
    Box,
    /// Sections of a table, whose rows count as the table's own.
    Section,
    Inline,
}
fn name(h: &Handle) -> Option<String> {
    match &h.data {
        NodeData::Element { name, .. } => Some(name.local.to_string()),
        _ => None,
    }
}
fn attrs(h: &Handle) -> Vec<(String, String)> {
    let NodeData::Element { attrs, .. } = &h.data else {
        return vec![];
    };
    attrs
        .borrow()
        .iter()
        .map(|a| (a.name.local.to_string(), a.value.to_string()))
        // Nothing that runs comes back out, though a copy never holds any.
        .filter(|(k, v)| {
            let safe = k.chars().all(|c| c.is_alphanumeric() || "-_:.".contains(c));
            safe && !k.starts_with("on")
                && k != "srcdoc"
                && !v.trim_start().to_lowercase().starts_with("javascript:")
        })
        .collect()
}
fn attr(h: &Handle, key: &str) -> String {
    attrs(h)
        .into_iter()
        .find(|a| a.0 == key)
        .map(|a| a.1)
        .unwrap_or_default()
}
/// Whether `html` has any links.
pub fn linked(html: &str) -> bool {
    fn any(h: &Handle) -> bool {
        name(h).as_deref() == Some("a") && !attr(h, "href").is_empty()
            || h.children.borrow().iter().any(any)
    }
    any(&parse_document(RcDom::default(), Default::default())
        .one(html)
        .document)
}
/// Something an app draws as one piece, which a rewrite must not reach into.
fn is_piece(h: &Handle, name: &str) -> bool {
    if name == "at" || name == "readonly" || name.contains("mention") {
        return true;
    }
    attrs(h).iter().any(|(k, v)| {
        let v = v.to_lowercase();
        match k.as_str() {
            "contenteditable" => v == "false",
            "class" | "itemtype" | "data-type" | "data-itemtype" => v.contains("mention"),
            _ => k.starts_with("data-mention"),
        }
    })
}
fn kind(h: &Handle) -> Kind {
    let Some(name) = name(h) else {
        return Kind::Skip;
    };
    if is_piece(h, &name) {
        return Kind::Kept;
    }
    match name.as_str() {
        "script" | "style" | "meta" | "title" | "link" | "head" | "template" | "noscript"
        | "base" => Kind::Skip,
        "br" => Kind::Break,
        "img" | "svg" | "video" | "audio" | "iframe" | "object" | "embed" | "canvas" | "input"
        | "button" | "select" | "textarea" | "math" | "hr" => Kind::Kept,
        "p" => Kind::Para("p"),
        "h1" => Kind::Para("h1"),
        "h2" => Kind::Para("h2"),
        "h3" => Kind::Para("h3"),
        "h4" => Kind::Para("h4"),
        "h5" => Kind::Para("h5"),
        "h6" => Kind::Para("h6"),
        "pre" => Kind::Para("pre"),
        "ul" => Kind::Group("ul"),
        "ol" => Kind::Group("ol"),
        "li" => Kind::Group("li"),
        "blockquote" => Kind::Group("blockquote"),
        "table" => Kind::Group("table"),
        "tr" => Kind::Group("tr"),
        "td" | "th" => Kind::Group("td"),
        "thead" | "tbody" | "tfoot" => Kind::Section,
        "div" | "section" | "article" | "main" | "header" | "footer" | "address" | "center"
        | "figure" | "aside" | "dl" | "dt" | "dd" => Kind::Box,
        _ => Kind::Inline,
    }
}
fn kids(h: &Handle) -> Vec<Handle> {
    h.children.borrow().clone()
}
fn has_blocks(h: &Handle, depth: usize) -> bool {
    depth < DEPTH_MAX
        && kids(h).iter().any(|k| match kind(k) {
            Kind::Para(_) | Kind::Group(_) | Kind::Box | Kind::Section => true,
            Kind::Inline => has_blocks(k, depth + 1),
            _ => false,
        })
}
fn is_blank(h: &Handle) -> bool {
    match &h.data {
        NodeData::Text { contents } => contents.borrow().trim().is_empty(),
        NodeData::Element { .. } => kind(h) == Kind::Skip,
        _ => true,
    }
}
fn words(h: &Handle, out: &mut String, depth: usize) {
    if depth > DEPTH_MAX {
        return;
    }
    if let NodeData::Text { contents } = &h.data {
        out.push_str(&contents.borrow())
    }
    for k in kids(h) {
        if name(&k).is_none_or(|n| n != "script" && n != "style") {
            words(&k, out, depth + 1)
        }
    }
}
/// An element's own HTML, as the app wrote it.
fn outer(h: &Handle, out: &mut String, depth: usize) {
    if depth > DEPTH_MAX {
        return;
    }
    match &h.data {
        NodeData::Text { contents } => super::escape(out, &contents.borrow()),
        NodeData::Element { .. } => {
            let raw = Raw {
                name: name(h).unwrap_or_default(),
                attrs: attrs(h),
                marks: vec![],
            };
            if raw.name == "script" {
                return;
            }
            open(out, &raw);
            if matches!(
                raw.name.as_str(),
                "img" | "br" | "hr" | "input" | "col" | "embed" | "source" | "wbr"
            ) {
                return;
            }
            for k in kids(h) {
                outer(&k, out, depth + 1)
            }
            close(out, &raw)
        }
        _ => {}
    }
}

type Styles = Vec<(String, String)>;
fn declarations(css: &str) -> Styles {
    css.split(';')
        .filter_map(|d| d.split_once(':'))
        .map(|(k, v)| {
            let v = v.replace("!important", "");
            (k.trim().to_lowercase(), v.trim().to_lowercase())
        })
        .collect()
}
/// The rules for a class, alone or on one tag, which is all that apps' copies use.
fn sheet(css: &str) -> Vec<(String, Styles)> {
    css.split('}')
        .filter_map(|r| r.split_once('{'))
        .flat_map(|(on, rules)| {
            on.split(',')
                .map(str::trim)
                .filter(|s| s.contains('.') && !s.contains([' ', ':', '>', '@']))
                .map(|s| (s.to_string(), declarations(rules)))
                .collect::<Vec<_>>()
        })
        .collect()
}

struct Reader {
    raws: Vec<Raw>,
    /// The colour, size and font each of `raws` sets.
    looks: Vec<Styles>,
    kept: Vec<(usize, String)>,
    rules: Vec<(String, Styles)>,
    links: Vec<(usize, usize)>,
    styles: Vec<(Styles, usize)>,
    next: usize,
    /// HTML to keep at the start of the paragraph being read.
    lead: String,
}
impl Reader {
    fn number(&mut self) -> usize {
        self.next += 1;
        self.next
    }
    fn styles_of(&self, name: &str, attrs: &[(String, String)]) -> Styles {
        let get = |key: &str| attrs.iter().find(|a| a.0 == key).map(|a| a.1.as_str());
        let mut out: Styles = vec![];
        for class in get("class").unwrap_or_default().split_whitespace() {
            for (on, rules) in &self.rules {
                let (tag, c) = on.split_once('.').unwrap_or_default();
                if c == class && (tag.is_empty() || tag.eq_ignore_ascii_case(name)) {
                    out.extend(rules.iter().cloned())
                }
            }
        }
        for (key, css) in [
            ("color", "color"),
            ("face", "font-family"),
            ("size", "font-size"),
        ] {
            if let Some(v) = get(key).filter(|_| name == "font") {
                out.push((css.into(), v.to_lowercase()))
            }
        }
        out.extend(declarations(get("style").unwrap_or_default()));
        out
    }
    fn raw(&mut self, h: &Handle) -> usize {
        let name = name(h).unwrap_or_default();
        let attrs = attrs(h);
        let styles = self.styles_of(&name, &attrs);
        self.raws.push(Raw {
            marks: emphasis(&name, &styles),
            name,
            attrs,
        });
        self.looks.push(looks(&styles));
        self.raws.len() - 1
    }
    fn blocks(&mut self, nodes: &[Handle], chain: &[usize], depth: usize) -> Vec<Block> {
        let mut out = vec![];
        let mut line = vec![];
        if depth > DEPTH_MAX {
            return out;
        }
        for h in nodes {
            let k = kind(h);
            let inside = |r: &mut Self, out: &mut Vec<Block>| {
                out.extend(r.blocks(&kids(h), chain, depth + 1))
            };
            match k {
                Kind::Para(_) | Kind::Group(_) | Kind::Box | Kind::Section => {
                    self.end_line(&mut line, &mut out)
                }
                Kind::Inline if has_blocks(h, 0) => {
                    self.end_line(&mut line, &mut out);
                    let raw = self.raw(h);
                    let chain = [chain, &[raw]].concat();
                    out.extend(self.blocks(&kids(h), &chain, depth + 1));
                    continue;
                }
                _ => {
                    self.inline(h, chain, &mut line, depth);
                    continue;
                }
            }
            match k {
                Kind::Group(tag) => {
                    let raw = Some(self.raw(h));
                    let mut lead = String::new();
                    if tag == "table" {
                        for k in kids(h) {
                            if name(&k).is_some_and(|n| n == "colgroup" || n == "caption") {
                                outer(&k, &mut lead, 0)
                            }
                        }
                    }
                    let mut kids = self.blocks(&kids(h), chain, depth + 1);
                    if tag == "table" || tag == "tr" {
                        // Spaces between rows and cells, and a caption's own words.
                        kids.retain(|k| matches!(k, Block::Group { .. }))
                    }
                    out.push(Block::Group {
                        tag,
                        raw,
                        lead,
                        kids,
                    })
                }
                Kind::Section => inside(self, &mut out),
                _ if has_blocks(h, 0) => inside(self, &mut out),
                _ => {
                    let tag = if let Kind::Para(t) = k { t } else { "p" };
                    let raw = Some(self.raw(h));
                    let mut runs = vec![];
                    for k in kids(h) {
                        self.inline(&k, chain, &mut runs, depth + 1)
                    }
                    let runs = self.tidy(runs, tag == "pre");
                    let lead = std::mem::take(&mut self.lead);
                    out.push(Block::Para {
                        tag,
                        raw,
                        lead,
                        runs,
                    })
                }
            }
        }
        self.end_line(&mut line, &mut out);
        out
    }
    /// Text outside any paragraph makes one of its own.
    fn end_line(&mut self, line: &mut Vec<Run>, out: &mut Vec<Block>) {
        let runs = self.tidy(std::mem::take(line), false);
        let lead = std::mem::take(&mut self.lead);
        if !runs.is_empty() {
            out.push(Block::Para {
                tag: "",
                raw: None,
                lead,
                runs,
            })
        }
    }
    fn inline(&mut self, h: &Handle, chain: &[usize], out: &mut Vec<Run>, depth: usize) {
        if depth > DEPTH_MAX {
            return;
        }
        let run = |text: String, kept| Run {
            text,
            marks: vec![],
            link: None,
            style: None,
            chain: chain.to_vec(),
            kept,
        };
        if let NodeData::Text { contents } = &h.data {
            // A newline alone between two tags is a space, except in `pre`: `tidy` knows which.
            let text = contents.borrow().to_string();
            let text = if text == "\n" { "\r".into() } else { text };
            return out.push(run(text, None));
        }
        match kind(h) {
            Kind::Skip => {}
            Kind::Break => {
                // Browsers end a copy with a line break of their own.
                if attr(h, "class") != "Apple-interchange-newline" {
                    out.push(run("\n".into(), None))
                }
            }
            Kind::Kept => {
                let id = self.number();
                let mut html = String::new();
                outer(h, &mut html, 0);
                self.kept.push((id, html));
                let mut said = String::new();
                words(h, &mut said, 0);
                if said.trim().is_empty() {
                    // An emoji drawn as a picture.
                    said = attr(h, "alt");
                    if said.chars().any(|c| c.is_ascii_alphanumeric()) {
                        said.clear()
                    }
                }
                let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
                out.push(run(said.chars().take(200).collect(), Some(id)))
            }
            // The number or bullet Word writes out before a list's item.
            _ if attr(h, "style")
                .to_lowercase()
                .replace(' ', "")
                .contains("mso-list:ignore") =>
            {
                outer(h, &mut self.lead, 0)
            }
            _ => {
                let raw = self.raw(h);
                if self.raws[raw].name == "a" && !attr(h, "href").is_empty() {
                    let id = self.number();
                    self.links.push((raw, id))
                }
                let chain = [chain, &[raw]].concat();
                for k in kids(h) {
                    self.inline(&k, &chain, out, depth + 1)
                }
            }
        }
    }
    /// Spaces as a browser shows them, and each run's emphasis, link and style.
    fn tidy(&mut self, line: Vec<Run>, pre: bool) -> Vec<Run> {
        let mut runs: Vec<Run> = vec![];
        let mut spaced = true;
        for mut r in line {
            if pre && r.text == "\r" {
                r.text = "\n".into()
            }
            if r.kept.is_some() {
                spaced = false
            } else if !r.is_break() && !pre {
                let mut text = String::new();
                for c in r.text.chars() {
                    let space = matches!(c, ' ' | '\t' | '\n' | '\r');
                    if !(space && spaced) {
                        text.push(if space || c == '\u{a0}' { ' ' } else { c })
                    }
                    spaced = space
                }
                r.text = text
            } else if r.is_break() {
                spaced = true
            }
            if !r.text.is_empty() || r.kept.is_some() {
                runs.push(r)
            }
        }
        // A line break at the very end only holds the line open.
        if runs.last().is_some_and(Run::is_break) {
            runs.pop();
        }
        if runs
            .iter()
            .all(|r| r.kept.is_none() && r.text.trim().is_empty() && !r.is_break())
        {
            return vec![];
        }
        let mut looks = vec![];
        for r in &mut runs {
            let mut marks: Vec<Mark> = vec![];
            for c in &r.chain {
                marks.extend(&self.raws[*c].marks);
                if let Some(l) = self.links.iter().find(|l| l.0 == *c) {
                    r.link = Some(l.1)
                }
            }
            r.marks = MARKS.into_iter().filter(|m| marks.contains(m)).collect();
            let mut look: Styles = vec![];
            for (k, v) in r.chain.iter().flat_map(|c| &self.looks[*c]) {
                look.retain(|l| l.0 != *k);
                if !v.is_empty() {
                    look.push((k.clone(), v.clone()))
                }
            }
            look.sort();
            looks.push(look)
        }
        // The look most of the paragraph has goes without saying.
        let own = |r: &Run| r.link.is_none() && r.kept.is_none() && !r.marks.contains(&"code");
        let mut sizes: Vec<(&Styles, usize)> = vec![];
        for (r, l) in runs.iter().zip(&looks).filter(|(r, _)| own(r)) {
            match sizes.iter_mut().find(|s| s.0 == l) {
                Some(s) => s.1 += r.text.trim().len(),
                None => sizes.push((l, r.text.trim().len())),
            }
        }
        let usual = sizes
            .iter()
            .rev()
            .max_by_key(|s| s.1)
            .map(|s| s.0.clone())
            .unwrap_or_default();
        for (r, l) in runs.iter_mut().zip(looks) {
            if own(r) && l != usual && !r.text.trim().is_empty() {
                let known = self.styles.iter().find(|s| s.0 == l).map(|s| s.1);
                r.style = Some(known.unwrap_or_else(|| {
                    self.next += 1;
                    self.styles.push((l, self.next));
                    self.next
                }))
            }
        }
        runs
    }
}
/// What an element's name and style make of the text in it.
fn emphasis(name: &str, styles: &Styles) -> Vec<Mark> {
    let get = |k: &str| {
        let v = styles.iter().rev().find(|s| s.0 == k);
        v.map(|s| s.1.as_str()).unwrap_or_default()
    };
    let weight = get("font-weight");
    let bold = weight.starts_with("bold") || weight.parse::<u32>().is_ok_and(|w| w >= 600);
    let thin = !weight.is_empty() && !bold;
    let lines = format!("{} {}", get("text-decoration"), get("text-decoration-line"));
    let raised = get("vertical-align");
    let mut on = vec![];
    if bold || matches!(name, "b" | "strong") && !thin {
        on.push("b")
    }
    if get("font-style") == "italic"
        || matches!(name, "i" | "em" | "cite" | "var") && get("font-style") != "normal"
    {
        on.push("i")
    }
    // Links are underlined without saying so.
    if name != "a" && (lines.contains("underline") || matches!(name, "u" | "ins")) {
        on.push("u")
    }
    if lines.contains("line-through") || matches!(name, "s" | "strike" | "del") {
        on.push("s")
    }
    if matches!(name, "code" | "kbd" | "samp" | "tt") {
        on.push("code")
    }
    if name == "mark" {
        on.push("mark")
    }
    if name == "sub" || raised == "sub" {
        on.push("sub")
    }
    if name == "sup" || raised == "super" {
        on.push("sup")
    }
    on
}
/// The colour, size and font a style sets, spelled one way. A value that sets nothing is empty.
fn looks(styles: &Styles) -> Styles {
    styles
        .iter()
        .filter_map(|(k, v)| {
            let k = match k.as_str() {
                "color" | "font-size" | "font-family" => k.as_str(),
                "background" | "background-color" => "background",
                _ => return None,
            };
            let v: String = v.chars().filter(|c| !c.is_whitespace()).collect();
            let v = match v.as_str() {
                "rgb(0,0,0)" | "#000" | "#000000" | "black" | "windowtext" | "inherit"
                | "initial" | "transparent" | "rgba(0,0,0,0)" | "none" => String::new(),
                _ => v,
            };
            Some((k.to_string(), v))
        })
        .collect()
}

fn find(h: &Handle, tag: &str) -> Option<Handle> {
    kids(h).into_iter().find_map(|k| {
        (name(&k).as_deref() == Some(tag))
            .then(|| k.clone())
            .or_else(|| find(&k, tag))
    })
}
fn styles(h: &Handle, out: &mut String, depth: usize) {
    for k in kids(h) {
        if name(&k).as_deref() == Some("style") {
            words(&k, out, 0)
        } else if depth < DEPTH_MAX {
            styles(&k, out, depth + 1)
        }
    }
}

pub(super) fn read(html: &str) -> Option<Rich> {
    if html.len() > HTML_MAX {
        return None;
    }
    // Office leaves newlines around the copied part, which are no part of it.
    let parts = html
        .split_once("<!--StartFragment-->")
        .and_then(|(a, b)| Some((a, b.rsplit_once("<!--EndFragment-->")?.0)));
    let html = match parts {
        Some((a, b)) => [a.trim_end(), b].concat(),
        None => html.into(),
    };
    let dom = parse_document(RcDom::default(), Default::default()).one(html);
    let mut css = String::new();
    styles(&dom.document, &mut css, 0);
    if css.contains("</") {
        css.clear()
    }
    let mut r = Reader {
        raws: vec![],
        looks: vec![],
        kept: vec![],
        rules: sheet(&css.replace("<!--", "").replace("-->", "")),
        links: vec![],
        styles: vec![],
        next: 0,
        lead: String::new(),
    };
    // Boxes around everything are put back around everything.
    let mut wraps = vec![];
    let mut nodes = kids(&find(&dom.document, "body")?);
    while wraps.len() < DEPTH_MAX {
        let mut solid = nodes.iter().filter(|n| !is_blank(n));
        let (Some(only), None) = (solid.next().cloned(), solid.next()) else {
            break;
        };
        if !matches!(kind(&only), Kind::Box | Kind::Inline) || !has_blocks(&only, 0) {
            break;
        }
        wraps.push(r.raw(&only));
        nodes = kids(&only)
    }
    let blocks = r.blocks(&nodes, &[], 0);
    let mut formatted = false;
    super::walk(&blocks, &mut |b| {
        let lead = match b {
            Block::Para { lead, .. } | Block::Group { lead, .. } => lead,
        };
        formatted |= !matches!(b.tag(), "p" | "") || !lead.is_empty()
    });
    let all = runs(&blocks);
    // Paragraphs and line breaks count too: many editors leave blank lines out of what they show
    // assistive apps, so text alone would lose them.
    formatted |= blocks.len() > 1 || all.iter().any(|r| r.is_break() || !r.marks.is_empty());
    formatted |= all
        .iter()
        .any(|r| r.link.is_some() || r.style.is_some() || r.kept.is_some());
    let said = all
        .iter()
        .any(|r| r.kept.is_none() && !r.text.trim().is_empty());
    let marked = marked(&blocks);
    if !formatted || !said || marked.len() > MARKED_MAX || count(&blocks, "table") > 20 {
        return None;
    }
    Some(Rich {
        text: text(&blocks, false),
        apart: false,
        marked,
        raws: r.raws,
        kept: r.kept,
        sheet: css,
        wraps,
        blocks,
    })
}
