//! Copies shaped as each app writes them, with made-up words.
use super::*;

/// A chat message as Chromium copies it: every element carries its computed style.
const CHAT: &str = r#"<meta charset='utf-8'><p style="color: rgb(36, 36, 36); font-size: 14px;">Hi <span itemtype="http://schema.skype.com/Mention" itemid="0">Paul</span>, plese do <strong style="font-weight: 700">both</strong>:</p><p>&nbsp;</p><ol style="color: rgb(36, 36, 36);"><li>send the <a href="https://example.com/q?a=1&amp;b=2" title="x">reprt</a></li><li>call Ann<ul><li>before noon</li></ul></li></ol><p>Thanks</p><br class="Apple-interchange-newline">"#;
const WORD: &str = r#"<html xmlns:o="urn:schemas-microsoft-com:office:office"><head><style><!-- p.MsoNormal {margin:0in; font-size:12.0pt;} p.MsoListParagraph {margin-left:.5in;} --></style></head><body lang=EN-US><!--StartFragment--><h1>Plan<o:p></o:p></h1><p class=MsoNormal><span style='font-family:Arial'>Do <b style='mso-bidi-font-weight:normal'>this</b> now<o:p></o:p></span></p><p class=MsoListParagraph style='text-indent:-.25in;mso-list:l0 level1 lfo1'><![if !supportLists]><span style='mso-list:Ignore'>1.<span>&nbsp;&nbsp; </span></span><![endif]>frist<o:p></o:p></p><p class=MsoListParagraph style='mso-list:l0 level1 lfo1'><![if !supportLists]><span style='mso-list:Ignore'>2.<span>&nbsp;&nbsp; </span></span><![endif]>second<o:p></o:p></p><!--EndFragment--></body></html>"#;
/// TextEdit, Mail and Notes, through Cocoa: styles by class.
const COCOA: &str = r#"<html><head><style type="text/css">p.p1 {margin: 0px; font: 12.0px Helvetica} span.s1 {color: #ff2600} span.s2 {text-decoration: underline}</style></head><body><p class="p1">Red <span class="s1">alert</span> and <span class="s2">line</span></p><p class="p1"><br></p><p class="p1"><b>End</b></p></body></html>"#;

fn rich(html: &str) -> Rich {
    Rich::read(html).expect("formatted")
}
fn fill(r: &Rich, answer: &str) -> String {
    let html = r.fill(answer).expect(answer).0.html.unwrap();
    let body = html.split_once("<body>").unwrap().1;
    body.trim_end_matches("</body></html>").to_string()
}

