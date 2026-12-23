//! Putting an edit in a captured selection's place, and proving it. Before writing, the field
//! must still hold exactly what was captured. After, it must hold the new words with the text
//! either side untouched, however the app chooses to space, number or quote them.
use super::paste::{self, Payload, Saved};
use super::{
    Ask, BUSY, Focus, IGNORED, PASTING, UNSURE, classes, focus, listed, note, patience, plain,
    range, range_value, read, read_at, return_keys, set, settable, string, total, unfocused, units,
};
use core_foundation::{
    base::{CFRange, CFType, TCFType},
    string::CFString,
    url::CFURL,
};
use std::time::{Duration, Instant};
use wheelai_core::{
    Check, Edit, Rich, Selection, Source, alike, landed, returned, same, untailed, validate_text,
};

const CHANGED: &str = "Text changed. Original kept.";
/// The longest field read whole around an edit; in a longer one, only what's near it.
const WHOLE: isize = 100_000;
const NEAR: isize = 2000;

pub struct Snapshot {
    source: Focus,
    span: CFRange,
    content: String,
    /// The app's own copy of the original, once an edit needed its formatting: Undo pastes it.
    copied: Option<Saved>,
    /// That copy's words. Safari reads some selections a letter short; a copy has them all.
    words: Option<String>,
    /// Whether an edit can go in its place. Kept apart from `source`, which says where the
    /// selection is and must go on matching the field.
    fits: bool,
}
// SAFETY: a snapshot moves between threads but is only ever used by one at a time. It holds
// references to accessibility elements and immutable data, both counted atomically, and
// Accessibility calls may be made from any thread.
unsafe impl Send for Snapshot {}

/// The part of a field an edit is checked against.
struct View {
    from: isize,
    /// How far from the field's end it stops.
    tail: isize,
    text: String,
}
fn view(field: &CFType, from: isize, tail: isize) -> Option<String> {
    let total = total(field)?;
    if from == 0
        && tail == 0
        && let Ok(all) = super::attr(field, "AXValue").and_then(string)
    {
        return Some(all);
    }
    read_at(field, CFRange::init(from, (total - tail - from).max(0))).ok()
}
/// Whether the web page a field is on, or one that page is in, has an address that passes.
fn in_page(field: &CFType, test: impl Fn(&str) -> bool) -> bool {
    let mut at = Some(field.clone());
    for _ in 0..80 {
        let Some(e) = at else { break };
        let web = super::attr(&e, "AXRole").and_then(string);
        if web.is_ok_and(|r| r == "AXWebArea")
            && let Ok(url) = super::attr(&e, "AXURL")
            && let Some(url) = url.downcast::<CFURL>()
            && test(&url.get_string().to_string())
        {
            return true;
        }
        at = super::attr(&e, "AXParent").ok()
    }
    false
}
fn pause() {
    std::thread::sleep(Duration::from_millis(25))
}

