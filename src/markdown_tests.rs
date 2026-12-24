use super::*;
use rune::{Block, Mark, TextEdit};

fn roundtrip(edit: &TextEdit) -> (String, TextEdit) {
    let md = to_markdown(edit);
    let back = from_markdown(&md);
    (md, back)
}

#[test]
fn rich_document_survives_markdown_roundtrip() {
    let src = concat!(
        "<h1>Big title</h1>",
        "<p>Hello <strong>bold</strong>, <em>italic</em>, <code>code()</code>, ",
        "<a href=\"https://example.com/a\">a link</a>, <s>struck</s> and <u>underlined</u>.</p>",
        "<h2>Second</h2>",
        "<ul><li>first</li><li>second<ul><li>nested</li></ul></li></ul>",
        "<ol><li>one</li><li>two</li></ol>",
        "<blockquote><p>A quote</p></blockquote>",
        "<pre><code>let x = 1;\nlet y = 2;</code></pre>",
        "<p>Last paragraph.</p>",
    );
    let edit = TextEdit::from_html(src).rich();
    let (md, back) = roundtrip(&edit);
    assert!(md.contains("# Big title"), "heading in markdown:\n{md}");
    assert!(md.contains("**bold**"), "bold in markdown:\n{md}");
    assert!(md.contains("_italic_"), "italic in markdown:\n{md}");
    assert!(md.contains("`code()`"), "code in markdown:\n{md}");
    assert!(
        md.contains("[a link](https://example.com/a)"),
        "link in markdown:\n{md}"
    );
    assert!(md.contains("~~struck~~"), "strike in markdown:\n{md}");
    assert!(
        md.contains("<u>underlined</u>"),
        "underline in markdown:\n{md}"
    );
    assert!(md.contains("- second\n    - nested"), "nested list:\n{md}");
    assert!(md.contains("1. one\n2. two"), "numbered list:\n{md}");
    assert!(md.contains("> A quote"), "quote:\n{md}");
    assert!(
        md.contains("```\nlet x = 1;\nlet y = 2;\n```"),
        "code fence:\n{md}"
    );

    assert_eq!(back.text, edit.text, "plain text preserved");
    assert_eq!(back.blocks(), edit.blocks(), "blocks preserved");
    let md2 = to_markdown(&back);
    assert_eq!(md, md2, "markdown is stable after a second pass");
    let has = |edit: &TextEdit, want: &Mark| edit.marks().iter().any(|m| m.mark == *want);
    assert!(has(&back, &Mark::Bold));
    assert!(has(&back, &Mark::Italic));
    assert!(has(&back, &Mark::Code));
    assert!(has(&back, &Mark::Strike));
    assert!(has(&back, &Mark::Underline));
}

#[test]
fn plain_text_special_characters_are_escaped_and_restored() {
    let raw = "2 * 3 = 6, snake_case, [brackets], <tags> and ~tilde~ plus backtick `";
    let edit = TextEdit::new(raw).rich();
    let (md, back) = roundtrip(&edit);
    assert!(md.contains("\\*"), "stars escaped:\n{md}");
    assert!(md.contains("snake\\_case"), "underscores escaped:\n{md}");
    assert_eq!(back.text, raw);
    assert_eq!(to_markdown(&back), md);
}

#[test]
fn bolding_a_word_keeps_spacing_outside_the_delimiters() {
    let mut edit = TextEdit::new("hello world").rich();
    edit.set_selection(0, 6);
    edit.toggle_mark(Mark::Bold);
    let (md, back) = roundtrip(&edit);
    assert_eq!(md, "**hello** world\n");
    assert_eq!(back.text, "hello world");
    assert!(back.marks().iter().any(|m| m.mark == Mark::Bold));
    assert_eq!(to_markdown(&back), md);
}

#[test]
fn paragraph_that_looks_like_a_block_stays_text() {
    for raw in [
        "# not a heading",
        "- not a list",
        "1. not a list",
        "> not a quote",
    ] {
        let edit = TextEdit::new(raw).rich();
        let (md, back) = roundtrip(&edit);
        assert_eq!(back.text, raw, "roundtrip for {raw:?}:\n{md}");
        assert_eq!(
            back.blocks(),
            &[Block::Paragraph],
            "stays a paragraph for {raw:?}"
        );
        assert_eq!(to_markdown(&back), md);
    }
}

#[test]
fn hand_written_markdown_loads_into_blocks_and_marks() {
    let src = concat!(
        "## Heading\n\n",
        "Some **bold** and _italic_ text with a [link](https://example.org).\n\n",
        "- one\n  - two\n    - three\n",
        "1. first\n2. second\n\n",
        "> remember this\n\n",
        "```rust\nfn main() {}\n```\n",
    );
    let edit = from_markdown(src);
    assert!(edit.text.contains("Heading"));
    assert!(edit.text.contains("bold"));
    assert!(
        edit.blocks().contains(&Block::Heading(2)),
        "heading blocks: {:?}",
        edit.blocks()
    );
    assert!(edit.blocks().contains(&Block::Bullet(0)));
    assert!(edit.blocks().contains(&Block::Bullet(1)));
    assert!(edit.blocks().contains(&Block::Numbered(0)));
    assert!(edit.blocks().contains(&Block::Quote));
    assert!(edit.blocks().contains(&Block::Code));
    assert!(edit.marks().iter().any(|m| m.mark == Mark::Bold));
    assert!(edit.marks().iter().any(|m| m.mark == Mark::Italic));
    assert!(
        edit.marks()
            .iter()
            .any(|m| matches!(&m.mark, Mark::Link(u) if u == "https://example.org"))
    );
    let md = to_markdown(&edit);
    let again = from_markdown(&md);
    assert_eq!(again.blocks(), edit.blocks(), "blocks stable:\n{md}");
    assert_eq!(to_markdown(&again), md);
}

#[test]
fn empty_note_is_empty_markdown() {
    let edit = from_markdown("");
    assert_eq!(edit.text, "");
    assert_eq!(to_markdown(&edit), "");
    let empty = TextEdit::new("").rich();
    assert_eq!(to_markdown(&empty), "");
}

#[test]
fn soft_breaks_serialize_as_markdown_hard_breaks() {
    let src = "<p>line one<br>line two</p>";
    let edit = TextEdit::from_html(src).rich();
    let md = to_markdown(&edit);
    assert!(
        md.contains("line one  \nline two"),
        "hard break in markdown:\n{md}"
    );
    let back = from_markdown(&md);
    assert_eq!(back.text, "line one\nline two");
    assert_eq!(back.soft_breaks(), edit.soft_breaks());
}
