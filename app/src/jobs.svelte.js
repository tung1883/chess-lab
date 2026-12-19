// The free game download, shared so the introduction and Settings show one and the same run.
import { invoke, listen } from "./lib.js";

/** About what the filter keeps, for the progress bar. */
const EXPECTED = 277_000;

export const games = $state({ busy: false, stage: "", part: 0, message: "", done: 0 });

export async function getGames() {
  if (games.busy) return;
  Object.assign(games, { busy: true, stage: "Starting…", part: 0, message: "" });
  const stop = await listen("progress", ({ payload: [stage, done, total] }) => {
    if (stage === "collecting games") {
      games.stage = `Collecting games: ${done.toLocaleString()} kept`;
      games.part = Math.min(0.9, (0.9 * done) / EXPECTED);
    } else if (stage === "sorting the index") {
      games.stage = "Sorting the index";
      games.part = 0.9 + (0.1 * done) / total;
    }
  });
  try {
    games.message = await invoke("download_free_games");
    games.part = 1;
  } catch (e) {
    games.message = String(e);
  }
  stop();
  games.busy = false;
  games.done++;
}
