use crate::{
    app::{App, Entry, EntryKind, Picker, PickerKind},
    bubble, chat, logo,
    mention::Mention,
};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, List, ListItem, ListState, Padding, Paragraph, Wrap},
    Frame,
};

pub fn draw(f: &mut Frame, app: &App) {
    let t = app.theme();
    let base = Style::default().fg(t.second).bg(t.bg);
    f.render_widget(Block::default().style(base), f.area());
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(input_height(app, f.area().width)),
            Constraint::Length(1),
        ])
        .split(f.area());

    let spinner = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"][app.tick as usize % 10];
    let state = if app.busy {
        format!("{spinner} kerja")
    } else {
        "siap".into()
    };
    let narrow = f.area().width < 80;
    // Di HP cukup nama model tanpa vendor agar status tidak terpotong.
    let model = if narrow {
        app.cfg.model.rsplit('/').next().unwrap_or(&app.cfg.model).to_string()
    } else {
        format!("{} / {}", app.provider_name(), app.cfg.model)
    };
    let header = Paragraph::new(Line::from(vec![
        Span::styled(" ✦ KARSA ", Style::default().fg(t.accent).add_modifier(Modifier::BOLD)),
        Span::styled(format!(" {state} "), Style::default().fg(t.bg).bg(t.accent)),
        Span::styled(format!("  {model}"), Style::default().fg(t.second)),
    ]))
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(t.panel))
            .style(base),
    );
    f.render_widget(header, chunks[0]);

    draw_body(f, app, chunks[1], base);
    draw_input(f, app, chunks[2]);

    let foot = app.notice.as_ref().map(|(s, _)| s.clone()).unwrap_or_else(|| {
        if app.mention.is_some() {
            "↑↓ pilih · Tab/Enter sisipkan · Esc tutup".into()
        } else if app.input.starts_with('/') {
            "↑↓ pilih · Tab lengkapi · Enter jalankan · Esc tutup".into()
        } else {
            "Ctrl+K menu · Tab mode · Ctrl+O detail · Ctrl+C keluar".into()
        }
    });
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(format!("  {foot}"), Style::default().fg(Color::DarkGray)),
            Span::styled(format!("    sesi {}", app.session_id), Style::default().fg(t.second)),
        ]))
        .style(base),
        chunks[3],
    );

    let palette = app.slash_matches();
    if let Some(m) = &app.mention {
        draw_mention(f, app, m, chunks[2]);
    } else if !palette.is_empty() {
        draw_palette(f, app, &palette, chunks[2]);
    }
    if let Some(p) = &app.picker {
        draw_picker(f, app, p);
    }
    if let Some(ki) = &app.key_input {
        let area = center(f.area(), 64, 24);
        f.render_widget(Clear, area);
        let masked = "•".repeat(ki.value.chars().count());
        f.render_widget(
            Paragraph::new(vec![
                Line::from(ki.preset.name.to_string()),
                Line::from(""),
                Line::from(Span::styled(masked, Style::default().fg(t.accent))),
                Line::from(""),
                Line::from("Enter simpan · Esc batal (disimpan mode 0600)"),
            ])
            .block(
                Block::default()
                    .title(" API key ")
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(t.accent))
                    .style(base),
            )
            .wrap(Wrap { trim: false }),
            area,
        );
    }
    if let Some(p) = &app.permission {
        let area = center(f.area(), 78, 42);
        f.render_widget(Clear, area);
        let lines = vec![
            Line::from(Span::styled(
                format!("Tool meminta izin: {}", p.name),
                Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(p.summary.clone()),
            Line::from(""),
            Line::from(vec![
                Span::styled("y", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                Span::raw(" izinkan sekali   "),
                Span::styled("a", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::raw(" izinkan tool sepanjang sesi   "),
                Span::styled("n/Esc", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
                Span::raw(" tolak"),
            ]),
        ];
        f.render_widget(
            Paragraph::new(lines)
                .block(
                    Block::default()
                        .title(" Konfirmasi tool ")
                        .borders(Borders::ALL)
                        .border_style(Style::default().fg(t.accent))
                        .style(base)
                        .padding(Padding::uniform(1)),
                )
                .wrap(Wrap { trim: false }),
            area,
        );
    }
}

const PROMPT_W: usize = 2;
const MAX_INPUT_ROWS: usize = 6;

/// Bungkus input per kata; kembalikan baris dan posisi (baris, kolom) kursor.
fn wrap_input(app: &App, width: usize) -> (Vec<Vec<Span<'static>>>, (usize, usize)) {
    let t = app.theme();
    let chars: Vec<char> = app.input.chars().collect();
    let cell = |c: char| Span::raw(c.to_string()).width();
    let mut rows: Vec<Vec<Span<'static>>> = vec![Vec::new()];
    let (mut col, mut cursor, mut highlight) = (0, None, false);
    for (i, &c) in chars.iter().enumerate() {
        let word_start = !c.is_whitespace() && (i == 0 || chars[i - 1].is_whitespace());
        if word_start {
            let word: String = chars[i..].iter().take_while(|c| !c.is_whitespace()).collect();
            highlight = (word.len() > 1 && word.starts_with('@')) || (i == 0 && word.starts_with('/'));
            let w = Span::raw(word).width();
            if col > 0 && col + w > width && w <= width {
                rows.push(Vec::new());
                col = 0;
            }
        }
        if c != '\n' && col + cell(c) > width {
            rows.push(Vec::new());
            col = 0;
        }
        if i == app.cursor {
            cursor = Some((rows.len() - 1, col));
        }
        if c == '\n' {
            rows.push(Vec::new());
            col = 0;
            continue;
        }
        let style = if highlight && !c.is_whitespace() {
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(t.text_color())
        };
        if let Some(row) = rows.last_mut() {
            row.push(Span::styled(c.to_string(), style));
        }
        col += cell(c);
    }
    let cursor = cursor.unwrap_or_else(|| {
        if col >= width {
            rows.push(Vec::new());
            col = 0;
        }
        (rows.len() - 1, col)
    });
    (rows, cursor)
}

/// Lebar teks: dikurangi garis tepi, padding, dan tanda prompt.
fn text_width(total: u16) -> usize {
    (total as usize).saturating_sub(4 + PROMPT_W).max(1)
}

fn input_height(app: &App, width: u16) -> u16 {
    wrap_input(app, text_width(width)).0.len().min(MAX_INPUT_ROWS) as u16 + 2
}

fn draw_input(f: &mut Frame, app: &App, area: Rect) {
    let t = app.theme();
    let (rows, (row, col)) = wrap_input(app, text_width(area.width));
    let shell = app.input.starts_with('!');
    let color = if shell {
        Color::Yellow
    } else if app.plan {
        t.second
    } else {
        t.accent
    };
    let mode = if shell {
        " shell "
    } else if app.plan {
        " plan "
    } else {
        " build "
    };
    let badge = Style::default().fg(t.bg).bg(color).add_modifier(Modifier::BOLD);
    let hint = if app.busy {
        " Esc batalkan agent "
    } else {
        " Enter kirim "
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(color))
        .style(Style::default().bg(t.panel))
        .title(Line::from(Span::styled(mode, badge)))
        .title_bottom(Line::styled(hint, Style::default().fg(t.second)).right_aligned())
        .padding(Padding::horizontal(1));
    let inner = block.inner(area);
    let visible = inner.height.max(1) as usize;
    let first = (row + 1).saturating_sub(visible);
    let prompt = Span::styled(
        if shell { "$ " } else { "❯ " },
        Style::default().fg(color).add_modifier(Modifier::BOLD),
    );
    let lines: Vec<Line> = if app.input.is_empty() {
        let text = "Tulis pesan… (@ skill/file, / command, ! shell)";
        vec![Line::from(vec![
            prompt,
            Span::styled(text, Style::default().fg(Color::DarkGray)),
        ])]
    } else {
        rows.into_iter()
            .enumerate()
            .skip(first)
            .take(visible)
            .map(|(i, mut spans)| {
                let lead = if i == 0 { prompt.clone() } else { Span::raw("  ") };
                spans.insert(0, lead);
                Line::from(spans)
            })
            .collect()
    };
    f.render_widget(Paragraph::new(lines).block(block), area);
    if app.picker.is_none() && app.key_input.is_none() && app.permission.is_none() {
        let x = inner.x + (PROMPT_W + col) as u16;
        let y = inner.y + (row - first) as u16;
        f.set_cursor_position((x.min(area.right().saturating_sub(1)), y));
    }
}

fn draw_mention(f: &mut Frame, app: &App, m: &Mention, input_area: Rect) {
    let t = app.theme();
    let h = (m.items.len() as u16 + 2).min(12).min(input_area.y.max(3));
    let area = Rect {
        x: input_area.x,
        y: input_area.y.saturating_sub(h),
        width: input_area.width,
        height: h,
    };
    f.render_widget(Clear, area);
    let items: Vec<ListItem> = m
        .items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let (kind, color) = if item.skill {
                (" skill ", t.accent)
            } else {
                (" file  ", t.second)
            };
            let selected = i == m.selected;
            let st = if selected {
                Style::default().fg(t.bg).bg(t.accent).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(color)
            };
            let detail = if selected {
                st
            } else {
                Style::default().fg(Color::DarkGray)
            };
            ListItem::new(Line::from(vec![
                Span::styled(kind, detail),
                Span::styled(item.value.clone(), st),
                Span::styled(format!("  {}", item.detail), detail),
            ]))
        })
        .collect();
    let list = List::new(items).block(
        Block::default()
            .title(format!(" Skill & file {}/{} ", m.selected + 1, m.items.len()))
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(t.accent))
            .style(Style::default().bg(t.panel)),
    );
    let mut state = ListState::default()
        .with_offset(m.offset.get())
        .with_selected(Some(m.selected));
    f.render_stateful_widget(list, area, &mut state);
    m.offset.set(state.offset());
}

fn draw_body(f: &mut Frame, app: &App, area: Rect, base: Style) {
    if app.entries.is_empty() {
        let mut lines = vec![Line::from("")];
        for art in logo::ART {
            lines.push(Line::from(Span::styled(
                art.to_string(),
                Style::default().fg(app.theme().accent).add_modifier(Modifier::BOLD),
            )));
        }
        lines.push(Line::from(""));
        lines.push(Line::from(
            "Selamat datang di Karsa. Mulai dengan permintaan coding atau ketik / untuk command.",
        ));
        lines.push(Line::from(
            "Contoh: jelaskan struktur repo ini  ·  /connect  ·  /models  ·  @src/main.rs",
        ));
        f.render_widget(
            Paragraph::new(lines)
                .alignment(ratatui::layout::Alignment::Center)
                .block(Block::default().style(base))
                .wrap(Wrap { trim: false }),
            area,
        );
        return;
    }
    let working = app.busy_since.map(|since| {
        let spinner = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"][app.tick as usize % 10];
        let what = if app.permission.is_some() {
            "menunggu izin"
        } else {
            "sedang berpikir…"
        };
        format!("{spinner} {what} {}", chat::duration(since.elapsed().as_secs()))
    });
    let block = Block::default()
        .borders(Borders::BOTTOM)
        .border_style(Style::default().fg(app.theme().panel))
        .style(base)
        .padding(Padding::horizontal(1));
    let inner = block.inner(area);
    let mut lines = chat::lines(
        &app.entries,
        app.theme(),
        inner.width as usize,
        app.expand_tools,
        working,
        &app.look(),
    );
    let view = inner.height as usize;
    let back = if app.follow { 0 } else { app.scroll };
    let end = lines.len().saturating_sub(back).max(view.min(lines.len()));
    lines.truncate(end);
    lines.drain(..end.saturating_sub(view));
    f.render_widget(Paragraph::new(lines).block(block), area);
}

fn draw_palette(f: &mut Frame, app: &App, items: &[&crate::commands::Cmd], input_area: Rect) {
    let h = (items.len() as u16 + 2).min(12).min(input_area.y.max(3));
    let area = Rect {
        x: input_area.x,
        y: input_area.y.saturating_sub(h),
        width: input_area.width,
        height: h,
    };
    f.render_widget(Clear, area);
    let sel = app.slash_sel.min(items.len().saturating_sub(1));
    let list_items: Vec<ListItem> = items
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let st = if i == sel {
                Style::default()
                    .fg(Color::Black)
                    .bg(app.theme().accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(app.theme().accent)
            };
            ListItem::new(Line::from(vec![
                Span::styled(format!(" /{:<16}", c.name), st),
                Span::styled(
                    format!("  {}", c.desc),
                    if i == sel {
                        Style::default().fg(Color::Black).bg(app.theme().accent)
                    } else {
                        Style::default().fg(app.theme().second)
                    },
                ),
            ]))
        })
        .collect();
    let list = List::new(list_items).block(
        Block::default()
            .title(format!(
                " Command {}/{} · ↑↓ pilih · Tab lengkapi ",
                sel + 1,
                items.len()
            ))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(app.theme().accent))
            .style(Style::default().bg(app.theme().panel)),
    );
    let viewport = area.height.saturating_sub(2).max(1) as usize;
    let mut offset = app.slash_offset.get().min(sel);
    if sel < offset {
        offset = sel;
    } else if sel >= offset + viewport {
        offset = sel + 1 - viewport;
    }
    let mut state = ListState::default().with_offset(offset).with_selected(Some(sel));
    f.render_stateful_widget(list, area, &mut state);
    app.slash_offset.set(state.offset());
}

