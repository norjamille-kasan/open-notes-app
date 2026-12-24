//! Markdown <-> Rune rich-text conversion.
//!
//! Notes live on GitHub as plain `.md` files. The editor is a rich
//! [`TextEdit`](rune::TextEdit) (inline marks + paragraph blocks), so this module is the
//! boundary between the two: [`from_markdown`] parses Markdown into the editor model and
//! [`to_markdown`] serializes the editor model back into clean, readable Markdown.

use rune::{Block, Mark, MarkRange, TextEdit};

/// Convert Markdown stored in a note into a rich `TextEdit` for the editor.
pub fn from_markdown(src: &str) -> TextEdit {
    let html = markdown_to_html(src);
    if html.is_empty() {
        return TextEdit::new("").rich();
    }
    let mut edit = TextEdit::from_html(&html).rich();
    // A freshly loaded note starts with its caret at the top, not at the end of the last block.
    edit.set_caret(0);
    edit
}

/// Serialize a rich `TextEdit` back into Markdown suitable for GitHub.
pub fn to_markdown(edit: &TextEdit) -> String {
    serialize_edit(edit)
}

// ---------------------------------------------------------------------------
// Rich model -> Markdown
// ---------------------------------------------------------------------------

#[derive(Clone, PartialEq, Eq, Default)]
struct Sig {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    code: bool,
    link: Option<String>,
    color: Option<String>,
}

impl Sig {
    fn is_empty(&self) -> bool {
        !self.bold
            && !self.italic
            && !self.underline
            && !self.strike
            && !self.code
            && self.link.is_none()
            && self.color.is_none()
    }
}

fn line_ranges(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0usize;
    for (i, b) in text.bytes().enumerate() {
        if b == b'\n' {
            out.push((start, i));
            start = i + 1;
        }
    }
    out.push((start, text.len()));
    if text.is_empty() {
        out.clear();
    }
    out
}

fn sig_at(marks: &[MarkRange], pos: usize, seg_start: usize, seg_end: usize) -> Sig {
    let mut sig = Sig::default();
    for m in marks {
        if m.start >= seg_end || m.end <= seg_start {
            continue;
        }
        match &m.mark {
            Mark::Bold => sig.bold = true,
            Mark::Italic => sig.italic = true,
            Mark::Underline => sig.underline = true,
            Mark::Strike => sig.strike = true,
            Mark::Code => sig.code = true,
            Mark::Link(u) => sig.link = Some(u.clone()),
            Mark::Color(c) => sig.color = Some(c.clone()),
            Mark::Pill(id) => {
                let _ = (pos, id);
            }
            _ => {}
        }
    }
    sig
}

fn render_line(edit: &TextEdit, start: usize, end: usize) -> String {
    let text = &edit.text;
    let marks = edit.marks();
    if start == end {
        return String::new();
    }
    let mut cuts: Vec<usize> = vec![start, end];
    for m in marks {
        if m.end <= start || m.start >= end {
            continue;
        }
        cuts.push(m.start.clamp(start, end));
        cuts.push(m.end.clamp(start, end));
    }
    cuts.sort_unstable();
    cuts.dedup();
    // Only keep cuts on char boundaries that came from marks/lines (the model guarantees they are).
    let mut runs: Vec<(usize, usize, Sig)> = Vec::new();
    for pair in cuts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a >= b || !text.is_char_boundary(a) || !text.is_char_boundary(b) {
            continue;
        }
        let sig = sig_at(marks, a, a, b);
        if let Some(last) = runs.last_mut()
            && last.2 == sig
            && last.1 == a
        {
            last.1 = b;
            continue;
        }
        runs.push((a, b, sig));
    }
    let mut out = String::new();
    for (a, b, sig) in runs {
        out.push_str(&render_run(&text[a..b], &sig));
    }
    out
}

