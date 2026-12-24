const ALL_COLUMNS = ['title', 'artist', 'album', 'year', 'genre', 'path'];

export const TOGGLEABLE_COLUMNS = ALL_COLUMNS.slice(1);

export const DEFAULT_COLUMNS = ['title', 'artist', 'album', 'path'];

/**
 * Turn a saved column list into a safe one: title always on, unknown names dropped, fixed order.
 * @param {unknown} saved - Value read from the store
 * @returns {string[]} Column keys for SongTable
 */
export function normalizeColumns(saved) {
  if (!Array.isArray(saved)) return DEFAULT_COLUMNS;
  return ALL_COLUMNS.filter((column) => column === 'title' || saved.includes(column));
}