#[test]
fn the_ai_sees_words_and_plain_tags_only() {
    let r = rich(CHAT);
    assert_eq!(
        r.marked(),
        "<p>Hi <x id=\"1\">Paul</x>, plese do <b>both</b>:</p>\n<p></p>\n<ol><li>send the \
         <a id=\"2\">reprt</a></li><li>call Ann<ul><li>before noon</li></ul></li></ol>\n<p>Thanks</p>"
    );
    assert!(!r.marked().contains("example.com") && !r.marked().contains("skype"));
    assert_eq!(
        r.text(),
        "Hi Paul, plese do both:\n\n1. send the reprt\n2. call Ann\n  - before noon\nThanks"
    );
}
#[test]
fn an_answer_gets_the_original_formatting_back() {
    let r = rich(CHAT);
    let answer = r
        .marked()
        .replace("plese do", "please do")
        .replace("reprt", "report")
        .replace("before noon", "by <b>noon</b>");
    let html = fill(&r, &answer);
    for part in [
        r#"<span itemtype="http://schema.skype.com/Mention" itemid="0">Paul</span>, please do <strong style="font-weight: 700">both</strong>:</p>"#,
        r#"<li>send the <a href="https://example.com/q?a=1&amp;b=2" title="x">report</a></li>"#,
        r#"<ol style="color: rgb(36, 36, 36);">"#,
        "<ul><li>by <b>noon</b></li></ul></li></ol>",
    ] {
        assert!(html.contains(part), "{part}\n{html}");
    }
    // The blank line comes back even when the AI drops it.
    let dropped = answer.replace("<p></p>\n", "");
    assert_eq!(fill(&r, &dropped), html);
    // Nothing changed means nothing changes.
    let (same, faded) = r.fill(r.marked()).unwrap();
    assert_eq!(same.text, r.text());
    assert!(!faded);
}
#[test]
fn lists_may_shrink_grow_and_nest() {
    let r = rich("<ol start=3><li class=a>one</li><li class=b>two</li><li class=c>three</li></ol>");
    let html = fill(&r, "<ol><li>one and two</li><li>three</li></ol>");
    assert_eq!(
        html,
        "<ol start=\"3\"><li class=\"a\">one and two</li><li class=\"b\">three</li></ol>"
    );
    assert_eq!(
        fill(&r, &r.marked().replace("</ol>", "<li>four</li></ol>"))
            .matches("<li")
            .count(),
        4
    );
    assert_eq!(
        r.fill("<ol>\n  <li>x</li>\n</ol>\n").unwrap().0.text,
        "1. x"
    );
}
#[test]
fn damaged_and_hostile_answers_are_refused() {
    let r = rich(CHAT);
    let m = r.marked();
    for bad in [
        "Hi Paul, please do both: 1. send the report 2. call Ann".to_string(),
        m.replace("<ol>", "").replace("</ol>", ""),
        m.replace("</li></ol>", "</ol>"),
        m.replace("<a id=\"2\">reprt</a>", "report"),
        m.replace("id=\"2\"", "id=\"9\""),
        m.replace("<a id=\"2\">", "<a href=\"https://evil.example\">"),
        m.replace("<x id=\"1\">Paul</x>", "Paul"),
        m.replace("<x id=\"1\">Paul</x>", "<x id=\"1\"/><x id=\"1\"/>"),
        m.replace("Thanks", "<script>alert(1)</script>"),
        m.replace("Thanks", "<img src=x onerror=y>"),
        m.replace("Thanks", "<p>nested <b>open</p>"),
        String::new(),
        "<li>".repeat(500),
    ] {
        assert!(r.fill(&bad).is_err(), "{bad}");
    }
    // Attributes an answer adds go nowhere.
    let html = fill(
        &r,
        &m.replace("<b>", "<b onclick=\"x()\" style=\"color:red\">"),
    );
    assert!(!html.contains("onclick") && !html.contains("color:red"));
}
#[test]
fn lost_emphasis_is_told_apart_from_damage() {
    let r = rich("<p>keep <b>this</b> now</p>");
    assert_eq!(r.marked(), "keep <b>this</b> now");
    assert!(r.fill("keep this now").unwrap().1);
    assert!(!r.fill("now keep <strong>this</strong>").unwrap().1);
    // Emphasis the original never had isn't added.
    assert_eq!(
        fill(&r, "<i>keep</i> <b>that</b>"),
        "<p>keep <b>that</b></p>"
    );
}
#[test]
fn a_broken_answers_words_can_still_be_copied() {
    let r = rich(CHAT);
    assert_eq!(
        r.words(
            "<p>Hi <x id=\"1\">Paul</x>, a &lt; b</p>\n<ol><li>one</li><li>two <b>x</li></ol>end"
        ),
        "Hi Paul, a < b\n- one\n- two x\nend"
    );
    assert_eq!(r.words("no tags, 1 < 2"), "no tags, 1 < 2");
}
#[test]
fn text_that_looks_like_tags_stays_text() {
    let r = rich("<p>if a &lt; b &amp;&amp; c, use <code>Vec&lt;T&gt;</code></p>");
    assert_eq!(
        r.marked(),
        "if a &lt; b &amp;&amp; c, use <code>Vec&lt;T&gt;</code>"
    );
    let good = "<p>if a &lt; b &amp;&amp; c, call <code>Vec&lt;T&gt;</code></p>";
    assert_eq!(
        fill(
            &r,
            "if a &lt; b &amp;&amp; c, call <code>Vec&lt;T&gt;</code>"
        ),
        good
    );
    // The same, from an AI that didn't escape it.
    assert_eq!(fill(&r, "if a < b && c, call <code>Vec<T></code>"), good);
}
#[test]
fn word_lists_keep_what_word_needs() {
    let r = rich(WORD);
    assert_eq!(
        r.marked(),
        "<h1>Plan</h1>\n<p>Do <b>this</b> now</p>\n<p>frist</p>\n<p>second</p>"
    );
    let html = fill(&r, &r.marked().replace("frist", "first"));
    assert!(html.contains("mso-list:l0 level1 lfo1\"><span style=\"mso-list:Ignore\">1.<span>"));
    assert!(html.contains("</span></span>first"), "{html}");
    assert!(html.contains(
        "<span style=\"font-family:Arial\">Do <b style=\"mso-bidi-font-weight:normal\">this</b> now"
    ));
    assert!(
        r.fill(r.marked())
            .unwrap()
            .0
            .html
            .unwrap()
            .contains("p.MsoListParagraph")
    );
}
#[test]
fn colours_and_fonts_are_numbers_to_the_ai() {
    let r = rich(COCOA);
    assert_eq!(
        r.marked(),
        "<p>Red <span id=\"1\">alert</span> and <u>line</u></p>\n<p></p>\n<p><b>End</b></p>"
    );
    let html = fill(
        &r,
        "<p>A <span id=\"1\">warning</span>, <u>underlined</u></p><p><b>Fin</b></p>",
    );
    assert_eq!(
        html,
        "<p class=\"p1\">A <span class=\"s1\">warning</span>, <span class=\"s2\">underlined</span></p>\
         <p class=\"p1\"><br></p><p class=\"p1\"><b>Fin</b></p>"
    );
}
#[test]
fn boxes_around_the_copy_are_kept() {
    // Google Docs wraps everything in a b that isn't bold; Gmail in divs.
    let r = rich(
        r#"<b style="font-weight:normal;" id="docs-internal-guid-1"><ul><li dir="ltr"><p dir="ltr"><span style="font-size:11pt;font-weight:400">one</span></p></li></ul></b>"#,
    );
    assert_eq!(r.marked(), "<ul><li>one</li></ul>");
    assert_eq!(
        fill(&r, "<ul><li>two</li></ul>"),
        r#"<b style="font-weight:normal;" id="docs-internal-guid-1"><ul><li dir="ltr"><p dir="ltr"><span style="font-size:11pt;font-weight:400">two</span></p></li></ul></b>"#
    );
    let r = rich("<div dir=\"ltr\"><div>Hi,</div><div><br></div><div>see <i>it</i></div></div>");
    assert_eq!(r.marked(), "<p>Hi,</p>\n<p></p>\n<p>see <i>it</i></p>");
    assert_eq!(
        fill(&r, "<p>Hello,</p>\n<p></p>\n<p>look at <i>it</i></p>"),
        "<div dir=\"ltr\"><div>Hello,</div><div><br></div><div>look at <i>it</i></div></div>"
    );
}
#[test]
fn tables_keep_their_shape() {
    let r = rich(
        "<table class=t><colgroup><col width=9></colgroup><thead><tr><th>Nme</th><th>Age</th></tr></thead><tbody><tr><td>Ann</td><td>4</td></tr></tbody></table>",
    );
    assert_eq!(r.text(), "Nme\tAge\nAnn\t4");
    let html = fill(&r, &r.marked().replace("Nme", "Name"));
    assert_eq!(
        html,
        "<table class=\"t\"><colgroup><col width=\"9\"></colgroup><tr><th>Name</th><th>Age</th></tr><tr><td>Ann</td><td>4</td></tr></table>"
    );
    assert!(r.fill(&r.marked().replace("<td>4</td>", "")).is_err());
}
#[test]
fn a_link_partly_bold_is_one_link() {
    let r = rich("<p><a href=\"u\">see <b>the</b> page</a> and <img src=\"p.png\" alt=\"👋\"></p>");
    assert_eq!(
        r.marked(),
        "<a id=\"1\">see <b>the</b> page</a> and <x id=\"2\">👋</x>"
    );
    assert_eq!(
        fill(
            &r,
            "Look: <a id=\"1\">open <b>the</b> page</a> <x id=\"2\"/>"
        ),
        "<p>Look: <a href=\"u\">open <b>the</b> page</a> <img src=\"p.png\" alt=\"👋\"></p>"
    );
}
#[test]
fn line_breaks_in_one_message_survive() {
    let r = rich("<div>one<br>two <b>x</b><br><br>three</div>");
    assert_eq!(r.marked(), "one<br/>two <b>x</b><br/><br/>three");
    let html = "<div>1<br>2 <b>x</b><br><br>3</div>";
    assert_eq!(fill(&r, "1<br/>2 <b>x</b><br><br/>3"), html);
    assert_eq!(fill(&r, "1\n2 <b>x</b>\n\n3"), html);
}
#[test]
fn paragraphs_alone_keep_their_blank_lines() {
    let r = rich("<p>one</p><p><br></p><p><br></p><p>two</p>");
    assert_eq!(r.text(), "one\n\n\ntwo");
    let html = "<p>1</p><p><br></p><p><br></p><p>2</p>";
    assert_eq!(fill(&r, "<p>1</p><p></p><p></p><p>2</p>"), html);
    assert_eq!(fill(&r, "<p>1</p>\n<p>2</p>"), html);
}
#[test]
fn copies_without_formatting_are_left_as_plain_text() {
    for plain in [
        "",
        "just words",
        "<meta charset='utf-8'><span style=\"color: rgb(0, 0, 0)\">one line</span>",
        "<p>one line</p>",
        "<div>one line<br></div>",
        "<img src=\"x.png\">",
        "<ul><li> </li></ul>",
    ] {
        assert!(Rich::read(plain).is_none(), "{plain}");
    }
    assert!(Rich::read(&"<div>".repeat(1000)).is_none());
    assert!(Rich::read(&"<ul><li>a".repeat(1000)).is_none_or(|r| r.marked().len() < 30_000));
    // Nothing that runs comes out again.
    let r = rich(
        "<p onclick=\"x()\">a <b>b</b><a href=\"javascript:x()\">c</a><script>y()</script></p>",
    );
    let html = r.fill(r.marked()).unwrap().0.html.unwrap();
    assert!(!html.contains("onclick") && !html.contains("javascript") && !html.contains("y()"));
}
#[test]
fn links_are_noticed() {
    assert!(linked("<p>a <b><a href='https://e.com'>b</a></b></p>"));
    assert!(!linked("<p>a <a name='x'>b</a> https://e.com</p>"));
}
#[test]
fn a_triple_click_adds_no_line() {
    let mut r = rich("<ol><li>second <em>item</em></li></ol><p><br></p>");
    assert!(r.trim() && !r.trim());
    assert_eq!(r.marked(), "<ol><li>second <i>item</i></li></ol>");
    assert!(!r.original().html.unwrap().contains("<p"));
}
#[test]
fn a_selection_that_stops_inside_a_table_is_known() {
    let table = "<table><tr><td>Paid</td><td>5</td></tr></table>";
    let cuts = |html: &str| rich(html).cuts_table();
    assert!(cuts(table));
    assert!(cuts(&format!("{table}<p>After</p>")));
    assert!(cuts(&format!("<p>Before</p>{table}")));
    assert!(!cuts(&format!("<p>Before</p>{table}<p>After</p>")));
    assert!(!cuts("<p>one <b>cell</b></p>"));
}
#[test]
fn a_table_read_as_one_character_is_kept() {
    let html = "<p>Our trip</p><table><tr><td>Hotel</td><td>4,200</td></tr></table><p>Book it</p>";
    let r = Rich::of(html, "Our trip\n\u{fffc}\nBook it").unwrap();
    assert_eq!(r.original().reads(), "Our trip\n\u{fffc}\nBook it");
    assert_eq!(r.text(), "Our trip\nHotel\t4,200\nBook it");
    let edit = r
        .fill(&r.marked().replace("Book it", "Book soon"))
        .unwrap()
        .0;
    assert_eq!(edit.reads(), "Our trip\n\u{fffc}\nBook soon");
    assert!(edit.text.contains("Hotel") && edit.html.unwrap().contains("<table>"));
    // The copy lacks one of the two objects.
    assert!(Rich::of(html, "Our trip\n\u{fffc}\n\u{fffc}\nBook it").is_none());
    assert!(Rich::of("<p>a <b>b</b></p>", "a \u{fffc}b").is_none());
}
#[test]
fn one_items_words_are_told_from_a_list() {
    assert!(rich("<ul><ul><li>recharge it</li></ul></ul>").one_item());
    assert!(!rich("<ul><li>recharge <b>it</b></li></ul>").one_item());
    assert!(!rich("<ul><li>recharge it</li><li>go</li></ul>").one_item());
}
#[test]
fn part_of_a_line_from_word_has_nothing_around_it() {
    let r = rich(
        "<html xmlns:w=\"urn:schemas-microsoft-com:office:word\"><head><meta name=Generator \
         content=\"Microsoft Word 15\"></head>\n\n<body lang=EN-IN style='word-wrap:break-word'>\n\
         <!--StartFragment--><span lang=EN-GB style='font-size:12.0pt'>second </span><i><span \
         lang=EN-GB style='font-size:12.0pt'>thing</span></i><!--EndFragment-->\n</body>\n\n</html>",
    );
    assert_eq!(r.text(), "second thing");
    assert_eq!(r.marked(), "second <i>thing</i>");
    // Nor does a line of the HTML ending between two words break the text's own line.
    let r = rich("<p><b>one</b>\n<i>two</i></p><pre><b>a</b>\n<i>b</i></pre>");
    assert_eq!(r.text(), "one two\na\nb");
}