fn render_run(raw: &str, sig: &Sig) -> String {
    if raw.is_empty() {
        return String::new();
    }
    if sig.code {
        return code_span(raw);
    }
    let lead_len = raw.len() - raw.trim_start().len();
    let trail_len = raw.len() - raw.trim_end().len();
    let lead = &raw[..lead_len];
    let trail = &raw[raw.len() - trail_len..];
    let core = &raw[lead_len..raw.len() - trail_len];
    if core.is_empty() {
        return raw.to_string();
    }
    let mut out = escape_text(core);
    if sig.bold {
        out = format!("**{out}**");
    }
    if sig.italic {
        out = format!("_{out}_");
    }
    if sig.underline {
        out = format!("<u>{out}</u>");
    }
    if sig.strike {
        out = format!("~~{out}~~");
    }
    if let Some(color) = &sig.color {
        out = format!("<span style=\"color:{color}\">{out}</span>");
    }
    if let Some(url) = &sig.link {
        out = format!("[{out}]({})", markdown_url(url));
    }
    let _ = sig.is_empty();
    format!("{lead}{out}{trail}")
}

fn code_span(raw: &str) -> String {
    let mut longest = 0usize;
    let mut cur = 0usize;
    for b in raw.bytes() {
        if b == b'`' {
            cur += 1;
            longest = longest.max(cur);
        } else {
            cur = 0;
        }
    }
    let fence = "`".repeat(longest + 1);
    let pad = raw.starts_with('`')
        || raw.ends_with('`')
        || (raw.starts_with(' ') && raw.ends_with(' ') && !raw.trim().is_empty());
    if pad {
        format!("{fence} {raw} {fence}")
    } else {
        format!("{fence}{raw}{fence}")
    }
}

fn markdown_url(url: &str) -> String {
    if url.is_empty() {
        return String::new();
    }
    let needs_wrap = url.contains([' ', ')', '(', '\n', '\t']);
    if needs_wrap {
        format!(
            "<{}>",
            url.replace(' ', "%20")
                .replace('(', "%28")
                .replace(')', "%29")
        )
    } else {
        url.to_string()
    }
}

fn escape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        if matches!(ch, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '~') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn escape_block_start(line: &str) -> String {
    let trimmed = line.trim_start();
    let lead_len = line.len() - trimmed.len();
    let lead = &line[..lead_len];
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() {
        return line.to_string();
    }
    let mut escape_at: Option<usize> = None;
    match bytes[0] {
        b'#' | b'>' | b'+' if bytes.len() == 1 || bytes[1] == b' ' || bytes[0] == b'>' => {
            escape_at = Some(0)
        }
        b'-' if bytes.len() == 1 || bytes[1] == b' ' || trimmed.starts_with("---") => {
            escape_at = Some(0)
        }
        b'=' if trimmed.starts_with("===") => escape_at = Some(0),
        b'0'..=b'9' => {
            let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
            if digits < bytes.len()
                && matches!(bytes[digits], b'.' | b')')
                && (digits + 1 == bytes.len() || bytes[digits + 1] == b' ')
            {
                escape_at = Some(digits);
            }
        }
        _ => {}
    }
    let Some(at) = escape_at else {
        return line.to_string();
    };
    format!("{}{}\\{}", lead, &trimmed[..at], &trimmed[at..])
}

