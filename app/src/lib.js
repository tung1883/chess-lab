export { invoke } from "@tauri-apps/api/core";
export { listen } from "@tauri-apps/api/event";

export const W = "#e8890c";
export const B = "#2f7fd1";
export const START = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/** FEN placement to { square: letter }, square 0 = a1. */
export function pieces(fen) {
  const out = {};
  fen.split(" ")[0].split("/").forEach((row, i) => {
    let file = 0;
    for (const c of row) {
      if (/\d/.test(c)) file += +c;
      else out[(7 - i) * 8 + file++] = c;
    }
  });
  return out;
}

export function placement(map) {
  const rows = [];
  for (let rank = 7; rank >= 0; rank--) {
    let row = "", empty = 0;
    for (let file = 0; file < 8; file++) {
      const p = map[rank * 8 + file];
      if (!p) empty++;
      else {
        row += (empty || "") + p;
        empty = 0;
      }
    }
    rows.push(row + (empty || ""));
  }
  return rows.join("/");
}

export const moveNo = (san, i) => (i % 2 ? "" : `${i / 2 + 1}.`) + san;
export const pct = (part, whole) => (whole ? Math.round((100 * part) / whole) : 0);
export const fileText = (event) => event.target.files?.[0]?.text() ?? Promise.resolve("");
