//! Kotak kode bergaya editor: label, nomor baris, warna sintaks, dan diff.
use crate::logo::Theme;
use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

const KEYWORDS: &[&str] = &[
    "as",
    "async",
    "await",
    "bool",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "def",
    "default",
    "do",
    "done",
    "echo",
    "elif",
    "else",
    "enum",
    "esac",
    "export",
    "extends",
    "false",
    "fi",
    "final",
    "fn",
    "for",
    "from",
    "func",
    "function",
    "if",
    "impl",
    "import",
    "in",
    "interface",
    "let",
    "local",
    "match",
    "mod",
    "mut",
    "new",
    "nil",
    "None",
    "null",
    "package",
    "pass",
    "private",
    "pub",
    "public",
    "return",
    "self",
    "static",
    "struct",
    "super",
    "switch",
    "then",
    "this",
    "throw",
    "trait",
    "True",
    "False",
    "true",
    "try",
    "type",
    "use",
    "var",
    "void",
    "while",
    "with",
    "yield",
    "SELECT",
    "FROM",
    "WHERE",
    "INSERT",
    "UPDATE",
    "DELETE",
    "JOIN",
];

struct Palette {
    keyword: Color,
    string: Color,
    number: Color,
    comment: Color,
    added: Color,
    removed: Color,
}

fn palette(t: Theme) -> Palette {
    let (string, number, comment, added, removed) = if t.is_light() {
        (
            (20, 110, 50),
            (150, 80, 0),
            (110, 110, 110),
            (15, 105, 40),
            (170, 30, 40),
        )
    } else {
        (
            (152, 195, 121),
            (229, 165, 100),
            (125, 130, 140),
            (130, 210, 130),
            (240, 120, 125),
        )
    };
    let rgb = |c: (u8, u8, u8)| Color::Rgb(c.0, c.1, c.2);
    Palette {
        keyword: t.accent,
        string: rgb(string),
        number: rgb(number),
        comment: rgb(comment),
        added: rgb(added),
        removed: rgb(removed),
    }
}

/// Pewarnaan per baris; `block` menyimpan status komentar multi-baris.
fn highlight(line: &str, lang: &str, t: Theme, block: &mut Option<&'static str>) -> Vec<(char, Style)> {
    let p = palette(t);
    let base = Style::default().fg(t.text_color()).bg(t.panel);
    let comment = base.fg(p.comment).add_modifier(Modifier::ITALIC);
    let chars: Vec<char> = line.chars().collect();
    let starts = |i: usize, s: &str| s.chars().enumerate().all(|(n, c)| chars.get(i + n) == Some(&c));
    let hash = matches!(
        lang,
        "py" | "python" | "sh" | "bash" | "shell" | "toml" | "yaml" | "yml" | "rb"
    );
    let dashes = matches!(lang, "sql" | "lua");
    let slashes = !hash && !dashes && !matches!(lang, "" | "text" | "txt" | "md" | "html" | "xml" | "css" | "json");
    let prose = matches!(lang, "" | "text" | "txt" | "md");
    let mut out = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        if let Some(end) = *block {
            if starts(i, end) {
                out.extend(end.chars().map(|c| (c, comment)));
                i += end.len();
                *block = None;
            } else {
                out.push((chars[i], comment));
                i += 1;
            }
            continue;
        }
        let c = chars[i];
        let open = if !hash && !prose && starts(i, "/*") {
            Some("*/")
        } else if starts(i, "<!--") {
            Some("-->")
        } else {
            None
        };
        if open.is_some() {
            *block = open;
            continue;
        }
        if (slashes && starts(i, "//")) || (hash && c == '#') || (dashes && starts(i, "--")) {
            out.extend(chars[i..].iter().map(|&c| (c, comment)));
            break;
        }
        // Di Rust `'a` adalah lifetime, bukan awal string.
        let quote = !prose && (c == '"' || c == '`' || (c == '\'' && !matches!(lang, "rs" | "rust")));
        if quote {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != c {
                j += if chars[j] == '\\' { 2 } else { 1 };
            }
            if j < chars.len() {
                out.extend(chars[i..=j].iter().map(|&c| (c, base.fg(p.string))));
                i = j + 1;
                continue;
            }
        }
        if !prose && (c.is_alphanumeric() || c == '_') {
            let j = (i..chars.len())
                .find(|&j| !(chars[j].is_alphanumeric() || chars[j] == '_'))
                .unwrap_or(chars.len());
            let word: String = chars[i..j].iter().collect();
            let tag = matches!(lang, "html" | "xml" | "jsx" | "tsx")
                && i > 0
                && (chars[i - 1] == '<' || (chars[i - 1] == '/' && i > 1 && chars[i - 2] == '<'));
            let style = if tag || KEYWORDS.contains(&word.as_str()) {
                base.fg(p.keyword).add_modifier(Modifier::BOLD)
            } else if c.is_ascii_digit() {
                base.fg(p.number)
            } else {
                base
            };
            out.extend(word.chars().map(|c| (c, style)));
            i = j;
            continue;
        }
        out.push((c, base));
        i += 1;
    }
    out
}