fn serialize_edit(edit: &TextEdit) -> String {
    let text = edit.text.as_str();
    if text.is_empty() {
        return String::new();
    }
    let lines = line_ranges(text);
    if lines.is_empty() {
        return String::new();
    }
    let blocks = edit.blocks();
    let soft = edit.soft_breaks();
    let block_at = |i: usize| blocks.get(i).copied().unwrap_or(Block::Paragraph);
    let is_soft = |i: usize| soft.contains(&(i as u32));

    let mut chunks: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        let block = block_at(i);
        match block {
            Block::Code => {
                let mut code_lines = Vec::new();
                while i < lines.len() && block_at(i) == Block::Code {
                    let (s, e) = lines[i];
                    code_lines.push(&text[s..e]);
                    i += 1;
                }
                // A single trailing empty line inside a fence is dropped by the parser; keep the
                // fence body faithful and let it round-trip.
                chunks.push(format!("```\n{}\n```", code_lines.join("\n")));
            }
            Block::Rule => {
                chunks.push("---".to_string());
                i += 1;
            }
            Block::Heading(level) => {
                let level = level.clamp(1, 6) as usize;
                let (s, e) = lines[i];
                let inline = render_line(edit, s, e);
                chunks.push(format!("{} {}", "#".repeat(level), inline.trim()));
                i += 1;
            }
            Block::Quote => {
                let mut quote_lines = Vec::new();
                while i < lines.len() && block_at(i) == Block::Quote {
                    let (s, e) = lines[i];
                    let inline = render_line(edit, s, e);
                    quote_lines.push(format!("> {}", inline));
                    i += 1;
                }
                chunks.push(quote_lines.join("\n"));
            }
            Block::Bullet(_) | Block::Numbered(_) => {
                let mut list = String::new();
                let mut counters = [0u32; 4];
                while i < lines.len() {
                    let b = block_at(i);
                    if !matches!(b, Block::Bullet(_) | Block::Numbered(_)) {
                        break;
                    }
                    let (s, e) = lines[i];
                    let level = match b {
                        Block::Bullet(l) => l as usize,
                        Block::Numbered(l) => l as usize,
                        _ => 0,
                    }
                    .min(3);
                    let (indent, marker) = match b {
                        Block::Numbered(_) => {
                            for c in counters.iter_mut().skip(level + 1) {
                                *c = 0;
                            }
                            counters[level] = counters[level].saturating_add(1);
                            (level * 4, format!("{}. ", counters[level]))
                        }
                        _ => {
                            for c in counters.iter_mut().skip(level) {
                                *c = 0;
                            }
                            (level * 4, "- ".to_string())
                        }
                    };
                    let inline = render_line(edit, s, e);
                    if !list.is_empty() {
                        list.push('\n');
                    }
                    list.push_str(&" ".repeat(indent));
                    list.push_str(&marker);
                    list.push_str(&inline);
                    i += 1;
                }
                chunks.push(list);
            }
            Block::Paragraph => {
                // Paragraph with possible soft breaks (`Shift+Return`) written as Markdown hard
                // breaks: two trailing spaces before the newline.
                let (s, e) = lines[i];
                let rendered = render_line(edit, s, e);
                if rendered.trim().is_empty() && !is_soft(i) {
                    i += 1;
                    continue;
                }
                let mut para = escape_block_start(&rendered);
                i += 1;
                while i < lines.len() && is_soft(i) && block_at(i) == Block::Paragraph {
                    let (s, e) = lines[i];
                    let next = render_line(edit, s, e);
                    para.push_str("  \n");
                    para.push_str(&next);
                    i += 1;
                }
                chunks.push(para);
            }
        }
    }
    if chunks.is_empty() {
        return String::new();
    }
    let mut out = chunks.join("\n\n");
    out.push('\n');
    out
}

// ---------------------------------------------------------------------------
// Markdown -> HTML
// ---------------------------------------------------------------------------

fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

fn escape_html_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

fn is_ascii_punct(b: u8) -> bool {
    matches!(b, b'!'..=b'/' | b':'..=b'@' | b'['..=b'`' | b'{'..=b'~')
}

fn inline(src: &str) -> String {
    inline_depth(src, 0)
}

