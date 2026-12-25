//! Tampilan percakapan: bubble chat yang dibungkus sendiri agar scroll-nya tepat.
use crate::{
    app::{Entry, EntryKind},
    bubble, code,
    logo::Theme,
};
use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

const TOOL_PREVIEW: usize = 5;
const CODE_PREVIEW: usize = 12;

enum Segment<'a> {
    Text(&'a str),
    Code { lang: String, lines: Vec<String> },
}

/// Pisahkan balasan menjadi teks dan blok ``` (yang belum ditutup tetap dianggap kode).
fn segments(text: &str) -> Vec<Segment<'_>> {
    let mut out = Vec::new();
    let mut code: Option<(String, Vec<String>, usize)> = None;
    let (mut start, mut pos) = (0, 0);
    for raw in text.split_inclusive('\n') {
        let trimmed = raw.trim();
        match &mut code {
            None if trimmed.starts_with("```") => {
                out.push(Segment::Text(&text[start..pos]));
                let lang = trimmed.trim_start_matches('`').split_whitespace().next().unwrap_or("");
                let indent = raw.len() - raw.trim_start().len();
                code = Some((lang.to_lowercase(), Vec::new(), indent));
            }
            Some(_) if trimmed == "```" => {
                if let Some((lang, lines, _)) = code.take() {
                    out.push(Segment::Code { lang, lines });
                }
                start = pos + raw.len();
            }
            Some((_, lines, indent)) => {
                // Blok di dalam daftar ikut menjorok; indentasi pagarnya dibuang.
                let cut = raw.len() - raw.trim_start_matches(' ').len();
                lines.push(clean(raw[cut.min(*indent)..].trim_end_matches(['\n', '\r'])));
            }
            None => {}
        }
        pos += raw.len();
    }
    match code {
        Some((lang, lines, _)) => out.push(Segment::Code { lang, lines }),
        None => out.push(Segment::Text(&text[start..])),
    }
    out.retain(|s| !matches!(s, Segment::Text(t) if t.trim().is_empty()));
    out
}

/// Kotak kode untuk hasil tool baca/tulis/edit; `None` bila bukan salah satunya.
fn tool_code(name: &str, text: &str, expand: bool, width: usize, t: Theme) -> Option<Vec<Line<'static>>> {
    let (head, rest) = text.split_once('\n')?;
    let mut first = 1;
    let (label, lang, lines) = if name.ends_with("read_file") {
        let path = head.strip_prefix("file: ")?;
        let lines: Vec<String> = rest
            .lines()
            .enumerate()
            .map(|(i, l)| {
                let (number, body) = l.split_once(" | ").unwrap_or(("", l));
                if i == 0 {
                    first = number.trim().parse().unwrap_or(1);
                }
                clean(body)
            })
            .collect();
        (path.to_string(), code::lang_of(path).to_string(), lines)
    } else if name.ends_with("write_file") || name.ends_with("edit_file") {
        let (fence, body) = rest.split_once('\n')?;
        let (lang, path) = fence.strip_prefix("```")?.split_once(' ')?;
        let body = body.strip_suffix("\n```")?;
        (
            path.to_string(),
            lang.to_string(),
            body.split('\n').map(clean).collect(),
        )
    } else {
        return None;
    };
    let limit = if expand {
        lines.len()
    } else {
        lines.len().min(CODE_PREVIEW)
    };
    let more = lines.len() - limit;
    Some(code::panel(&label, &lang, &lines[..limit], first, width, t, more))
}

fn cols(s: &str) -> usize {
    Span::raw(s).width()
}

/// Buang escape ANSI, tab, dan karakter yang merusak perataan bubble.
fn clean(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => {
                if chars.next_if_eq(&'[').is_some() {
                    for d in chars.by_ref() {
                        if d.is_ascii_alphabetic() {
                            break;
                        }
                    }
                }
            }
            '\t' => out.push_str("    "),
            '\u{fe0f}' | '\u{200d}' => {}
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

type Piece = (char, Style);

/// Bungkus per kata; kata yang lebih panjang dari baris dipotong.
fn wrap(pieces: &[Piece], width: usize) -> Vec<Vec<Piece>> {
    let w = |c: char| cols(c.encode_utf8(&mut [0; 4]));
    let mut rows = vec![Vec::new()];
    let mut used = 0;
    for (i, &(c, st)) in pieces.iter().enumerate() {
        if c != ' ' && i > 0 && pieces[i - 1].0 == ' ' {
            let word: usize = pieces[i..].iter().take_while(|p| p.0 != ' ').map(|p| w(p.0)).sum();
            if used > 0 && used + word > width && word <= width {
                rows.push(Vec::new());
                used = 0;
            }
        }
        if used + w(c) > width {
            rows.push(Vec::new());
            used = 0;
            if c == ' ' {
                continue;
            }
        }
        if let Some(row) = rows.last_mut() {
            row.push((c, st));
        }
        used += w(c);
    }
    rows
}

fn spans(row: Vec<Piece>) -> Vec<Span<'static>> {
    let mut out: Vec<Span> = Vec::new();
    for (c, st) in row {
        match out.last_mut() {
            Some(last) if last.style == st => last.content.to_mut().push(c),
            _ => out.push(Span::styled(c.to_string(), st)),
        }
    }
    out
}