impl Snapshot {
    pub(super) fn new(source: Focus, span: CFRange, content: String) -> Self {
        Self {
            source,
            span,
            content,
            copied: None,
            words: None,
            fits: true,
        }
    }
    fn view(&self) -> Option<View> {
        let field = &self.source.field;
        let total = total(field)?;
        let (from, tail) = if total <= WHOLE {
            (0, 0)
        } else {
            let end = self.span.location + self.span.length;
            (
                (self.span.location - NEAR).max(0),
                (total - end - NEAR).max(0),
            )
        };
        let text = view(field, from, tail)?;
        Some(View { from, tail, text })
    }
    /// Whether the field shows `text` in this selection's place, to the letter if `exact`.
    /// `before` is how it read then.
    fn shows(&self, before: Option<&View>, text: &str, since: Instant, exact: bool) -> bool {
        let landed = if exact { returned } else { landed };
        let field = &self.source.field;
        if same(&self.content, text) {
            // Only its formatting changes, which the words can't show: the caret moving on does.
            return range(field).is_ok_and(|r| r != self.span) || since.elapsed() > crate::UNSEEN;
        }
        match before {
            Some(b) => view(field, b.from, b.tail).is_some_and(|now| {
                let olds = [Some(&self.content), self.words.as_ref()];
                let mut olds = olds.into_iter().flatten();
                olds.any(|old| landed(&b.text, old, text, &now))
            }),
            None => read_at(field, CFRange::init(self.span.location, units(text)))
                .is_ok_and(|now| same(&now, text)),
        }
    }
    /// Checks until the field shows `text`; some apps apply edits a moment later.
    fn settled(&self, before: Option<&View>, text: &str, wait: Duration, exact: bool) -> bool {
        let since = Instant::now();
        loop {
            if self.shows(before, text, since, exact) {
                return true;
            }
            if since.elapsed() >= wait {
                return false;
            }
            pause()
        }
    }
    /// Where the edit now is and how the app reads it, for Undo. The caret usually sits at its
    /// end; its own length and the field's growth are tried too.
    fn placed(&self, text: &str, before: Option<isize>) -> (CFRange, String) {
        let field = &self.source.field;
        let start = self.span.location;
        let mut guess = CFRange::init(start, units(text));
        for _ in 0..8 {
            let caret = range(field).ok();
            let grown = before
                .zip(total(field))
                .map(|(was, now)| now - was + self.span.length);
            let lengths = [
                caret.map(|r| r.location + r.length - start),
                Some(units(text)),
                grown,
            ];
            // Safari reads past a field's end without a word.
            let most = total(field).map_or(isize::MAX, |n| n - start);
            let spans = lengths.into_iter().flatten().map(|n| n.min(most));
            let spans = spans.filter(|n| *n > 0);
            let read = spans.filter_map(|n| {
                let r = CFRange::init(start, n);
                Some((r, read_at(field, r).ok()?))
            });
            let read: Vec<_> = read.collect();
            for test in [same, alike] {
                if let Some(at) = read.iter().position(|(_, now)| test(now, text)) {
                    return read[at].clone();
                }
            }
            if let Some(r) = caret.filter(|r| r.length == 0 && r.location > start) {
                guess = CFRange::init(start, r.location - start)
            }
            pause()
        }
        (guess, text.into())
    }
    /// Waits for the field to have the keyboard and this selection again.
    fn ready(&self) -> Check<()> {
        // A click on the overlay, as on Undo, gives it the keyboard, and Chromium-based apps hide
        // their focus until it's back: hand it back first, as Windows does. The keyboard comes
        // back to the app a moment after the overlay lets it go.
        return_keys();
        let (mut tries, since) = (0, Instant::now());
        loop {
            match focus(&[], Ask::Check) {
                Ok(f) if f == self.source => break,
                Err(BUSY) if since.elapsed().as_secs() >= 3 => return Err(BUSY),
                _ if tries == 19 => return Err(CHANGED),
                _ => {}
            }
            tries += 1;
            pause()
        }
        if !(self.select() || self.copies()) || !self.current() {
            return Err(CHANGED);
        }
        Ok(())
    }
    /// Whether the field has this selection. Browsers stretch one that ends where a list's item
    /// does over the next item's number.
    fn chosen(&self) -> bool {
        let field = &self.source.field;
        range(field).is_ok_and(|r| {
            r == self.span
                || r.location == self.span.location
                    && r.length > self.span.length
                    && read(field, r).is_ok_and(|now| {
                        let now = plain(&now);
                        now != untailed(&now) && untailed(&now) == plain(&self.content)
                    })
        })
    }
    /// Selects it and waits for the field to have it.
    fn select(&self) -> bool {
        if self.chosen() {
            return true;
        }
        let set =
            range_value(self.span).and_then(|r| set(&self.source.field, "AXSelectedTextRange", &r));
        // Browsers move the selection a moment after accepting the request.
        set.is_ok()
            && (0..20).any(|_| {
                pause();
                self.chosen()
            })
    }
    /// Whether the app's own Copy gives exactly this selection's words. Safari counts a selection
    /// with a list in it a character short.
    fn copies(&self) -> bool {
        let near = range(&self.source.field).is_ok_and(|r| {
            r.location == self.span.location && (r.length - self.span.length).abs() <= 2
        });
        near && self.copied.is_some()
            && paste::copy(self.source.pid)
                .and_then(|c| Rich::read(&paste::html(&c)?))
                .is_some_and(|r| same(r.text(), &self.content))
    }
    /// Pastes over the selection, which must be as it was.
    fn paste(&self, text: &str, what: Payload, before: Option<&View>) -> Check<()> {
        let (field, pid) = (&self.source.field, self.source.pid);
        let html = match &what {
            Payload::Edit(e) => e.html.clone(),
            Payload::Copied(c) => paste::html(c),
        };
        let wait = patience(text, html.is_some());
        let exact = matches!(what, Payload::Copied(_));
        let shown = || self.settled(before, text, wait, exact);
        let untouched = || self.current();
        if html.is_none() || !in_page(field, crate::spreads_format) {
            return paste::paste(pid, what, shown, untouched);
        }
        // Without a copy to put back, the selection is never emptied.
        let Some(copy) = self.copied.clone() else {
            return Err(IGNORED);
        };
        let nothing = Edit {
            text: String::new(),
            html: Some(crate::NOTHING.into()),
            read: None,
        };
        // An emptied field may show its hint, such as "Type a message", as selected text.
        let end = self.span.location + self.span.length;
        let all = self.span.location == 0 && total(field).is_some_and(|n| n - end <= 1);
        let caret = || range(field).is_ok_and(|r| r.length == 0);
        let hint = || {
            let whole = range(field).ok().zip(total(field));
            all && !self.current()
                && whole.is_some_and(|(r, n)| r.location == 0 && r.length > 0 && n - r.length <= 1)
        };
        let emptied = || {
            let since = Instant::now();
            loop {
                if caret() && !self.current() || hint() {
                    return true;
                }
                if since.elapsed() >= wait {
                    return false;
                }
                pause()
            }
        };
        let read = || before.and_then(|b| view(field, b.from, b.tail));
        paste::paste(pid, Payload::Edit(&nothing), emptied, untouched)?;
        let bare = read();
        if paste::paste(pid, what, shown, || false).is_ok() {
            return Ok(());
        }
        // The original goes back if the field is still without it.
        let still = focus(&[], Ask::Check).is_ok_and(|f| f == self.source)
            && (hint() || caret() && bare.is_some() && read() == bare);
        let back = || {
            let since = Instant::now();
            while since.elapsed() < wait {
                if self.current() {
                    return true;
                }
                pause()
            }
            false
        };
        if still && paste::paste(pid, Payload::Copied(copy), back, || false).is_ok() {
            return Err(IGNORED);
        }
        Err(UNSURE)
    }
    fn put(&self, text: &str, what: Payload) -> Check<Self> {
        validate_text(text)?;
        if !self.writable() {
            return Err("This app doesn't allow edits");
        }
        self.ready()?;
        let field = &self.source.field;
        let pid = self.source.pid;
        let (before, size) = (self.view(), total(field));
        let formatted = !matches!(what, Payload::Edit(Edit { html: None, .. }));
        // A direct edit is plain text, which would strip formatting; so would one over a
        // selection that has some.
        let direct = !formatted
            && self.copied.is_none()
            && !listed(&PASTING, pid)
            && settable(field, "AXSelectedText")
            && set(field, "AXSelectedText", &CFString::new(text).as_CFType()).is_ok();
        if !(direct && self.settled(before.as_ref(), text, Duration::from_millis(600), false)) {
            // Many web and Electron editors accept the write and ignore it, leaving the
            // original selected. Only then is it safe to paste over the same selection.
            let untouched = || self.current();
            if !untouched() || direct && !self.chosen() {
                return Err(UNSURE);
            }
            self.paste(text, what, before.as_ref())?;
            if direct {
                note(&PASTING, pid)
            }
        }
        let (span, content) = self.placed(text, size);
        Ok(Self {
            source: Focus {
                pid,
                field: field.clone(),
                writable: true,
                app: self.source.app.clone(),
            },
            span,
            content,
            copied: self.copied.clone(),
            words: self.words.clone(),
            fits: true,
        })
    }
}
impl Selection for Snapshot {
    fn text(&self) -> &str {
        &self.content
    }
    fn writable(&self) -> bool {
        self.source.writable && self.fits
    }
    fn source(&self) -> Option<&Source> {
        Some(&self.source.app)
    }
    /// The field is still focused, or its app is still in front and reports no focus at all,
    /// as Chromium-based apps do while WheelAI's overlay has the keyboard (Windows checks the
    /// same way while the overlay is in front). Clicking another field, switching apps or
    /// editing the text still counts as changed, and `replace` waits for the field itself.
    fn current(&self) -> bool {
        let placed = match focus(&[], Ask::Check) {
            Ok(f) => f == self.source,
            Err(BUSY) => false,
            Err(_) => unfocused(self.source.pid),
        };
        placed
            && read(&self.source.field, self.span).is_ok_and(|v| plain(&v) == plain(&self.content))
    }
    fn replace(&self, value: &Edit) -> Check<Self> {
        self.put(value.reads(), Payload::Edit(value))
    }
    fn restore(&self, original: &str) -> Check<Self> {
        match &self.copied {
            Some(copy) => {
                let words = self.words.as_deref().unwrap_or(original);
                self.put(words, Payload::Copied(copy.clone()))
            }
            None => self.replace(&original.into()),
        }
    }
    fn rich(&mut self) -> Option<Rich> {
        // Code editors copy their colours, which are no part of the text.
        if classes(&self.source.field).map_or(true, |c| crate::monaco::editor(&c))
            || self.ready().is_err()
        {
            return None;
        }
        let copied = paste::copy(self.source.pid)?;
        let html = paste::html(&copied)?;
        let mut rich = Rich::of(&html, &self.content)?;
        // More of the field follows, so an empty line at the copy's end is the next line's start.
        // Browsers count one character more than a field holds.
        let end = self.span.location + self.span.length;
        let more = total(&self.source.field).is_some_and(|n| n - end > 1);
        let checklist = paste::checklist(&copied, &html);
        if checklist && rich.one_item() {
            // Its words alone keep the tick box.
            return None;
        }
        let cut = rich.cuts_table() && (more || self.span.location > 0);
        // The answer is offered to copy instead when it can't go in.
        self.fits = !(cut || checklist);
        self.copied = Some(match more && rich.trim() {
            true => paste::copied(&rich.original()),
            false => copied,
        });
        self.words = Some(rich.original().reads().into());
        Some(rich)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wheelai_core::Transaction;
    /// Part of a table, say: the answer can only be copied, but the selection hasn't changed, so
    /// the action must run on rather than stop with "Text changed".
    #[test]
    fn a_selection_that_can_only_be_copied_is_still_the_same_one() {
        let focus = || Focus {
            pid: 1,
            field: CFString::new("a field").as_CFType(),
            writable: true,
            app: Source::new("com.example.app", "Example"),
        };
        let mut s = Snapshot::new(focus(), CFRange::init(0, 4), "Text".into());
        assert!(s.writable() && s.source == focus());
        s.fits = false;
        assert!(!s.writable() && s.source == focus());
        assert!(s.replace(&"New".into()).is_err());
    }
    /// Rewrites everything in the frontmost app's focused field through its formatting, checks
    /// the formatting is still there, undoes it and checks the field is as it was. Use synthetic
    /// text only. `WHEELAI_TEST_APP` names the app, and its field must hold
    /// the word QQTEST: nothing else is touched.
    #[test]
    #[ignore = "Edits the focused field of WHEELAI_TEST_APP, then undoes it"]
    fn frontmost_formatting() {
        let app = std::env::var("WHEELAI_TEST_APP").expect("WHEELAI_TEST_APP");
        // Time to click into the field when it's not in front yet.
        let found = (0..12).find_map(|_| {
            std::thread::sleep(Duration::from_millis(250));
            let f = focus(&[], Ask::Shortcut)
                .ok()
                .filter(|f| f.app.name == app)?;
            let text = super::super::attr(&f.field, "AXValue").and_then(string);
            // Only ever a field holding this test's own text.
            text.is_ok_and(|t| t.contains("QQTEST")).then_some(f)
        });
        let pid = found.expect("its field never had the focus").pid;
        let select_all = || {
            assert!(paste::press(&paste::menu_item(pid, "a").unwrap()));
            std::thread::sleep(Duration::from_millis(400));
        };
        let look = || {
            select_all();
            let copied = paste::copy(pid).expect("nothing copied");
            Rich::read(&paste::html(&copied).expect("no HTML")).expect("no formatting")
        };
        let board = objc2_app_kit::NSPasteboard::generalPasteboard();
        let clip = |b: &objc2_app_kit::NSPasteboard| paste::text(b);
        let theirs = clip(&board);
        // The last run may have left its own edit in place.
        let swap = |t: &str| match t.contains("item") {
            true => t.replace("item", "thing"),
            false => t.replace("thing", "item"),
        };
        // `WHEELAI_TEST_PART`, as `first words|last words`, rewrites only from one to the other.
        let part = std::env::var("WHEELAI_TEST_PART").ok();
        let choose = || {
            let Some((from, to)) = part.as_deref().and_then(|p| p.split_once('|')) else {
                return;
            };
            let field = focus(&[], Ask::Check).unwrap().field;
            // Everything is selected by now.
            let all = read(&field, range(&field).unwrap()).unwrap();
            let start = all.find(from).expect("no such first words");
            let end = start + all[start..].find(to).expect("no such last words") + to.len();
            let r = CFRange::init(units(&all[..start]), units(&all[start..end]));
            set(&field, "AXSelectedTextRange", &range_value(r).unwrap()).unwrap();
            std::thread::sleep(Duration::from_millis(400));
        };
        let first = look();
        eprintln!("Before:\n{}", first.marked());
        choose();
        let mut t = Transaction::begin(super::super::capture(&[]).unwrap()).unwrap();
        eprintln!("As read: {:?}", t.text());
        let start = Instant::now();
        let rich = t.rich().expect("not read as formatted");
        eprintln!("Copied in {:?}:\n{}", start.elapsed(), rich.marked());
        let answer = swap(rich.marked());
        assert_ne!(answer, rich.marked(), "the text needs the word item");
        let edit = rich.fill(&answer).unwrap().0;
        let start = Instant::now();
        let undo = t.apply(&edit, 30).unwrap();
        eprintln!("Placed in {:?}", start.elapsed());
        assert_eq!(clip(&board), theirs, "the clipboard changed");
        std::thread::sleep(Duration::from_millis(500));
        let start = Instant::now();
        let back = undo.restore();
        eprintln!("Undone in {:?}: {back:?}", start.elapsed());
        back.unwrap();
        assert_eq!(clip(&board), theirs, "the clipboard changed");
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(look().marked(), first.marked(), "not as it was");
        // Again, leaving the edit in place to look at. `look` left everything selected.
        choose();
        let mut t = Transaction::begin(super::super::capture(&[]).unwrap()).unwrap();
        let rich = t.rich().unwrap();
        let answer = swap(rich.marked());
        t.apply(&rich.fill(&answer).unwrap().0, 30).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        let now = look();
        eprintln!("After:\n{}", now.marked());
        match part {
            None => assert_eq!(now.marked(), answer, "formatting lost"),
            // As the whole was, but for the part.
            Some(_) => assert_eq!(
                swap(now.marked()).replace("thing", "item"),
                first.marked().replace("thing", "item"),
                "formatting lost"
            ),
        }
    }
}