fn draw_bubble_preview(f: &mut Frame, app: &App, template: Option<usize>, area: Rect) {
    let Some(template) = template else { return };
    let sample = |kind, text: &str| Entry {
        kind,
        title: String::new(),
        text: text.into(),
    };
    let entries = [
        sample(EntryKind::User, "halo!"),
        sample(EntryKind::Assistant, "Hai, mau bikin apa?"),
    ];
    let look = chat::Look { template, ..app.look() };
    let width = area.width.saturating_sub(2) as usize;
    let lines = chat::lines(&entries, app.theme(), width, false, None, &look);
    let block = Block::default()
        .style(Style::default().bg(app.theme().bg))
        .padding(Padding::horizontal(1));
    f.render_widget(Paragraph::new(lines).block(block), area);
}

fn draw_picker(f: &mut Frame, app: &App, p: &Picker) {
    let wide = matches!(p.kind, PickerKind::Provider | PickerKind::Command | PickerKind::Bubble);
    // Di layar sempit picker memakai seluruh layar agar tidak menimpa input.
    let area = if f.area().width < 80 {
        f.area()
    } else {
        center(
            f.area(),
            if wide { 92 } else { 76 },
            if matches!(p.kind, PickerKind::Command | PickerKind::Bubble) {
                90
            } else {
                68
            },
        )
    };
    f.render_widget(Clear, area);
    f.render_widget(Block::default().style(Style::default().bg(app.theme().panel)), area);
    let visible = p.visible();
    // Contoh bubble mengikuti pilihan yang sedang disorot.
    let mut area = area;
    if p.kind == PickerKind::Bubble {
        let height = 9.min(area.height / 2);
        area.height -= height;
        let preview = Rect {
            y: area.bottom(),
            height,
            ..area
        };
        let chosen = visible.get(p.selected.min(visible.len().saturating_sub(1)));
        draw_bubble_preview(f, app, chosen.and_then(|i| bubble::find(&i.value)), preview);
    }
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(3), Constraint::Length(2)])
        .split(area);
    f.render_widget(
        Paragraph::new(format!("> {}", p.filter)).block(
            Block::default()
                .title(p.title.clone())
                .borders(Borders::BOTTOM)
                .border_style(Style::default().fg(app.theme().accent))
                .style(Style::default().bg(app.theme().panel)),
        ),
        rows[0],
    );
    let sel = p.selected.min(visible.len().saturating_sub(1));
    let width = visible.iter().map(|i| i.label.chars().count()).max().unwrap_or(0);
    let mut items: Vec<ListItem> = visible
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let bg = if i == sel {
                app.theme().accent
            } else {
                app.theme().panel
            };
            let fg = if i == sel { Color::Black } else { app.theme().accent };
            let mut spans = Vec::new();
            if p.kind == PickerKind::Theme {
                if let Some(idx) = item
                    .value
                    .strip_prefix("idx:")
                    .and_then(|v| v.parse::<usize>().ok())
                    .filter(|n| *n < crate::logo::THEMES.len())
                {
                    let pt = crate::logo::THEMES[idx];
                    spans.push(Span::styled("  ", Style::default().bg(pt.accent)));
                    spans.push(Span::styled("  ", Style::default().bg(pt.second)));
                    spans.push(Span::styled("  ", Style::default().bg(bg)));
                }
            }
            spans.push(Span::styled(
                if matches!(p.kind, PickerKind::Provider | PickerKind::Command | PickerKind::Bubble) {
                    format!(" {:<width$}", item.label)
                } else {
                    format!(" {}", item.label)
                },
                Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::styled(
                format!("   {}", item.detail),
                Style::default()
                    .fg(if i == sel { Color::Black } else { app.theme().second })
                    .bg(bg),
            ));
            ListItem::new(Line::from(spans))
        })
        .collect();
    // Sisipkan judul kelompok; `row` adalah posisi baris pilihan setelah judul.
    let mut row = sel;
    let mut inserted = 0;
    let mut group = "";
    let mut first_in_group = false;
    for (i, item) in visible.iter().enumerate() {
        if item.group != group {
            group = item.group;
            let style = Style::default()
                .fg(app.theme().second)
                .add_modifier(Modifier::UNDERLINED);
            items.insert(i + inserted, ListItem::new(Line::styled(format!(" {group}"), style)));
            inserted += 1;
            first_in_group |= i == sel;
        }
        if i == sel {
            row = sel + inserted;
        }
    }
    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(app.theme().accent))
            .style(Style::default().bg(app.theme().panel)),
    );
    let viewport = rows[1].height.saturating_sub(2).max(1) as usize;
    // Judul kelompok ikut terlihat saat pilihan berada di baris pertamanya.
    let top = if first_in_group { row.saturating_sub(1) } else { row };
    let mut offset = p.scroll_offset.get().min(top);
    if row >= offset + viewport {
        offset = row + 1 - viewport;
    }
    let mut state = ListState::default().with_offset(offset).with_selected(Some(row));
    f.render_stateful_widget(list, rows[1], &mut state);
    p.scroll_offset.set(state.offset());
    f.render_widget(
        Paragraph::new(format!(
            "{} / {}  ·  Enter pilih · ↑↓/PgUp/PgDn · ketik filter · Esc tutup",
            if visible.is_empty() { 0 } else { sel + 1 },
            visible.len()
        ))
        .style(Style::default().fg(app.theme().second).bg(app.theme().panel)),
        rows[2],
    );
}

