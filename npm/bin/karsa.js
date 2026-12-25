#!/usr/bin/env node
"use strict";
const { spawn } = require("child_process");
const path = require("path");
const map = {
  "linux-x64": "karsa-cli-linux-x64", "linux-arm64": "karsa-cli-linux-arm64",
  "darwin-arm64": "karsa-cli-darwin-arm64", "win32-x64": "karsa-cli-win32-x64",
};
const pkg = map[`${process.platform}-${process.arch}`];
if (!pkg) { console.error("karsa: platform belum didukung"); process.exit(1); }
try {
  const root = path.dirname(require.resolve(`${pkg}/package.json`));
  const exe = path.join(root, "bin", process.platform === "win32" ? "karsa.exe" : "karsa");
  const child = spawn(exe, process.argv.slice(2), { stdio: "inherit" });
  child.on("exit", (code) => process.exit(code ?? 1));
} catch (e) {
  console.error(`karsa: paket binary ${pkg} tidak tersedia: ${e.message}`);
  process.exit(1);
}