fn cols(s: &str) -> usize {
    Span::raw(s).width()
}

/// Gambar satu kotak. `lang == "diff"` mewarnai baris `+` dan `-` tanpa nomor baris.
pub fn panel(
    label: &str,
    lang: &str,
    lines: &[String],
    first: usize,
    width: usize,
    t: Theme,
    more: usize,
) -> Vec<Line<'static>> {
    let p = palette(t);
    let edge = Style::default().fg(Color::DarkGray).bg(t.panel);
    let diff = lang == "diff";
    let digits = (first + lines.len()).to_string().len();
    let gutter = if diff { 0 } else { digits + 3 };
    let inner = width.saturating_sub(4).max(gutter + 4);
    let room = inner - gutter;

    let mut title = String::new();
    for c in label.chars().rev() {
        // Path panjang dipotong dari depan agar nama file tetap terlihat.
        if cols(&title) + 2 >= inner {
            break;
        }
        title.insert(0, c);
    }
    let mut out = vec![Line::from(vec![
        Span::styled("╭─", edge),
        Span::styled(format!(" {title} "), edge.fg(t.accent).add_modifier(Modifier::BOLD)),
        Span::styled(format!("{}╮", "─".repeat(inner.saturating_sub(cols(&title) + 1))), edge),
    ])];
    let mut block = None;
    for (n, line) in lines.iter().enumerate() {
        let pieces = if diff {
            let color = match line.chars().next() {
                Some('+') => p.added,
                Some('-') => p.removed,
                _ => p.comment,
            };
            line.chars()
                .map(|c| (c, Style::default().fg(color).bg(t.panel)))
                .collect()
        } else {
            highlight(line, lang, t, &mut block)
        };
        // Baris kode dipotong tepat di tepi supaya indentasi tidak berubah.
        let mut rows: Vec<(Vec<Span<'static>>, usize)> = vec![(Vec::new(), 0)];
        for (c, style) in pieces {
            let w = cols(c.encode_utf8(&mut [0; 4]));
            if rows.last().is_some_and(|r| r.1 + w > room) {
                rows.push((Vec::new(), 0));
            }
            if let Some(row) = rows.last_mut() {
                match row.0.last_mut() {
                    Some(s) if s.style == style => s.content.to_mut().push(c),
                    _ => row.0.push(Span::styled(c.to_string(), style)),
                }
                row.1 += w;
            }
        }
        for (part, (spans, used)) in rows.into_iter().enumerate() {
            let mut row = vec![Span::styled("│ ", edge)];
            if !diff {
                let number = if part == 0 {
                    (first + n).to_string()
                } else {
                    String::new()
                };
                row.push(Span::styled(format!("{number:>digits$} │ "), edge));
            }
            row.extend(spans);
            let fill = " ".repeat(room.saturating_sub(used));
            row.push(Span::styled(format!("{fill} │"), edge));
            out.push(Line::from(row));
        }
    }
    let foot = if more > 0 {
        format!(" +{more} baris (Ctrl+O) ")
    } else {
        String::new()
    };
    let rule = "─".repeat((inner + 2).saturating_sub(cols(&foot)));
    out.push(Line::styled(format!("╰{rule}{foot}╯"), edge));
    out
}

/// Bahasa ditebak dari ekstensi file.
pub fn lang_of(path: &str) -> &str {
    path.rsplit_once('.').map_or("", |(_, ext)| ext)
}