/// `**tebal**` dan `` `kode` `` di dalam satu baris.
fn inline(text: &str, base: Style, code: Style) -> Vec<Piece> {
    let chars: Vec<char> = text.chars().collect();
    let (mut out, mut bold, mut mono, mut i) = (Vec::new(), false, false, 0);
    while i < chars.len() {
        if !mono && chars[i] == '*' && chars.get(i + 1) == Some(&'*') {
            bold = !bold;
            i += 2;
            continue;
        }
        if chars[i] == '`' {
            mono = !mono;
        } else if mono {
            out.push((chars[i], code));
        } else if bold {
            out.push((chars[i], base.add_modifier(Modifier::BOLD)));
        } else {
            out.push((chars[i], base));
        }
        i += 1;
    }
    out
}

/// Markdown ringan menjadi baris-baris yang sudah dibungkus.
fn markdown(text: &str, width: usize, t: Theme) -> Vec<Vec<Piece>> {
    let base = Style::default().fg(t.text_color());
    let code = Style::default().fg(t.accent);
    let plain = |s: &str, st: Style| s.chars().map(|c| (c, st)).collect::<Vec<_>>();
    let mut out = Vec::new();
    for raw in text.trim().lines() {
        let line = clean(raw);
        let trimmed = line.trim_start();
        let pieces = if matches!(trimmed, "---" | "***" | "___") {
            plain(&"─".repeat(width), Style::default().fg(Color::DarkGray))
        } else if trimmed.starts_with('#') {
            let title = trimmed.trim_start_matches('#').trim();
            inline(title, code.add_modifier(Modifier::BOLD), code)
        } else if let Some(item) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            let indent = " ".repeat(line.len() - trimmed.len());
            inline(&format!("{indent}• {item}"), base, code)
        } else {
            inline(&line, base, code)
        };
        out.extend(wrap(&pieces, width));
    }
    out
}

/// Tampilan bubble yang dipilih pengguna.
pub struct Look<'a> {
    pub template: usize,
    pub user: &'a str,
    pub ai: &'a str,
}

/// Durasi ramah baca: `45s`, `2m 05s`, `1j 02m 03s`.
pub fn duration(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}j {m:02}m {s:02}s")
    } else if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("{s}s")
    }
}

/// Kotak selebar isinya; `right` menempelkannya ke sisi kanan.
#[allow(clippy::too_many_arguments)]
fn bubble(
    out: &mut Vec<Line<'static>>,
    label: &str,
    rows: Vec<Vec<Piece>>,
    width: usize,
    color: Color,
    right: bool,
    template: usize,
    t: Theme,
) {
    let edge_set = &bubble::EDGES[template / bubble::STYLES.len() % bubble::EDGES.len()];
    let [tl, top, tr, left, right_edge, bl, bottom, br] = edge_set.c;
    let kind = bubble::STYLES[template % bubble::STYLES.len()];
    let label = match kind {
        "tag" => format!("[{label}]"),
        "arrow" => format!("▶ {label}"),
        "bold" => label.to_uppercase(),
        _ => label.to_string(),
    };
    let row_width = |r: &Vec<Piece>| cols(&r.iter().map(|p| p.0).collect::<String>());
    let inner = rows
        .iter()
        .map(row_width)
        .max()
        .unwrap_or(0)
        .max(cols(&label) + 1)
        .min(width.saturating_sub(4));
    let pad = " ".repeat(if right { width.saturating_sub(inner + 4) } else { 0 });
    let mut edge = Style::default().fg(if kind == "mono" { Color::DarkGray } else { color });
    let mut title = Style::default().fg(color).add_modifier(Modifier::BOLD);
    let mut fill = Style::default();
    match kind {
        "badge" => title = title.fg(t.bg).bg(color),
        "panel" => fill = fill.bg(t.panel),
        "bold" => edge = edge.add_modifier(Modifier::BOLD),
        _ => {}
    }
    // Garis atas atau bawah dengan label di posisi sesuai gaya.
    let rule = |start: char, line: char, end: char, text: Option<&str>| {
        let total = inner + 2;
        let mut spans = vec![Span::raw(pad.clone()), Span::styled(start.to_string(), edge)];
        match text {
            Some(text) => {
                let used = cols(text) + 2;
                let before = if kind == "center" {
                    total.saturating_sub(used) / 2
                } else {
                    1
                };
                spans.push(Span::styled(line.to_string().repeat(before), edge));
                spans.push(Span::styled(format!(" {text} "), title));
                spans.push(Span::styled(
                    line.to_string().repeat(total.saturating_sub(used + before)),
                    edge,
                ));
            }
            None => spans.push(Span::styled(line.to_string().repeat(total), edge)),
        }
        spans.push(Span::styled(end.to_string(), edge));
        Line::from(spans)
    };
    let footer = kind == "footer";
    out.push(rule(tl, top, tr, (!footer).then_some(label.as_str())));
    for row in rows {
        let gap = " ".repeat(inner.saturating_sub(row_width(&row)));
        let mut line = vec![
            Span::raw(pad.clone()),
            Span::styled(left.to_string(), edge),
            Span::styled(" ", fill),
        ];
        line.extend(spans(row).into_iter().map(|s| {
            let style = s.style.patch(fill);
            Span::styled(s.content, style)
        }));
        line.push(Span::styled(format!("{gap} "), fill));
        line.push(Span::styled(right_edge.to_string(), edge));
        out.push(Line::from(line));
    }
    out.push(rule(bl, bottom, br, footer.then_some(label.as_str())));
}

