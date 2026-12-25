use ratatui::style::Color;

pub const ART: &[&str] = &[
    r"  ██╗  ██╗ █████╗ ██████╗ ███████╗ █████╗ ",
    r"  ██║ ██╔╝██╔══██╗██╔══██╗██╔════╝██╔══██╗",
    r"  █████╔╝ ███████║██████╔╝███████╗███████║",
    r"  ██╔═██╗ ██╔══██║██╔══██╗╚════██║██╔══██║",
    r"  ██║  ██╗██║  ██║██║  ██║███████║██║  ██║",
    r"  ╚═╝  ╚═╝╚═╝  ╚═╝╚═╝  ╚═╝╚══════╝╚═╝  ╚═╝",
];

#[derive(Clone, Copy)]
pub struct Theme {
    pub name: &'static str,
    pub accent: Color,
    pub second: Color,
    pub bg: Color,
    pub panel: Color,
}

impl Theme {
    pub fn is_light(self) -> bool {
        match self.bg {
            Color::Rgb(r, g, b) => (r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000 > 140,
            _ => false,
        }
    }

    pub fn text_color(self) -> Color {
        if self.is_light() {
            Color::Rgb(24, 34, 48)
        } else {
            Color::Rgb(230, 237, 243)
        }
    }
}

const fn rgb(hex: u32) -> Color {
    Color::Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

macro_rules! th {
    ($name:literal, $a:expr, $b:expr, $bg:expr, $panel:expr) => {
        Theme {
            name: $name,
            accent: rgb($a),
            second: rgb($b),
            bg: rgb($bg),
            panel: rgb($panel),
        }
    };
}

pub const THEMES: &[Theme] = &[
    // Ringkas & khas Karsa
    th!("Karsa", 0x7EE7C9, 0x84A8FF, 0x0D1118, 0x161C27),
    th!("Sakura", 0xFF91BE, 0xFFCD82, 0x190F17, 0x281725),
    th!("Terang", 0x147864, 0x3C5ABE, 0xF5F7FA, 0xE4EAF2),
    // Palet klasik editor
    th!("Tokyo Night", 0x7AA2F7, 0xBB9AF7, 0x1A1B26, 0x24283B),
    th!("Catppuccin", 0xA6E3A1, 0xCBA6F7, 0x1E1E2E, 0x313244),
    th!("Nord", 0x88C0D0, 0xB48EAD, 0x2E3440, 0x3B4252),
    th!("Dracula", 0x50FA7B, 0xBD93F9, 0x282A36, 0x44475A),
    th!("Gruvbox", 0xB8BB26, 0xFABD2F, 0x282828, 0x3C3836),
    th!("Solarized Dark", 0x2AA198, 0x268BD2, 0x002B36, 0x073642),
    th!("Solarized Light", 0x268BD2, 0xD33682, 0xFDF6E3, 0xEEE8D5),
    th!("Monokai", 0xA6E22E, 0x66D9EF, 0x272822, 0x3E3D32),
    th!("One Dark", 0x61AFEF, 0xC678DD, 0x282C34, 0x3F4451),
    th!("Rosé Pine", 0xEBBCBA, 0xC4A7E7, 0x191724, 0x1F1D2E),
    th!("Cyberpunk", 0x00F0FF, 0xFF0055, 0x0B0718, 0x1B1230),
    th!("Matrix", 0x00FF41, 0xB4FF39, 0x050A05, 0x0D1A0D),
    th!("Oceanic", 0x5FB3B3, 0x6699CC, 0x10242A, 0x1B333B),
    th!("Ember", 0xFF6B35, 0xFFD166, 0x1B0F0A, 0x2E1A12),
    th!("High Contrast", 0xFFFF00, 0x00FFFF, 0x000000, 0x1A1A1A),
    // Tambahan nuansa hijau, biru, dan editor modern
    th!("Everforest", 0xA7C080, 0x7FBBB3, 0x272E33, 0x333C43),
    th!("Everforest Light", 0x3A94C5, 0x35A77C, 0xFDF6E4, 0xF4F0D9),
    th!("Ayu Dark", 0xFFB454, 0x39BAE6, 0x0A0E14, 0x131721),
    th!("Ayu Mirage", 0xFFCC66, 0x73D0FF, 0x1F2430, 0x292E3D),
    th!("Ayu Light", 0xFA8D3E, 0x36A3D9, 0xFAFAFA, 0xF0F0F0),
    th!("Night Owl", 0x82AAFF, 0xC792EA, 0x011627, 0x0B2942),
    th!("Palenight", 0xC792EA, 0x89DDFF, 0x292D3E, 0x343B51),
    th!("Synthwave", 0xF92AAD, 0x36F9F6, 0x1B1026, 0x2B1B3F),
    th!("Horizon", 0xF6C85F, 0xE95678, 0x1C1E26, 0x2E303E),
    th!("Cobalt", 0xFFC600, 0x66D9FF, 0x002240, 0x0B2F55),
    th!("Moonlight", 0xC099FF, 0x82AAFF, 0x1E2030, 0x2B2F44),
    th!("Blueberry", 0xAEB4FF, 0xF0A6CA, 0x191D2E, 0x282D45),
    th!("Matcha", 0xB5D98C, 0x7BD4C4, 0x1D241C, 0x2C382A),
    th!("Forest Night", 0xA3BE8C, 0xEBCB8B, 0x101B16, 0x1C2D24),
    th!("Desert Sand", 0xB05C32, 0x7A5C36, 0xF4E8D8, 0xE8D6C0),
    th!("Paper", 0x1F6F8B, 0x9A3B3B, 0xFBFBF8, 0xEEEEE7),
    th!("Sepia", 0x8C4B1F, 0x6B6B35, 0xF5ECD7, 0xE9DCC0),
    th!("Atelier Cave", 0x7B59C0, 0x2C8C8C, 0x19171C, 0x26232C),
    th!("Atom One Light", 0x4078F2, 0xA626A4, 0xFAFAFA, 0xEFEFEF),
    th!("GitHub Dark", 0x58A6FF, 0x3FB950, 0x0D1117, 0x161B22),
    th!("GitHub Light", 0x0969DA, 0x1A7F37, 0xFFFFFF, 0xF6F8FA),
    th!("Melange", 0xEBC17A, 0xA3B967, 0x292522, 0x3A342F),
    th!("Kanagawa Wave", 0x7E9CD8, 0xE6C384, 0x1F1F28, 0x2A2A37),
    th!("Kanagawa Lotus", 0x4D699B, 0xB98D52, 0xF2ECBC, 0xE5D8A8),
    th!("Bamboo", 0xA9B665, 0xE2B86B, 0x202820, 0x2E3A2E),
    th!("Flamingo", 0xFF7B89, 0xF8C795, 0x20141B, 0x34202E),
    th!("Mint Breeze", 0x0F766E, 0x3B6EA8, 0xF2FBF8, 0xDFF3EC),
    th!("Violet Haze", 0xD0A2FF, 0xFF9EBB, 0x171123, 0x271C38),
    th!("Sunset", 0xFF9E64, 0xFF7EB6, 0x221426, 0x371E3D),
    th!("Glacier", 0x88E1F2, 0xA6B8FF, 0x101A24, 0x1B2B3B),
    th!("Lava", 0xFF4D4D, 0xFFB000, 0x1C0808, 0x301010),
    th!("Kopi Karsa", 0xD7A86E, 0xB8D0B8, 0x17120E, 0x2B211A),
    // Koleksi tambahan
    th!("Aurora", 0x7FFFD4, 0xB388FF, 0x0B1021, 0x172038),
    th!("Midnight", 0x8AB4F8, 0xF28B82, 0x0A0F1F, 0x141C33),
    th!("Obsidian", 0xE0AF68, 0x9ECE6A, 0x0C0C0E, 0x1A1A1F),
    th!("Carbon", 0x33B1FF, 0xFF7EB6, 0x161616, 0x262626),
    th!("Graphite", 0xC0CAD8, 0x82CFFF, 0x1C1F24, 0x2A2F36),
    th!("Slate", 0x94E2D5, 0xF5C2E7, 0x1E2430, 0x2D3545),
    th!("Onyx", 0xFFD75F, 0x5FD7FF, 0x080808, 0x181818),
    th!("Abyss", 0x4DD0E1, 0xFFAB91, 0x000C18, 0x0B1D30),
    th!("Deep Sea", 0x64D8CB, 0x90CAF9, 0x06202B, 0x0E3342),
    th!("Coral Reef", 0xFF8A80, 0x80CBC4, 0x16222A, 0x223540),
    th!("Lagoon", 0x2EE6D6, 0xFFD180, 0x062A30, 0x0D3D45),
    th!("Arctic", 0x0B6E99, 0x5E4FA2, 0xEEF6FA, 0xDCEBF3),
    th!("Snow", 0x2F5FD0, 0xB0307A, 0xFCFCFD, 0xEDEFF3),
    th!("Cloud", 0x3A6EA5, 0x7A4EAB, 0xF3F5F9, 0xE3E8F0),
    th!("Linen", 0x9C4A1A, 0x2F6F4F, 0xF8F1E4, 0xEDE3CE),
    th!("Latte", 0x8839EF, 0x179299, 0xEFF1F5, 0xDCE0E8),
    th!("Peach", 0xB4532A, 0x8A3FA0, 0xFFF3EC, 0xFFE3D3),
    th!("Rose Dawn", 0xB4637A, 0x286983, 0xFAF4ED, 0xF2E9E1),
    th!("Lavender", 0x6C4AB6, 0x1F7A8C, 0xF5F2FF, 0xE8E2FA),
    th!("Sage", 0x3F6B4F, 0x7A5C2E, 0xF1F5EE, 0xE2E9DC),
    th!("Lemonade", 0x7A6200, 0x0F6E8C, 0xFFFBE6, 0xFBF1C4),
    th!("Sky", 0x0366A8, 0x7D3C98, 0xEAF6FF, 0xD6ECFC),
    th!("Cherry", 0xFF5C8A, 0xFFC2D1, 0x1F0A12, 0x36121F),
    th!("Wine", 0xE06C9F, 0xD9A066, 0x1E0F17, 0x33192A),
    th!("Plum", 0xDA8FFF, 0x8BE9FD, 0x1D1026, 0x2F1B3D),
    th!("Grape", 0xBD93F9, 0xFF92DF, 0x150F24, 0x251A3D),
    th!("Amethyst", 0xB58CFF, 0x6EE7B7, 0x14111F, 0x221D35),
    th!("Neon Tokyo", 0xFF2E97, 0x00E5FF, 0x0D0221, 0x1F0A3C),
    th!("Vaporwave", 0xFF71CE, 0x01CDFE, 0x1A1033, 0x2D1B4E),
    th!("Outrun", 0xFF6AC1, 0xFFD300, 0x0E0326, 0x241051),
    th!("Laser", 0x39FF14, 0xFF00FF, 0x0A0A12, 0x171725),
    th!("Terminal Amber", 0xFFB000, 0xFFD980, 0x0E0900, 0x1F1600),
    th!("Terminal Green", 0x33FF66, 0xA8FFB8, 0x020B03, 0x0A1A0C),
    th!("Retro Blue", 0xFFFF55, 0x55FFFF, 0x0000AA, 0x1C1CC4),
    th!("Commodore", 0xA5A5FF, 0xFFFFFF, 0x40318D, 0x50459B),
    th!("Jungle", 0x8BD450, 0xF2C14E, 0x0F1A0F, 0x1C2E1B),
    th!("Moss", 0xA7B86F, 0xD8A657, 0x1B1F16, 0x2A3022),
    th!("Olive", 0xC5C96A, 0xE78A4E, 0x1F1E14, 0x33311F),
    th!("Autumn", 0xE8833A, 0xC9CB6A, 0x201510, 0x35231A),
    th!("Maple", 0xF2704E, 0xF2B94E, 0x1C1210, 0x30201C),
    th!("Chocolate", 0xD9995B, 0xE8C39E, 0x1A100C, 0x2E1D16),
    th!("Espresso", 0xC8A27C, 0x9DB4A0, 0x120D0A, 0x231A15),
    th!("Charcoal Rose", 0xF2A1B3, 0x9AD0C2, 0x1B1A1D, 0x2B292F),
    th!("Sandstorm", 0xE6B566, 0x7FBFB5, 0x241D15, 0x372D20),
    th!("Volcano", 0xFF7043, 0xFFD54F, 0x140B0B, 0x281616),
    th!("Frost", 0x9BE7FF, 0xC3B1FF, 0x0F1720, 0x1C2936),
    th!("Twilight", 0x9D8CFF, 0xFF9E8C, 0x171A2E, 0x252A47),
    th!("Nebula", 0xFF8FD8, 0x7AD7F0, 0x120B22, 0x21163A),
    th!("Galaxy", 0x79B8FF, 0xD2A8FF, 0x05060F, 0x111327),
    th!("Eclipse", 0xFFCF56, 0x8C9EFF, 0x0B0B10, 0x1A1A24),
];

pub fn hex_color(s: &str) -> Option<Color> {
    let v = s.trim().trim_start_matches('#');
    if v.len() != 6 {
        return None;
    }
    u32::from_str_radix(v, 16).ok().map(rgb)
}

pub fn print_exit(id: &str, title: &str) {
    println!();
    for line in ART {
        println!("\x1b[38;2;126;231;201m{line}\x1b[0m");
    }
    println!("\n  \x1b[1mKarsa\x1b[0m — kehendak, dalam bentuk kode.");
    println!("  Sesi      {title}");
    println!("  Lanjutkan karsa -s {id}");
    println!("  Terakhir  karsa -c\n");
}

#[cfg(test)]
mod tests {
    #[test]
    fn custom_hex_parser() {
        assert!(super::hex_color("#7ee7c9").is_some());
        assert!(super::hex_color("zzz").is_none());
        assert_eq!(super::THEMES.len(), 100);
        for (i, t) in super::THEMES.iter().enumerate() {
            assert!(!super::THEMES[..i]
                .iter()
                .any(|x| x.name.to_lowercase() == t.name.to_lowercase()));
            assert_ne!(t.bg, t.panel);
            assert!(contrast(t.text_color(), t.bg) > 7.0, "kontras lemah pada {}", t.name);
        }
        assert!(super::THEMES.iter().any(|t| t.is_light()) && super::THEMES.iter().any(|t| !t.is_light()));
    }
    fn lum(c: ratatui::style::Color) -> f64 {
        let ch = |v: u8| {
            let x = v as f64 / 255.0;
            if x <= 0.03928 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        match c {
            ratatui::style::Color::Rgb(r, g, b) => 0.2126 * ch(r) + 0.7152 * ch(g) + 0.0722 * ch(b),
            _ => 0.0,
        }
    }
    fn contrast(a: ratatui::style::Color, b: ratatui::style::Color) -> f64 {
        let (x, y) = (lum(a), lum(b));
        if x > y {
            (x + 0.05) / (y + 0.05)
        } else {
            (y + 0.05) / (x + 0.05)
        }
    }
}
