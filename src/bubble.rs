//! Template bubble chat: 15 bingkai × 10 gaya = 150 kombinasi.
pub struct Edge {
    pub name: &'static str,
    /// kiri-atas, atas, kanan-atas, kiri, kanan, kiri-bawah, bawah, kanan-bawah
    pub c: [char; 8],
}

macro_rules! edge {
    ($name:literal, $chars:literal) => {{
        let b: [char; 8] = {
            let mut out = [' '; 8];
            let mut rest: &str = $chars;
            let mut i = 0;
            while i < 8 {
                // Ambil satu karakter UTF-8 (const fn belum punya `chars()`).
                let bytes = rest.as_bytes();
                let (code, len) = if bytes[0] < 0x80 {
                    (bytes[0] as u32, 1)
                } else {
                    (
                        ((bytes[0] as u32 & 0x0F) << 12) | ((bytes[1] as u32 & 0x3F) << 6) | (bytes[2] as u32 & 0x3F),
                        3,
                    )
                };
                out[i] = match char::from_u32(code) {
                    Some(c) => c,
                    None => ' ',
                };
                rest = rest.split_at(len).1;
                i += 1;
            }
            out
        };
        Edge { name: $name, c: b }
    }};
}

pub const EDGES: &[Edge] = &[
    edge!("rounded", "╭─╮││╰─╯"),
    edge!("sharp", "┌─┐││└─┘"),
    edge!("heavy", "┏━┓┃┃┗━┛"),
    edge!("double", "╔═╗║║╚═╝"),
    edge!("dashed", "╭╌╮╎╎╰╌╯"),
    edge!("dotted", "╭┈╮┊┊╰┈╯"),
    edge!("ascii", "+-+||+-+"),
    edge!("heavy-dashed", "┏╍┓╏╏┗╍┛"),
    edge!("twin", "╒═╕││╘═╛"),
    edge!("pillar", "╓─╖║║╙─╜"),
    edge!("bar", "▎  ▎ ▎  "),
    edge!("lines", "───  ───"),
    edge!("corners", "╭ ╮  ╰ ╯"),
    edge!("block", "▛▀▜▌▐▙▄▟"),
    edge!("soft", "▗▄▖▐▌▝▀▘"),
];

pub const STYLES: &[&str] = &[
    "classic", "inverse", "mono", "badge", "tag", "arrow", "center", "footer", "panel", "bold",
];

pub fn count() -> usize {
    EDGES.len() * STYLES.len()
}

pub fn name(index: usize) -> String {
    let i = index % count();
    format!("{}-{}", EDGES[i / STYLES.len()].name, STYLES[i % STYLES.len()])
}

/// Terima nama (`heavy-badge`) atau nomor mulai dari 1.
pub fn find(query: &str) -> Option<usize> {
    let q = query.trim().to_lowercase();
    if let Ok(n) = q.parse::<usize>() {
        return (1..=count()).contains(&n).then(|| n - 1);
    }
    (0..count()).find(|&i| name(i) == q)
}