fn inline_depth(src: &str, depth: usize) -> String {
    if depth > 12 {
        return escape_html_text(src);
    }
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len() + 16);
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        match b {
            b'\\' if i + 1 < bytes.len() && is_ascii_punct(bytes[i + 1]) => {
                let ch = src[i + 1..].chars().next().unwrap_or('\\');
                out.push_str(&escape_html_text(&ch.to_string()));
                i += 1 + ch.len_utf8();
            }
            b'`' => {
                let run = bytes[i..].iter().take_while(|&&c| c == b'`').count();
                let fence = &src[i..i + run];
                if let Some(rel) = find_code_close(&src[i + run..], run) {
                    let content = &src[i + run..i + run + rel];
                    out.push_str("<code>");
                    out.push_str(&escape_html_text(content));
                    out.push_str("</code>");
                    i += run + rel + run;
                } else {
                    out.push_str(&escape_html_text(fence));
                    i += run;
                }
            }
            b'*' | b'_' | b'~' => {
                if b == b'~' && !(i + 1 < bytes.len() && bytes[i + 1] == b'~') {
                    out.push('~');
                    i += 1;
                    continue;
                }
                // `***text***` / `___text___`: bold + italic.
                if b != b'~' && i + 2 < bytes.len() && bytes[i + 1] == b && bytes[i + 2] == b {
                    let delim = &src[i..i + 3];
                    if let Some(close) = find_delim_close(&src[i + 3..], delim, b == b'_') {
                        let inner = &src[i + 3..i + 3 + close];
                        if !inner.is_empty() && !inner.starts_with(char::is_whitespace) {
                            out.push_str("<strong><em>");
                            out.push_str(&inline_depth(inner, depth + 1));
                            out.push_str("</em></strong>");
                            i += 3 + close + 3;
                            continue;
                        }
                    }
                }
                let double = b == b'~' || (i + 1 < bytes.len() && bytes[i + 1] == b);
                let delim_len = if double { 2 } else { 1 };
                if b == b'_' {
                    let before_word = i > 0 && (bytes[i - 1] as char).is_alphanumeric();
                    let after = src[i + delim_len..].chars().next();
                    let after_space = after.is_none_or(|c| c.is_whitespace());
                    if before_word || after_space {
                        out.push_str(&escape_html_text(&src[i..i + delim_len]));
                        i += delim_len;
                        continue;
                    }
                }
                let delim = &src[i..i + delim_len];
                if let Some(close) = find_delim_close(&src[i + delim_len..], delim, b == b'_') {
                    let inner = &src[i + delim_len..i + delim_len + close];
                    if !inner.is_empty() && !inner.starts_with(char::is_whitespace) {
                        let (open, end) = match (b, delim_len) {
                            (b'~', _) => ("<del>", "</del>"),
                            (_, 2) => ("<strong>", "</strong>"),
                            _ => ("<em>", "</em>"),
                        };
                        out.push_str(open);
                        out.push_str(&inline_depth(inner, depth + 1));
                        out.push_str(end);
                        i += delim_len + close + delim_len;
                        continue;
                    }
                }
                out.push_str(&escape_html_text(delim));
                i += delim_len;
            }
            b'[' => {
                if let Some((label_end, url, consumed)) = parse_link(&src[i..]) {
                    let label = &src[i + 1..i + label_end];
                    out.push_str("<a href=\"");
                    out.push_str(&escape_html(&url));
                    out.push_str("\">");
                    out.push_str(&inline_depth(label, depth + 1));
                    out.push_str("</a>");
                    i += consumed;
                } else {
                    out.push('[');
                    i += 1;
                }
            }
            b'<' => {
                let rest = &src[i..];
                let lower = rest.to_ascii_lowercase();
                if lower.starts_with("<u>")
                    && let Some(pos) = lower[3..].find("</u>")
                {
                    let inner = &rest[3..3 + pos];
                    out.push_str("<u>");
                    out.push_str(&inline_depth(inner, depth + 1));
                    out.push_str("</u>");
                    i += 3 + pos + 4;
                    continue;
                }
                if lower.starts_with("<br>") {
                    out.push_str("<br>");
                    i += 4;
                    continue;
                }
                if lower.starts_with("<br/>") {
                    out.push_str("<br>");
                    i += 5;
                    continue;
                }
                if lower.starts_with("<br />") {
                    out.push_str("<br>");
                    i += 6;
                    continue;
                }
                out.push_str("&lt;");
                i += 1;
            }
            b'&' => {
                out.push_str("&amp;");
                i += 1;
            }
            b'>' => {
                out.push_str("&gt;");
                i += 1;
            }
            _ => {
                let ch = src[i..].chars().next().unwrap_or('\u{fffd}');
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    out
}

fn find_code_close(rest: &str, run: usize) -> Option<usize> {
    let bytes = rest.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let n = bytes[i..].iter().take_while(|&&c| c == b'`').count();
            if n == run {
                return Some(i);
            }
            i += n;
        } else {
            i += 1;
        }
    }
    None
}

