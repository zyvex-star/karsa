#!/usr/bin/env python3
"""Tulis daftar command di website/index.html langsung dari src/commands.rs.

Jalankan ulang setelah menambah command:  python3 scripts/gen-website-commands.py
"""
import html
import re
from pathlib import Path

root = Path(__file__).resolve().parent.parent
source = (root / "src/commands.rs").read_text(encoding="utf-8")

table = source.split("pub const CMDS", 1)[1].split("];", 1)[0]
desc = {n: d.replace('\\"', '"') for n, d in re.findall(r'"([^"]+)"\s*=>\s*"((?:\\.|[^"\\])*)"', table)}
block = source.split("pub const GROUPS", 1)[1].split("\n];", 1)[0]
groups = [(t, re.findall(r'"([^"]+)"', names)) for t, names in re.findall(r'\(\s*"([^"]+)",\s*&\[(.*?)\]', block, re.S)]
listed = [n for _, names in groups for n in names]
assert sorted(listed) == sorted(desc), "kategori dan daftar command tidak cocok"

groups = [(t, [("/" + n, desc[n]) for n in names]) for t, names in groups]
groups.append(("Tombol pintas", [
    ("@", "Pilih file atau skill untuk disisipkan ke pesan"),
    ("!", "Jalankan perintah shell langsung, misalnya !ls"),
    ("Tab", "Pindah antara mode rencana (PLAN) dan mengubah file (BUILD)"),
    ("Ctrl+K", "Buka menu command dengan pencarian"),
    ("Ctrl+O", "Buka atau ringkas hasil tool"),
    ("Esc", "Batalkan agent yang sedang bekerja atau tutup dialog"),
]))

tabs, panels = [], []
for i, (title, items) in enumerate(groups):
    title = html.escape(title)
    tabs.append(f'<button type="button" data-cat="{i}" aria-pressed="{"true" if i == 0 else "false"}">{title}<span>{len(items)}</span></button>')
    rows = "".join(f"<li><code>{html.escape(n)}</code><span>{html.escape(d)}</span></li>" for n, d in items)
    panels.append(f'<div class="group" data-group="{i}"><h3>{title}</h3><ul>{rows}</ul></div>')

body = f"""<!-- commands:start -->
    <p class="intro">{len(desc)} command, dikelompokkan menurut kegunaannya. Di dalam Karsa, tekan Ctrl+K untuk mencari.</p>
    <input id="q" type="search" placeholder="Cari command, misalnya: git" aria-label="Cari command" autocomplete="off">
    <div class="catalog">
      <div class="cats">{"".join(tabs)}</div>
      <div id="lists">
        {chr(10).join(panels)}
        <p id="none" hidden>Tidak ada command yang cocok. Coba kata lain.</p>
      </div>
    </div>
    <!-- commands:end -->"""

page = root / "website/index.html"
text = page.read_text(encoding="utf-8")
text, count = re.subn(r"<!-- commands:start -->.*?<!-- commands:end -->", lambda _: body, text, flags=re.S)
assert count == 1, "penanda commands:start/end tidak ditemukan"
page.write_text(text, encoding="utf-8")
print(f"{len(desc)} command dalam {len(groups) - 1} kategori")