pub fn lines(
    entries: &[Entry],
    t: Theme,
    width: usize,
    expand: bool,
    working: Option<String>,
    look: &Look,
) -> Vec<Line<'static>> {
    // Gaya `inverse` menukar warna kedua pihak.
    let inverse = bubble::STYLES[look.template % bubble::STYLES.len()] == "inverse";
    let (mine, theirs) = if inverse {
        (t.second, t.accent)
    } else {
        (t.accent, t.second)
    };
    let ai = format!("✦ {}", look.ai);
    let width = width.max(12);
    let muted = Style::default().fg(Color::DarkGray);
    let mut out = Vec::new();
    for e in entries {
        match e.kind {
            EntryKind::User => {
                // Lebih sempit dari layar supaya jelas berada di sisi kanan.
                let max = (width * 85 / 100).saturating_sub(4).max(8);
                let rows = markdown(&e.text, max, t);
                bubble(&mut out, look.user, rows, width, mine, true, look.template, t);
            }
            EntryKind::Assistant => {
                // Teks tetap dalam bubble; kode mendapat kotak sendiri selebar layar.
                for segment in segments(&e.text) {
                    match segment {
                        Segment::Text(text) => {
                            let rows = markdown(text, width - 4, t);
                            bubble(&mut out, &ai, rows, width, theirs, false, look.template, t);
                        }
                        Segment::Code { lang, lines } => {
                            let label = if lang.is_empty() { "kode" } else { &lang };
                            out.extend(code::panel(label, &lang, &lines, 1, width, t, 0));
                        }
                    }
                }
            }
            EntryKind::Error => {
                let st = Style::default().fg(Color::Red);
                let rows = e
                    .text
                    .lines()
                    .flat_map(|l| wrap(&clean(l).chars().map(|c| (c, st)).collect::<Vec<_>>(), width - 4))
                    .collect();
                bubble(&mut out, "error", rows, width, Color::Red, false, 0, t);
            }
            EntryKind::System | EntryKind::Tool => {
                let tool = e.kind == EntryKind::Tool;
                // Sesi yang dimuat ulang menyimpan judul tool di baris pertama teks.
                let (title, body) = match e.text.split_once('\n') {
                    Some((first, rest)) if tool && e.title.is_empty() && first.starts_with('⚙') => (first, rest),
                    _ => (e.title.as_str(), e.text.as_str()),
                };
                if tool {
                    let name = if title.is_empty() { "⚙ tool" } else { title };
                    let st = Style::default().fg(t.accent).add_modifier(Modifier::BOLD);
                    out.push(Line::styled(format!(" {name}"), st));
                }
                if tool {
                    if let Some(boxed) = tool_code(title, body, expand, width, t) {
                        out.extend(boxed);
                        out.push(Line::default());
                        continue;
                    }
                }
                let text: Vec<String> = body.trim().lines().map(clean).collect();
                // Hasil /fetch memang untuk dibaca, jadi tidak diringkas.
                let limit = if tool && !expand && title != "fetch" {
                    TOOL_PREVIEW
                } else {
                    usize::MAX
                };
                for (i, line) in text.iter().take(limit).enumerate() {
                    let lead = match (tool, i) {
                        (true, _) => " │ ",
                        (false, 0) => " • ",
                        _ => "   ",
                    };
                    let pieces: Vec<Piece> = line.chars().map(|c| (c, muted)).collect();
                    for (n, row) in wrap(&pieces, width - 3).into_iter().enumerate() {
                        let lead = if n > 0 && !tool { "   " } else { lead };
                        let mut l = vec![Span::styled(lead, muted)];
                        l.extend(spans(row));
                        out.push(Line::from(l));
                    }
                }
                if text.len() > limit {
                    let more = text.len() - limit;
                    out.push(Line::styled(format!(" └ {more} baris lagi (Ctrl+O)"), muted));
                }
            }
        }
        out.push(Line::default());
    }
    if let Some(status) = working {
        let rows = vec![status.chars().map(|c| (c, muted)).collect()];
        bubble(&mut out, &ai, rows, width, theirs, false, look.template, t);
    }
    out
}