fn find_delim_close(rest: &str, delim: &str, underscore: bool) -> Option<usize> {
    let bytes = rest.as_bytes();
    let d0 = delim.as_bytes()[0];
    let dlen = delim.len();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' {
            i += 2;
            continue;
        }
        if b == b'`' {
            let run = bytes[i..].iter().take_while(|&&c| c == b'`').count();
            if let Some(rel) = find_code_close(&rest[i + run..], run) {
                i += run + rel + run;
                continue;
            }
            i += run;
            continue;
        }
        if b == d0 && i + dlen <= bytes.len() && &bytes[i..i + dlen] == delim.as_bytes() {
            // For single `*`, don't close on the first star of a `**` run unless this is `**`.
            if dlen == 1 && b == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                i += 2;
                continue;
            }
            if underscore {
                let after = rest[i + dlen..].chars().next();
                if after.is_some_and(|c| c.is_alphanumeric()) {
                    i += dlen;
                    continue;
                }
            }
            let inner_end = i;
            if inner_end > 0 && !rest[..inner_end].ends_with(char::is_whitespace) {
                return Some(i);
            }
            return None;
        }
        i += 1;
    }
    None
}

/// Returns `(label_end_offset_in_slice, url, consumed_bytes)` for `[label](url)`.
fn parse_link(slice: &str) -> Option<(usize, String, usize)> {
    let bytes = slice.as_bytes();
    if bytes.first() != Some(&b'[') {
        return None;
    }
    let mut i = 1usize;
    let mut depth = 1usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'`' => {
                let run = bytes[i..].iter().take_while(|&&c| c == b'`').count();
                if let Some(rel) = find_code_close(&slice[i + run..], run) {
                    i += run + rel + run;
                } else {
                    i += run;
                }
            }
            b'[' => {
                depth += 1;
                i += 1;
            }
            b']' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
                i += 1;
            }
            _ => i += char_len(bytes[i]),
        }
    }
    if i >= bytes.len() || depth != 0 {
        return None;
    }
    let label_end = i;
    if bytes.get(i + 1) != Some(&b'(') {
        return None;
    }
    let mut j = i + 2;
    let mut url = String::new();
    if bytes.get(j) == Some(&b'<') {
        j += 1;
        let start = j;
        while j < bytes.len() && bytes[j] != b'>' {
            if bytes[j] == b'\\' {
                j += 1;
            }
            j += 1;
        }
        if j >= bytes.len() {
            return None;
        }
        url.push_str(&unescape_md(&slice[start..j]));
        j += 1;
        if bytes.get(j) != Some(&b')') {
            return None;
        }
        j += 1;
    } else {
        let start = j;
        let mut parens = 0usize;
        while j < bytes.len() {
            match bytes[j] {
                b'(' => {
                    parens += 1;
                    j += 1;
                }
                b')' => {
                    if parens == 0 {
                        break;
                    }
                    parens -= 1;
                    j += 1;
                }
                b'\\' => j += 2,
                b' ' | b'\t' => break,
                _ => j += char_len(bytes[j]),
            }
        }
        if j >= bytes.len() || bytes[j] != b')' {
            // Allow whitespace before the closing paren (optional title is ignored).
            while j < bytes.len() && bytes[j] != b')' && bytes[j] != b'\n' {
                if bytes[j] == b'"' || bytes[j] == b'\'' {
                    break;
                }
                j += char_len(bytes[j]);
            }
            if j >= bytes.len() || bytes[j] != b')' {
                return None;
            }
        }
        url.push_str(&unescape_md(&slice[start..j]));
        if bytes[j] == b')' {
            j += 1;
        }
    }
    Some((label_end, url.replace("%20", " "), j))
}

