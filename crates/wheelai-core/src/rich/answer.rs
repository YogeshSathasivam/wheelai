//! Checking an AI's answer and fitting its words back into the original's formatting. The answer
//! is untrusted: only the tags it was shown are read, and everything written out again comes
//! from the original.
use super::{Block, MARKS, Mark, Rich, Run, count, runs, walk};

const DAMAGED: &str = "The answer damaged the formatting";
const DEPTH_MAX: usize = 60;

#[derive(Debug)]
enum Node {
    Text(String),
    Tag {
        name: &'static str,
        id: Option<usize>,
        kids: Vec<Node>,
    },
}
/// The tags an answer may use, by any name AIs give them. An empty name is left out, keeping
/// what's inside.
fn known(name: &str) -> Option<&'static str> {
    Some(match name {
        "p" | "div" => "p",
        "h1" => "h1",
        "h2" => "h2",
        "h3" => "h3",
        "h4" => "h4",
        "h5" => "h5",
        "h6" => "h6",
        "pre" => "pre",
        "ul" => "ul",
        "ol" => "ol",
        "li" => "li",
        "blockquote" => "blockquote",
        "table" => "table",
        "tr" => "tr",
        "td" | "th" => "td",
        "thead" | "tbody" | "tfoot" => "",
        "br" => "br",
        "x" => "x",
        "a" => "a",
        "span" => "span",
        "b" | "strong" => "b",
        "i" | "em" => "i",
        "u" | "ins" => "u",
        "s" | "strike" | "del" => "s",
        "code" => "code",
        "mark" => "mark",
        "sub" => "sub",
        "sup" => "sup",
        _ => return None,
    })
}
fn is_block(name: &str) -> bool {
    !name.is_empty() && !matches!(name, "br" | "x" | "a" | "span") && !MARKS.contains(&name)
}
/// Text with its character references read.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.find(';').filter(|e| *e <= 8);
        let c = end.and_then(|e| match &rest[1..e] {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            n => n
                .strip_prefix('#')
                .and_then(|n| match n.strip_prefix(['x', 'X']) {
                    Some(h) => u32::from_str_radix(h, 16).ok(),
                    None => n.parse().ok(),
                })
                .and_then(char::from_u32)
                .filter(|c| !c.is_control()),
        });
        match (c, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..]
            }
            _ => {
                out.push('&');
                rest = &rest[1..]
            }
        }
    }
    out + rest
}
/// Reads the answer's tags, which must be known and close in order. A `<` that starts no tag is
/// text, as is a tag-like word the original text held too.
fn parse(answer: &str, original: &str) -> Result<Vec<Node>, &'static str> {
    let mut open: Vec<(&'static str, Option<usize>, Vec<Node>)> = vec![("", None, vec![])];
    let mut rest = answer;
    while !rest.is_empty() {
        let tag = rest.strip_prefix('<').and_then(|r| {
            let (closing, r) = r.strip_prefix('/').map_or((false, r), |r| (true, r));
            r.starts_with(|c: char| c.is_ascii_alphabetic())
                .then_some(())?;
            let end = r.find('>')?;
            Some((closing, &r[..end], &r[end + 1..]))
        });
        let Some((closing, inside, after)) = tag else {
            let next = rest.char_indices().skip(1).find(|(_, c)| *c == '<');
            let end = next.map_or(rest.len(), |(i, _)| i);
            open.last_mut()
                .ok_or(DAMAGED)?
                .2
                .push(Node::Text(unescape(&rest[..end])));
            rest = &rest[end..];
            continue;
        };
        let word: String = inside
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        let Some(name) = known(&word.to_ascii_lowercase()) else {
            if !original.contains(&format!("<{word}")) && !original.contains(&format!("</{word}")) {
                return Err(DAMAGED);
            }
            open.last_mut()
                .ok_or(DAMAGED)?
                .2
                .push(Node::Text("<".into()));
            rest = &rest[1..];
            continue;
        };
        rest = after;
        if closing {
            // `</br>` and the like close nothing.
            if name == "br" {
                continue;
            }
            let (at, id, kids) = open.pop().ok_or(DAMAGED)?;
            if at != name || open.is_empty() {
                // A picture's tag has no end of its own in some answers.
                if name == "x" && !open.is_empty() {
                    open.push((at, id, kids));
                    continue;
                }
                return Err(DAMAGED);
            }
            open.last_mut()
                .ok_or(DAMAGED)?
                .2
                .push(Node::Tag { name, id, kids });
            continue;
        }
        let id = inside.split_once("id=").and_then(|(_, v)| {
            let digits: String = v
                .trim_start_matches(['"', '\''])
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            digits.parse().ok()
        });
        if name == "br" || inside.trim_end().ends_with('/') {
            open.last_mut().ok_or(DAMAGED)?.2.push(Node::Tag {
                name,
                id,
                kids: vec![],
            });
            continue;
        }
        if open.len() > DEPTH_MAX {
            return Err(DAMAGED);
        }
        open.push((name, id, vec![]))
    }
    match (open.pop(), open.is_empty()) {
        (Some((_, _, nodes)), true) => Ok(flatten(nodes)),
        _ => Err(DAMAGED),
    }
}
fn flatten(nodes: Vec<Node>) -> Vec<Node> {
    let mut out = vec![];
    for n in nodes {
        match n {
            Node::Tag { name: "", kids, .. } => out.extend(flatten(kids)),
            Node::Tag { name, id, kids } => out.push(Node::Tag {
                name,
                id,
                kids: flatten(kids),
            }),
            text => out.push(text),
        }
    }
    out
}

