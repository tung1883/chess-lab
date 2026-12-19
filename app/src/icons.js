// Flat icons with a darker lower edge, one per screen, plus the tool icons.
const svg = (inner, size = 36) => `<svg viewBox="0 0 32 32" width="${size}" height="${size}" aria-hidden="true">${inner}</svg>`;
const teeth = (cx, cy, x, y, w, h, rx) => [0, 60, 120, 180, 240, 300].map((a) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${rx}" transform="rotate(${a} ${cx} ${cy})"/>`).join("");
const gear = (dy, fill) => `<g transform="translate(0 ${dy})" fill="${fill}"><circle cx="16" cy="14" r="9.2"/>${teeth(16, 14, 13.4, 1.6, 5.2, 6.6, 1.6)}</g>`;

export const ICONS = {
  explorer: svg(`<circle cx="16" cy="19" r="12" fill="#46a302"/><circle cx="16" cy="16.5" r="12" fill="#58cc02"/><circle cx="16" cy="16.5" r="8.6" fill="#fff"/><path d="M16 8.5l3.6 8h-7.2z" fill="#ff4b4b"/><path d="M12.4 16.5h7.2L16 24.5z" fill="#c7c7c7"/><circle cx="16" cy="16.5" r="1.5" fill="#4b4b4b"/>`),
  games: svg(`<g fill="#1899d6" transform="translate(0 2)"><circle cx="16" cy="9" r="5.5"/><path d="M11 25q0-9 5-9t5 9z"/><rect x="8.5" y="24" width="15" height="4.5" rx="2"/></g><g fill="#1cb0f6"><circle cx="16" cy="9" r="5.5"/><path d="M11 25q0-9 5-9t5 9z"/><rect x="8.5" y="24" width="15" height="4.5" rx="2"/></g><ellipse cx="14" cy="7.5" rx="1.8" ry="1.3" fill="#fff" opacity=".6"/>`),
  database: svg(`<g fill="#e08600"><ellipse cx="16" cy="25" rx="11" ry="4.5"/><path d="M5 10h22v15H5z"/></g><g fill="#ff9600"><path d="M5 8h22v15H5z"/><ellipse cx="16" cy="23" rx="11" ry="4.5"/></g><ellipse cx="16" cy="8" rx="11" ry="4.5" fill="#ffc800"/><g stroke="#fff" stroke-width="2" fill="none"><path d="M5 13c2 5.5 20 5.5 22 0M5 18.5c2 5.5 20 5.5 22 0"/></g>`),
  study: svg(`<path d="M3 9c5-3 9-3 13 0 4-3 8-3 13 0v19c-5-3-9-3-13 0-4-3-8-3-13 0z" fill="#46a302"/><path d="M3 7c5-3 9-3 13 0v19c-4-3-8-3-13 0z" fill="#58cc02"/><path d="M29 7c-5-3-9-3-13 0v19c4-3 8-3 13 0z" fill="#7ed321"/><g stroke="#fff" stroke-width="1.8" stroke-linecap="round"><path d="M7 11q3-1 5 0M7 15q3-1 5 0M20 11q3-1 5 0M20 15q3-1 5 0"/></g>`),
  train: svg(`<path d="M18.5 2 6 18h8l-2 12 13-17h-8.4z" fill="#e0a800" transform="translate(0 2)"/><path d="M18.5 2 6 18h8l-2 12 13-17h-8.4z" fill="#ffc800"/><path d="M17 6l-6 8" stroke="#fff" stroke-opacity=".6" stroke-width="2" stroke-linecap="round"/>`),
  settings: svg(`${gear(2.5, "#a568cc")}${gear(0, "#ce82ff")}<circle cx="16" cy="14" r="3.8" fill="#fff"/>`),
};

const t24 = (inner, size = 18) => `<svg viewBox="0 0 24 24" width="${size}" height="${size}" aria-hidden="true">${inner}</svg>`;
export const TOOLS = {
  gear: t24(`<defs><mask id="gmask"><rect width="24" height="24" fill="#fff"/><circle cx="12" cy="12" r="3" fill="#000"/></mask></defs><g fill="currentColor" mask="url(#gmask)"><circle cx="12" cy="12" r="7.2"/>${teeth(12, 12, 9.8, 1.8, 4.4, 5.4, 1.3)}</g>`),
  flip: t24(`<g fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M8 4v15M8 4L4.5 7.5M8 4l3.5 3.5M16 20V5M16 20l-3.5-3.5M16 20l3.5-3.5"/></g>`),
  edit: t24(`<g fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M4 20l1-4L16 5l3 3L8 19z"/></g>`),
};

// Flags for the language choice (drawn, since Windows has no flag emoji).
const flag = (inner, id) => `<svg viewBox="0 0 60 40" width="26" height="17" aria-hidden="true"><clipPath id="${id}"><rect width="60" height="40" rx="4" /></clipPath><g clip-path="url(#${id})">${inner}</g><rect width="60" height="40" rx="4" fill="none" stroke="#0002" stroke-width="2" /></svg>`;
export const FLAGS = {
  en: flag(`<rect width="60" height="40" fill="#012169"/><path d="M0 0L60 40M60 0L0 40" stroke="#fff" stroke-width="8"/><path d="M0 0L60 40M60 0L0 40" stroke="#C8102E" stroke-width="3"/><path d="M30 0v40M0 20h60" stroke="#fff" stroke-width="12"/><path d="M30 0v40M0 20h60" stroke="#C8102E" stroke-width="7"/>`, "flag-en"),
  vi: flag(`<rect width="60" height="40" fill="#DA251D"/><polygon fill="#FFFF00" points="30.0,8.5 32.9,17.0 41.9,17.1 34.8,22.5 37.3,31.1 30.0,26.0 22.7,31.1 25.2,22.5 18.1,17.1 27.1,17.0"/>`, "flag-vi"),
};