fn char_len(b: u8) -> usize {
    if b < 0x80 {
        1
    } else if b >= 0xF0 {
        4
    } else if b >= 0xE0 {
        3
    } else if b >= 0xC0 {
        2
    } else {
        1
    }
}

fn unescape_md(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else {
            out.push(c);
        }
    }
    out
}

struct ListItem<'a> {
    indent: usize,
    ordered: bool,
    text: &'a str,
}

fn parse_list_item(line: &str) -> Option<(usize, bool, &str)> {
    let mut indent = 0usize;
    let mut byte = 0usize;
    for ch in line.chars() {
        match ch {
            ' ' => {
                indent += 1;
                byte += 1;
            }
            '\t' => {
                indent += 4;
                byte += 1;
            }
            _ => break,
        }
    }
    let rest = &line[byte..];
    let bytes = rest.as_bytes();
    if bytes.len() >= 2
        && matches!(bytes[0], b'-' | b'*' | b'+')
        && (bytes[1] == b' ' || bytes[1] == b'\t')
    {
        let text = rest[1..].trim_start();
        return Some((indent, false, text));
    }
    let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
    if (1..=9).contains(&digits)
        && digits + 1 < bytes.len()
        && matches!(bytes[digits], b'.' | b')')
        && (bytes[digits + 1] == b' ' || bytes[digits + 1] == b'\t')
    {
        let text = rest[digits + 1..].trim_start();
        return Some((indent, true, text));
    }
    None
}

fn is_rule_line(trimmed: &str) -> bool {
    let compact: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.len() < 3 {
        return false;
    }
    let first = compact.as_bytes()[0];
    matches!(first, b'-' | b'*' | b'_') && compact.bytes().all(|b| b == first)
}

fn is_fence(line: &str) -> Option<(u8, usize)> {
    let trimmed = line.trim_start();
    let bytes = trimmed.as_bytes();
    let ch = *bytes.first()?;
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let n = bytes.iter().take_while(|&&b| b == ch).count();
    (n >= 3).then_some((ch, n))
}

fn is_block_start(line: &str) -> bool {
    let trimmed = line.trim_start();
    if trimmed.is_empty() {
        return true;
    }
    if is_fence(line).is_some() || is_rule_line(trimmed) || parse_list_item(line).is_some() {
        return true;
    }
    if trimmed.starts_with('>') {
        return true;
    }
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    (1..=6).contains(&hashes) && (trimmed.len() == hashes || trimmed.as_bytes()[hashes] == b' ')
}

