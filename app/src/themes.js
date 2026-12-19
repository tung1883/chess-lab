// Extra board and piece designs, offered only when public/chess_theme is there. It is not part of
// the repository: put your own images in it, named as below.
export const BOARDS = !__HAS_THEMES__ ? [] : ["8-bit", "bases", "blue", "brown", "bubblegum", "burled-wood", "checkers", "chess-the-musical", "dark-blue", "dash", "esports-world-cup-2026", "glass", "graffiti", "green", "grey", "icy-sea", "light", "lolz", "marble", "metal", "naroditsky-memorial", "neon", "newspaper", "orange", "overlay", "parchment", "pink", "purple", "red", "sand", "sky", "sky-and-sea", "stone", "tan", "tournament", "translucent", "walnut", "wood"];
export const PIECESETS = !__HAS_THEMES__ ? [] : ["8bit", "alpha", "bases", "book", "bubblegum", "cases", "classic", "club", "condal", "dash", "fritz", "game-room", "glass", "gothic", "graffiti", "icy-sea", "light", "lolz", "luca", "marble", "maya", "metal", "modern", "nature", "neo", "neo-wood", "neon", "newspaper", "ocean", "sky", "space", "tigers", "tournament", "vintage", "wood"];
const SPECIAL = { "8-bit": "8-bit", "8bit": "8-bit", lolz: "LOLZ" };
export const nice = (id) => SPECIAL[id] ?? id.split("-").map((w) => w[0].toUpperCase() + w.slice(1)).join(" ");
export const boardUrl = (id) => `/chess_theme/board/board-${id}.png`;
export const pieceUrl = (set, color, type) => `/chess_theme/pieces/${set}/${color}${type}.${set === "fritz" ? "svg" : "png"}`;
