"""Writes the app's project files, piece drawings and icon. Run from the repository root."""
import json
import re
import struct
import zlib
from pathlib import Path

import chess.svg

root = Path(__file__).resolve().parent.parent
app = root / "app"


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")


write(app / "package.json", json.dumps({
    "name": "chess-lab", "private": True, "version": "0.1.0", "type": "module",
    "scripts": {"dev": "vite", "build": "vite build", "tauri": "tauri"},
    "dependencies": {"@tauri-apps/api": "^2"},
    "devDependencies": {"@sveltejs/vite-plugin-svelte": "^5", "@tauri-apps/cli": "^2", "svelte": "^5", "vite": "^6"},
}, indent=2) + "\n")
write(app / "vite.config.js", """import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 5183, strictPort: true },
  build: { target: "es2022", outDir: "dist" },
});
""")
write(app / "index.html", """<!doctype html>
<html lang="en">
  <head><meta charset="utf-8" /><meta name="viewport" content="width=device-width, initial-scale=1" /><title>Chess Lab</title></head>
  <body><div id="app"></div><script type="module" src="/src/main.js"></script></body>
</html>
""")
tauri = app / "src-tauri"
write(tauri / "Cargo.toml", """[package]
name = "chess-lab-app"
version = "0.1.0"
edition.workspace = true
license.workspace = true

[lib]
name = "chess_lab_app"
path = "src/lib.rs"

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = [] }
analysis = { path = "../../crates/analysis" }
store = { path = "../../crates/store" }
engine = { path = "../../crates/engine" }
cbh = { path = "../../crates/cbh" }
shakmaty.workspace = true
serde.workspace = true
serde_json.workspace = true
anyhow.workspace = true
ureq = "2"
""")
write(tauri / "build.rs", "fn main() {\n    tauri_build::build()\n}\n")
write(tauri / "src" / "main.rs", """// no console window in release builds
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    chess_lab_app::run()
}
""")
write(tauri / "tauri.conf.json", json.dumps({
    "$schema": "https://schema.tauri.app/config/2",
    "productName": "Chess Lab",
    "version": "0.1.0",
    "identifier": "local.chesslab.app",
    "build": {"beforeDevCommand": "npm run dev", "devUrl": "http://localhost:5183",
              "beforeBuildCommand": "npm run build", "frontendDist": "../dist"},
    "app": {
        "windows": [{"title": "Chess Lab", "width": 1360, "height": 940, "minWidth": 900, "minHeight": 640}],
        "security": {"csp": "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost"},
    },
    "bundle": {"active": True, "targets": ["nsis"], "icon": ["icons/icon.ico", "icons/icon.png"]},
}, indent=2) + "\n")
write(tauri / "capabilities" / "default.json",
      json.dumps({"identifier": "default", "windows": ["main"], "permissions": ["core:default"]}) + "\n")

pieces = {s: re.sub(r'\s(id|class)="[^"]*"', "", chess.svg.PIECES[s]) for s in "PNBRQKpnbrqk"}
write(app / "src" / "pieces.js",
      "// Piece drawings by Colin M.L. Burnett (CC BY-SA 3.0), as bundled with python-chess.\n"
      "export default " + json.dumps(pieces, indent=1) + ";\n")

# a plain chessboard icon with rounded corners
N, R = 256, 40


def pixel(x, y):
    if (x < R or x >= N - R) and (y < R or y >= N - R):
        cx, cy = (R if x < R else N - R), (R if y < R else N - R)
        if (x - cx) ** 2 + (y - cy) ** 2 > R * R:
            return b"\0\0\0\0"
    return bytes((0xEB, 0xEC, 0xD0, 255) if (x * 4 // N + y * 4 // N) % 2 == 0 else (0x73, 0x95, 0x52, 255))


def chunk(tag, data):
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))


raw = b"".join(b"\0" + b"".join(pixel(x, y) for x in range(N)) for y in range(N))
png = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", N, N, 8, 6, 0, 0, 0))
       + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))
(tauri / "icons").mkdir(parents=True, exist_ok=True)
(tauri / "icons" / "icon.png").write_bytes(png)
(tauri / "icons" / "icon.ico").write_bytes(struct.pack("<HHH", 0, 1, 1) + struct.pack("<BBBBHHII", 0, 0, 0, 0, 1, 32, len(png), 22) + png)

cargo = root / "Cargo.toml"
text = cargo.read_text(encoding="utf-8")
if "app/src-tauri" not in text:
    write(cargo, text.replace('"crates/cli"]', '"crates/cli", "app/src-tauri"]'))
print("app files written")