fn center(r: Rect, percent_x: u16, percent_y: u16) -> Rect {
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(v[1])[1]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{AppEvent, Item, PickerKind};
    use crate::config::Config;
    use ratatui::{
        backend::TestBackend,
        crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
        Terminal,
    };
    use tokio::sync::mpsc;

    fn screen(buf: &ratatui::buffer::Buffer) -> String {
        let mut s = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                s.push_str(buf[(x, y)].symbol());
            }
            s.push('\n');
        }
        s
    }

    #[tokio::test]
    async fn palette_follows_each_single_down_step() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = App::new(Config::default(), std::env::temp_dir(), None, tx, None, None);
        app.input = "/".into();
        app.cursor = 1;
        let mut term = Terminal::new(TestBackend::new(120, 36)).unwrap();
        for step in 1..=30 {
            app.on_event(AppEvent::Key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)));
            let expected = app.slash_matches()[app.slash_sel].name;
            term.draw(|f| draw(f, &app)).unwrap();
            assert!(
                screen(term.backend().buffer()).contains(expected),
                "item langkah {step} ({expected}) tidak terlihat"
            );
        }
    }

    #[tokio::test]
    async fn connect_picker_follows_each_step_and_mouse_wheel() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = App::new(Config::default(), std::env::temp_dir(), None, tx, None, None);
        let items = (0..40)
            .map(|i| Item {
                label: format!("Provider-{i:02}"),
                detail: "key siap".into(),
                value: format!("p{i}"),
                group: "",
            })
            .collect();
        app.picker = Some(Picker {
            kind: PickerKind::Provider,
            title: " Test ".into(),
            items,
            filter: String::new(),
            selected: 0,
            scroll_offset: std::cell::Cell::new(0),
        });
        let mut term = Terminal::new(TestBackend::new(120, 36)).unwrap();
        for step in 1..=28 {
            app.on_event(AppEvent::Key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)));
            term.draw(|f| draw(f, &app)).unwrap();
            assert!(
                screen(term.backend().buffer()).contains(&format!("Provider-{step:02}")),
                "picker langkah {step} tidak terlihat"
            );
        }
        for _ in 0..5 {
            app.on_mouse(ratatui::crossterm::event::MouseEvent {
                kind: ratatui::crossterm::event::MouseEventKind::ScrollDown,
                column: 10,
                row: 10,
                modifiers: KeyModifiers::NONE,
            });
        }
        term.draw(|f| draw(f, &app)).unwrap();
        assert!(screen(term.backend().buffer()).contains("Provider-33"));
    }

    #[test]
    fn at_lists_skills_and_files_then_inserts_and_long_input_wraps() {
        let dir = std::env::temp_dir().join(format!("karsa-at-{}", crate::sessions::new_id()));
        let skill = dir.join(".karsa/skills/review");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "Cek kode").unwrap();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/main.rs"), "").unwrap();
        std::fs::write(dir.join(".env"), "X=1").unwrap();
        let _env = crate::config::TestEnv::new(dir.with_extension("home"));
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = App::new(Config::default(), dir, None, tx, None, None);
        let key = |app: &mut App, c: KeyCode| app.on_event(AppEvent::Key(KeyEvent::new(c, KeyModifiers::NONE)));

        key(&mut app, KeyCode::Char('@'));
        let names: Vec<_> = app
            .mention
            .as_ref()
            .unwrap()
            .items
            .iter()
            .map(|i| i.value.clone())
            .collect();
        assert_eq!(names, ["review", "src/main.rs"]);
        let mut term = Terminal::new(TestBackend::new(60, 24)).unwrap();
        term.draw(|f| draw(f, &app)).unwrap();
        let shown = screen(term.backend().buffer());
        assert!(shown.contains("skill review") && shown.contains("src/main.rs"));

        key(&mut app, KeyCode::Down);
        key(&mut app, KeyCode::Enter);
        assert_eq!(app.input, "@src/main.rs ");
        assert!(app.mention.is_none());

        key(&mut app, KeyCode::Char('@'));
        key(&mut app, KeyCode::Esc);
        assert!(app.mention.is_none());

        app.on_event(AppEvent::Paste("kata ".repeat(30) + "UJUNG"));
        term.draw(|f| draw(f, &app)).unwrap();
        assert!(screen(term.backend().buffer()).contains("UJUNG"));
    }

    #[test]
    fn replies_are_bubbles_and_newest_line_stays_visible_on_a_phone() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = App::new(Config::default(), std::env::temp_dir(), None, tx, None, None);
        app.on_event(AppEvent::Agent(serde_json::json!({
            "type": "assistant",
            "text": format!("**Q1** ➡️ {}\n\nAKHIR", "kata panjang sekali ".repeat(60))
        })));
        let mut term = Terminal::new(TestBackend::new(50, 24)).unwrap();
        term.draw(|f| draw(f, &app)).unwrap();
        let shown = screen(term.backend().buffer());
        assert!(shown.contains("AKHIR") && shown.contains("╰"));
    }

    #[tokio::test]
    async fn code_is_boxed_with_line_numbers_and_edits_show_a_diff() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let dir = std::env::temp_dir().join(format!("karsa-code-{}", crate::sessions::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.rs"), "let x = 1;\n").unwrap();
        let _env = crate::config::TestEnv::new(dir.join("home"));
        let mut app = App::new(Config::default(), dir.clone(), None, tx, None, None);
        app.on_event(AppEvent::Agent(serde_json::json!({
            "type": "assistant",
            "text": "Contoh:\n\n```html\n<div>\n    <p>hai</p>\n</div>\n```\nSelesai."
        })));
        app.plan = false;
        app.cfg.auto_edit = true;
        app.on_event(AppEvent::Agent(serde_json::json!({
            "type": "tool_call", "id": "1", "name": "edit_file",
            "args": {"path": "a.rs", "old": "x = 1", "new": "x = 2"}
        })));
        let done = rx.recv().await.unwrap();
        app.on_event(done);
        let mut term = Terminal::new(TestBackend::new(60, 40)).unwrap();
        term.draw(|f| draw(f, &app)).unwrap();
        let shown = screen(term.backend().buffer());
        println!("{shown}");
        assert!(shown
            .lines()
            .filter(|l| l.contains("╭─ html") || l.contains("╭─ a.rs"))
            .all(|l| l.contains('╮')));
        assert!(shown.contains("╭─ html") && shown.contains("2 │     <p>hai</p>"));
        assert!(shown.contains("- x = 1") && shown.contains("+ x = 2") && !shown.contains("```"));
    }

    #[test]
    fn menu_searches_commands_by_description_and_fills_ones_that_need_args() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = App::new(Config::default(), std::env::temp_dir(), None, tx, None, None);
        let press = |app: &mut App, code, mods| app.on_event(AppEvent::Key(KeyEvent::new(code, mods)));
        press(&mut app, KeyCode::Char('k'), KeyModifiers::CONTROL);
        let mut term = Terminal::new(TestBackend::new(62, 30)).unwrap();
        term.draw(|f| draw(f, &app)).unwrap();
        let shown = screen(term.backend().buffer());
        println!("{shown}");
        assert!(shown.contains("Umum") && shown.contains("/notify"));
        for c in "pasang skill".chars() {
            press(&mut app, KeyCode::Char(c), KeyModifiers::NONE);
        }
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(app.input, "/skill install ");
        assert!(app.picker.is_none());
    }

    #[test]
    fn every_bubble_template_is_unique_aligned_and_selectable() {
        let t = crate::logo::THEMES[0];
        let entry = [Entry {
            kind: EntryKind::Assistant,
            title: String::new(),
            text: "halo dunia yang agak panjang".into(),
        }];
        let mut seen = std::collections::HashSet::new();
        for template in 0..bubble::count() {
            let look = chat::Look {
                template,
                user: "kamu",
                ai: "karsa",
            };
            let lines = chat::lines(&entry, t, 40, false, None, &look);
            let widths: Vec<usize> = lines.iter().map(|l| l.width()).filter(|w| *w > 0).collect();
            assert!(
                widths.iter().all(|w| *w == widths[0] && *w <= 40),
                "{}",
                bubble::name(template)
            );
            assert!(seen.insert(format!("{lines:?}")), "kembar: {}", bubble::name(template));
        }
        assert!(bubble::count() >= 120);
        assert_eq!(chat::duration(45), "45s");
        assert_eq!(chat::duration(120), "2m 00s");
        assert_eq!(chat::duration(3723), "1j 02m 03s");

        let _env = crate::config::TestEnv::new(
            std::env::temp_dir().join(format!("karsa-bubble-{}", crate::sessions::new_id())),
        );
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = App::new(Config::default(), std::env::temp_dir(), None, tx, None, None);
        for c in "/bubble".chars() {
            app.on_event(AppEvent::Key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)));
        }
        app.on_event(AppEvent::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)));
        app.on_event(AppEvent::Key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)));
        let mut term = Terminal::new(TestBackend::new(62, 30)).unwrap();
        term.draw(|f| draw(f, &app)).unwrap();
        println!("{}", screen(term.backend().buffer()));
        app.on_event(AppEvent::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)));
        assert_eq!(app.cfg.bubble, "rounded-inverse");
    }
}