/// The answer's words without its tags.
pub(super) fn words(answer: &str) -> String {
    let mut out = String::new();
    let mut rest = answer;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let inside = rest.find('>').map(|e| &rest[1..e]).unwrap_or_default();
        let word: String = inside
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        let Some(name) = known(&word.to_ascii_lowercase()) else {
            out.push('<');
            rest = &rest[1..];
            continue;
        };
        rest = &rest[inside.len() + 2..];
        if is_block(name) && !out.ends_with("- ") {
            out.truncate(out.trim_end().len())
        }
        if name == "br" || is_block(name) && !out.is_empty() && !out.ends_with("- ") {
            out.push('\n')
        }
        if name == "li" && !inside.starts_with('/') {
            out.push_str("- ")
        }
    }
    out.push_str(rest);
    unescape(out.trim())
}

/// A block of the answer, before it's given the original's formatting.
struct Part {
    name: &'static str,
    kids: Vec<Node>,
}
/// Whether two tags may stand in for each other.
fn alike(a: &str, b: &str) -> bool {
    let para = |t: &str| matches!(t, "p" | "");
    let heading = |t: &str| t.starts_with('h');
    a == b || para(a) && para(b) || heading(a) && heading(b)
}

struct Builder<'a> {
    rich: &'a Rich,
    all: Vec<&'a Run>,
    /// The whole original is one paragraph, which the AI was shown as bare words.
    single: bool,
    links: Vec<usize>,
    kept: Vec<usize>,
}
impl<'a> Builder<'a> {
    fn blocks(&mut self, nodes: Vec<Node>, from: &'a [Block]) -> Result<Vec<Block>, &'static str> {
        let mut parts: Vec<Part> = vec![];
        let mut line = vec![];
        let end = |line: &mut Vec<Node>, parts: &mut Vec<Part>| {
            let kids = std::mem::take(line);
            if kids
                .iter()
                .any(|k| !matches!(k, Node::Text(t) if t.trim().is_empty()))
            {
                parts.push(Part { name: "", kids })
            }
        };
        for n in nodes {
            match n {
                Node::Tag { name, kids, .. } if is_block(name) => {
                    end(&mut line, &mut parts);
                    parts.push(Part { name, kids })
                }
                n => line.push(n),
            }
        }
        end(&mut line, &mut parts);

        // Blank lines are matched apart: AIs often leave them out.
        let blank = |p: &Part| {
            matches!(p.name, "p" | "")
                && p.kids.iter().all(|k| match k {
                    Node::Text(t) => t.trim().is_empty(),
                    Node::Tag { name, .. } => *name == "br",
                })
        };
        let solid: Vec<usize> = (0..from.len()).filter(|i| !from[*i].is_empty()).collect();
        let gap = from.iter().find(|b| b.is_empty());
        let total = parts.iter().filter(|p| !blank(p)).count();
        let kept_gaps = parts.iter().any(&blank);
        let of = |tag: &str| solid.iter().filter(|i| alike(from[**i].tag(), tag)).count();
        let mut seen: Vec<&'static str> = vec![];
        let sizes: Vec<&'static str> = parts.iter().filter(|p| !blank(p)).map(|p| p.name).collect();
        let mut out = vec![];
        let mut at = 0;
        for part in parts {
            if blank(&part) {
                out.push(gap.cloned().unwrap_or(Block::Para {
                    tag: "p",
                    raw: None,
                    lead: String::new(),
                    runs: vec![],
                }));
                continue;
            }
            let k = seen.iter().filter(|s| alike(s, part.name)).count();
            seen.push(part.name);
            let (have, want) = (
                of(part.name),
                sizes.iter().filter(|s| alike(s, part.name)).count(),
            );
            let k = if have == want {
                k
            } else {
                k * have / want.max(1)
            };
            let model = solid
                .iter()
                .map(|i| &from[*i])
                .filter(|b| alike(b.tag(), part.name))
                .nth(k)
                .or_else(|| self.elsewhere(part.name));
            out.push(self.block(part, model)?);
            if !kept_gaps && gap.is_some() && at + 1 < total {
                // Where the original had a blank line after this place, so does the edit.
                let i = solid[(at * solid.len() / total).min(solid.len() - 1)];
                out.extend(from[i + 1..].iter().take_while(|b| b.is_empty()).cloned())
            }
            at += 1
        }
        Ok(out)
    }
    fn elsewhere(&self, tag: &str) -> Option<&'a Block> {
        let mut found = None;
        walk(&self.rich.blocks, &mut |b| {
            if found.is_none() && !b.is_empty() && alike(b.tag(), tag) {
                found = Some(b)
            }
        });
        found
    }
    fn block(&mut self, part: Part, model: Option<&'a Block>) -> Result<Block, &'static str> {
        let group = matches!(
            part.name,
            "ul" | "ol" | "li" | "blockquote" | "table" | "tr" | "td"
        );
        if group {
            let (raw, lead, from) = match model {
                Some(Block::Group {
                    raw, lead, kids, ..
                }) => (*raw, lead.clone(), kids.as_slice()),
                _ => (None, String::new(), &[][..]),
            };
            return Ok(Block::Group {
                tag: part.name,
                raw,
                lead,
                kids: self.blocks(part.kids, from)?,
            });
        }
        let (tag, raw, lead, from) = match model {
            Some(Block::Para {
                tag,
                raw,
                lead,
                runs,
            }) => (*tag, *raw, lead.clone(), runs.as_slice()),
            _ => (part.name, None, String::new(), &[][..]),
        };
        let pre = tag == "pre";
        let mut line = Line {
            from,
            runs: vec![],
            pre,
            // Words shown without tags break their lines as plain text does.
            breaks: self.single || from.iter().any(Run::is_break),
            marks: vec![],
            link: None,
            style: None,
        };
        self.inline(part.kids, &mut line)?;
        let mut runs = line.runs;
        if !pre && !self.single {
            if let Some(r) = runs.first_mut().filter(|r| r.kept.is_none()) {
                r.text = r.text.trim_start_matches(' ').into()
            }
            if let Some(r) = runs.last_mut().filter(|r| r.kept.is_none()) {
                r.text = r.text.trim_end_matches(' ').into()
            }
            runs.retain(|r| r.kept.is_some() || !r.text.is_empty());
            while runs.last().is_some_and(Run::is_break) {
                runs.pop();
            }
            while runs.first().is_some_and(Run::is_break) {
                runs.remove(0);
            }
        }
        Ok(Block::Para {
            tag,
            raw,
            lead,
            runs,
        })
    }
    fn inline(&mut self, nodes: Vec<Node>, line: &mut Line<'a>) -> Result<(), &'static str> {
        for n in nodes {
            let (name, id, kids) = match n {
                Node::Text(t) => {
                    self.text(&t, line);
                    continue;
                }
                Node::Tag { name, id, kids } => (name, id, kids),
            };
            match name {
                "br" => self.push("\n".into(), line),
                "x" => {
                    let run = self.all.iter().find(|r| r.kept.is_some() && r.kept == id);
                    let run = *run.ok_or(DAMAGED)?;
                    self.kept.extend(run.kept);
                    line.runs.push(run.clone())
                }
                "a" => {
                    let real = id.filter(|n| self.all.iter().any(|r| r.link == Some(*n)));
                    let real = real.filter(|_| line.link.is_none()).ok_or(DAMAGED)?;
                    self.links.push(real);
                    line.link = Some(real);
                    self.inline(kids, line)?;
                    line.link = None
                }
                "span" => {
                    let old = line.style;
                    if id.is_some_and(|n| self.all.iter().any(|r| r.style == Some(n))) {
                        line.style = id
                    }
                    self.inline(kids, line)?;
                    line.style = old
                }
                mark if MARKS.contains(&mark) => {
                    // Emphasis the original never used isn't added.
                    let new = self.all.iter().any(|r| r.marks.contains(&mark))
                        && !line.marks.contains(&mark);
                    if new {
                        line.marks.push(mark)
                    }
                    self.inline(kids, line)?;
                    if new {
                        line.marks.pop();
                    }
                }
                _ => return Err(DAMAGED),
            }
        }
        Ok(())
    }
    fn text(&self, text: &str, line: &mut Line<'a>) {
        if line.pre {
            return self.push(text.into(), line);
        }
        for (i, part) in text.replace('\r', "").split('\n').enumerate() {
            if i > 0 {
                if line.breaks {
                    self.push("\n".into(), line)
                } else if !line.runs.last().is_none_or(|r| r.text.ends_with(' ')) {
                    self.push(" ".into(), line)
                }
            }
            if !part.is_empty() {
                self.push(part.into(), line)
            }
        }
    }
    fn push(&self, text: String, line: &mut Line<'a>) {
        let marks: Vec<Mark> = MARKS
            .into_iter()
            .filter(|m| line.marks.contains(m))
            .collect();
        let chain = self.chain(line, &marks);
        line.runs.push(Run {
            text,
            marks,
            link: line.link,
            style: line.style,
            chain,
            kept: None,
        })
    }
    /// The elements the original puts around text in this style: from the same paragraph, else
    /// from any, else those of plain text there.
    fn chain(&self, line: &Line<'a>, marks: &[Mark]) -> Vec<usize> {
        let written = |r: &&&Run| r.kept.is_none() && !r.text.trim().is_empty();
        let near = || line.from.iter();
        let far = || self.all.iter().copied();
        let twin = |r: &&Run| r.marks == marks && r.link == line.link && r.style == line.style;
        if let Some(r) = near().filter(|r| written(&r)).find(twin) {
            return r.chain.clone();
        }
        if (line.link.is_some() || line.style.is_some() || line.from.is_empty())
            && let Some(r) = far().filter(|r| written(&r)).find(twin)
        {
            return r.chain.clone();
        }
        let base = |r: &&Run| r.link == line.link && r.style == line.style;
        let model = near()
            .filter(|r| written(&r))
            .find(base)
            .or_else(|| far().filter(|r| written(&r)).find(base))
            .or_else(|| near().find(|r| written(&r)));
        let keep = |c: &&usize| {
            let raw = &self.rich.raws[**c];
            raw.marks.iter().all(|m| marks.contains(m)) && (raw.name != "a" || line.link.is_some())
        };
        model.map_or(vec![], |r| r.chain.iter().filter(keep).copied().collect())
    }
}
/// The paragraph being filled.
struct Line<'a> {
    from: &'a [Run],
    runs: Vec<Run>,
    pre: bool,
    breaks: bool,
    marks: Vec<Mark>,
    link: Option<usize>,
    style: Option<usize>,
}

/// The original's blocks with the answer's words, and whether some emphasis went missing.
pub(super) fn build(rich: &Rich, answer: &str) -> Result<(Vec<Block>, bool), &'static str> {
    let nodes = parse(answer, &rich.text)?;
    let all = runs(&rich.blocks);
    let mut b = Builder {
        rich,
        single: matches!(rich.blocks.as_slice(), [Block::Para { tag: "p" | "", .. }]),
        links: vec![],
        kept: vec![],
        all: all.clone(),
    };
    let blocks = b.blocks(nodes, &rich.blocks)?;
    // Every link and kept piece comes back once.
    let numbers = |f: fn(&Run) -> Option<usize>| {
        let mut n: Vec<usize> = all.iter().filter_map(|r| f(r)).collect();
        n.sort_unstable();
        n.dedup();
        n
    };
    b.links.sort_unstable();
    b.kept.sort_unstable();
    if b.links != numbers(|r| r.link) || b.kept != numbers(|r| r.kept) {
        return Err(DAMAGED);
    }
    // Every kind of block is still there, and a table keeps its shape.
    let headings = |b: &[Block]| (1..=6).any(|n| count(b, &format!("h{n}")) > 0);
    let lost = ["ul", "ol", "li", "blockquote", "pre"]
        .iter()
        .any(|t| count(&rich.blocks, t) > 0 && count(&blocks, t) == 0);
    let reshaped = ["table", "tr", "td"]
        .iter()
        .any(|t| count(&rich.blocks, t) != count(&blocks, t));
    if lost || reshaped || headings(&rich.blocks) && !headings(&blocks) {
        return Err(DAMAGED);
    }
    let new = runs(&blocks);
    if new.iter().all(|r| r.text.trim().is_empty()) {
        return Err(DAMAGED);
    }
    let faded = MARKS.iter().any(|m| {
        all.iter().any(|r| r.marks.contains(m)) && !new.iter().any(|r| r.marks.contains(m))
    });
    Ok((blocks, faded))
}
