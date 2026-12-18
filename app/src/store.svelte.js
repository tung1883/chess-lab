// State shared between screens, and the choices that are remembered between runs.
const KEY = "chesslab.ui";
const saved = (() => {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}");
  } catch {
    return {};
  }
})();

/** Remembered choices: language, board and piece design, evaluation bar, review depth, sidebar. */
export const ui = $state({ theme: "default", pieces: "default", evalbar: true, depth: 18, mini: false, lang: "en", ...saved });

/** Where we are, and what one screen hands to another. */
export const nav = $state({
  tab: "explorer",
  /** { fen, sans, n }: open the explorer at a position */
  explore: null,
  /** { text, n }: a PGN for the review screen */
  review: null,
  settings: false,
});

$effect.root(() => {
  $effect(() => {
    localStorage.setItem(KEY, JSON.stringify($state.snapshot(ui)));
  });
});

export const openExplorer = (fen, sans) => {
  nav.explore = { fen, sans, n: (nav.explore?.n ?? 0) + 1 };
  nav.tab = "explorer";
};
export const openReview = (text) => {
  nav.review = { text, n: (nav.review?.n ?? 0) + 1 };
  nav.tab = "review";
};
