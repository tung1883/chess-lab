// State shared between screens, and the choices that are remembered between runs.
import { BOARDS, PIECESETS } from "./themes.js";

const KEY = "chesslab.ui";
const saved = (() => {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}");
  } catch {
    return {};
  }
})();

if (saved.theme && !BOARDS.includes(saved.theme)) delete saved.theme;
if (saved.pieces && !PIECESETS.includes(saved.pieces)) delete saved.pieces;

/** Remembered choices: language, board and piece design, evaluation bar, review depth, sidebar. */
export const ui = $state({ theme: "default", pieces: "default", evalbar: true, depth: 18, mini: false, lang: "en", onboarded: false, ...saved });

/** Where we are, and what one screen hands to another. */
export const nav = $state({
  tab: "explorer",
  /** { fen, sans, n }: open the explorer at a position */
  explore: null,
  /** { id, ply, n } or { text, analyse, n }: a game for the database screen */
  open: null,
  settings: false,
});

$effect.root(() => {
  $effect(() => {
    localStorage.setItem(KEY, JSON.stringify($state.snapshot(ui)));
  });
});

/** At the end of `sans`, or `ply` moves into them; `tab` picks the analysis tab. */
export const openExplorer = (fen, sans, ply, tab) => {
  nav.explore = { fen, sans, ply, tab, n: (nav.explore?.n ?? 0) + 1 };
  nav.tab = "explorer";
};
const show = (what) => {
  nav.open = { ...what, n: (nav.open?.n ?? 0) + 1 };
  nav.tab = "database";
};
export const openGame = (id, ply = 0) => show({ id, ply });
/** A PGN to read and analyse. */
export const openReview = (text) => show({ text, analyse: true });