fn markdown_to_html(src: &str) -> String {
    let normalized = src.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start();
        if trimmed.trim().is_empty() {
            i += 1;
            continue;
        }
        // Fenced code block.
        if let Some((fence_ch, fence_len)) = is_fence(line) {
            i += 1;
            let mut code = Vec::new();
            while i < lines.len() {
                let t = lines[i].trim_start();
                let close = t.as_bytes();
                if close.len() >= fence_len
                    && close.iter().take(fence_len).all(|&b| b == fence_ch)
                    && t.trim_end().bytes().all(|b| b == fence_ch)
                {
                    i += 1;
                    break;
                }
                code.push(lines[i]);
                i += 1;
            }
            out.push_str("<pre><code>");
            out.push_str(&escape_html(&code.join("\n")));
            out.push_str("</code></pre>");
            continue;
        }
        // Horizontal rule.
        if is_rule_line(trimmed) {
            out.push_str("<hr>");
            i += 1;
            continue;
        }
        // Heading.
        let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hashes)
            && (trimmed.len() == hashes || trimmed.as_bytes()[hashes] == b' ')
        {
            let level = hashes.min(6);
            let text = trimmed[hashes..].trim();
            out.push_str(&format!("<h{level}>{}</h{level}>", inline(text)));
            i += 1;
            continue;
        }
        // Blockquote.
        if trimmed.starts_with('>') {
            out.push_str("<blockquote>");
            while i < lines.len() {
                let t = lines[i].trim_start();
                let Some(rest) = t.strip_prefix('>') else {
                    break;
                };
                let rest = rest.strip_prefix(' ').unwrap_or(rest);
                if !rest.trim().is_empty() {
                    out.push_str("<p>");
                    out.push_str(&inline(rest));
                    out.push_str("</p>");
                }
                i += 1;
            }
            out.push_str("</blockquote>");
            continue;
        }
        // List.
        if let Some((indent, ordered, text)) = parse_list_item(line) {
            let mut items: Vec<ListItem> = vec![ListItem {
                indent,
                ordered,
                text,
            }];
            i += 1;
            while i < lines.len() {
                if lines[i].trim().is_empty() {
                    break;
                }
                if let Some((ind, ord, txt)) = parse_list_item(lines[i]) {
                    items.push(ListItem {
                        indent: ind,
                        ordered: ord,
                        text: txt,
                    });
                    i += 1;
                } else {
                    break;
                }
            }
            out.push_str(&render_list_html(&items));
            continue;
        }
        // Paragraph.
        let mut para = String::new();
        while i < lines.len() {
            let l = lines[i];
            if l.trim().is_empty() {
                break;
            }
            if !para.is_empty() && is_block_start(l) {
                break;
            }
            let mut content = l.trim_start();
            let mut hard_break = false;
            let raw_trailing_spaces = content.len() - content.trim_end_matches(' ').len();
            if raw_trailing_spaces >= 2 {
                hard_break = true;
                content = content.trim_end();
            } else if content.trim_end().ends_with('\\') && !content.trim_end().ends_with("\\\\") {
                hard_break = true;
                content = content.trim_end();
                content = &content[..content.len() - 1];
            } else {
                content = content.trim_end();
            }
            if !para.is_empty() && !para.ends_with("<br>") {
                para.push(' ');
            }
            para.push_str(&inline(content));
            if hard_break {
                para.push_str("<br>");
            }
            i += 1;
        }
        if !para.is_empty() {
            out.push_str("<p>");
            out.push_str(&para);
            out.push_str("</p>");
        }
    }
    out
}

fn render_list_html(items: &[ListItem]) -> String {
    let mut out = String::new();
    let mut stack: Vec<(usize, bool)> = Vec::new();
    for item in items {
        if stack.is_empty() {
            open_list(&mut out, item.ordered);
            stack.push((item.indent, item.ordered));
            out.push_str("<li>");
            out.push_str(&inline(item.text));
            continue;
        }
        while stack
            .last()
            .is_some_and(|&(indent, _)| item.indent < indent)
        {
            out.push_str("</li>");
            let (_, ordered) = stack.pop().unwrap();
            out.push_str(if ordered { "</ol>" } else { "</ul>" });
        }
        let Some(&(top_indent, top_ordered)) = stack.last() else {
            open_list(&mut out, item.ordered);
            stack.push((item.indent, item.ordered));
            out.push_str("<li>");
            out.push_str(&inline(item.text));
            continue;
        };
        if item.indent > top_indent {
            open_list(&mut out, item.ordered);
            stack.push((item.indent, item.ordered));
            out.push_str("<li>");
            out.push_str(&inline(item.text));
        } else if item.ordered != top_ordered {
            out.push_str("</li>");
            out.push_str(if top_ordered { "</ol>" } else { "</ul>" });
            stack.pop();
            open_list(&mut out, item.ordered);
            stack.push((item.indent, item.ordered));
            out.push_str("<li>");
            out.push_str(&inline(item.text));
        } else {
            out.push_str("</li><li>");
            out.push_str(&inline(item.text));
        }
    }
    while let Some((_, ordered)) = stack.pop() {
        out.push_str("</li>");
        out.push_str(if ordered { "</ol>" } else { "</ul>" });
    }
    out
}

fn open_list(out: &mut String, ordered: bool) {
    out.push_str(if ordered { "<ol>" } else { "<ul>" });
}

#[cfg(test)]
#[path = "markdown_tests.rs"]
mod tests;
