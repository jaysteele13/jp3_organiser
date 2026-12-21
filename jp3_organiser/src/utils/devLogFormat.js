const SEPARATOR = '\u001f';

// Numbers match LogLevel in @tauri-apps/plugin-log.
const LEVEL_NAMES = { 1: 'trace', 2: 'debug', 3: 'info', 4: 'warn', 5: 'error' };
const LEVEL_RANK = { trace: 1, debug: 2, info: 3, warn: 4, error: 5 };

const TARGET_SOURCES = {
  jp3_genre: 'Genre',
  jp3_acoustid: 'AcoustID',
  jp3_fingerprint: 'Fingerprint',
  jp3_cover: 'Cover art',
};

export const SOURCES = [...Object.values(TARGET_SOURCES), 'Other'];

export function targetToSource(target) {
  return TARGET_SOURCES[target] ?? 'Other';
}

export function parseRecord({ level, message }, time = Date.now()) {
  const cut = message.indexOf(SEPARATOR);
  const target = cut === -1 ? '' : message.slice(0, cut);
  return {
    time,
    level: LEVEL_NAMES[level] ?? 'info',
    source: targetToSource(target),
    message: cut === -1 ? message : message.slice(cut + 1),
  };
}

export function isApiLine(message) {
  return message.startsWith('HTTP ');
}

export function filterLines(lines, { level, sources }) {
  const minRank = LEVEL_RANK[level];
  return lines.filter((line) => LEVEL_RANK[line.level] >= minRank && sources.includes(line.source));
}

const pad = (n) => String(n).padStart(2, '0');

export function clockTime(time) {
  const d = new Date(time);
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

export function toCopyText(lines) {
  return lines
    .map((line) => `${clockTime(line.time)} ${line.level.toUpperCase()} ${line.source} ${line.message}`)
    .join('\n');
}
