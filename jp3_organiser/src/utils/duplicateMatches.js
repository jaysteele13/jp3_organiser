/**
 * Pure helpers for files whose audio fingerprint matched an existing song.
 *
 * A matched file carries `duplicate: { kind, songId, title, artist, album }`.
 * `kind` is 'exact' (same fingerprint and file size) or 'possible' (same
 * fingerprint, different size). `songId` is null when the match is another
 * file in the same batch rather than a song already in the library.
 */

export const DuplicateKind = {
  EXACT: 'exact',
  POSSIBLE: 'possible',
};

/**
 * Check a fingerprinted file against the files seen earlier in the same batch,
 * and remember it for the files that follow.
 *
 * @param {Map<string, Object>} seen - fingerprint -> first file with it (mutated)
 * @param {Object} file - File returned by fingerprintAudioFile
 * @returns {Object|null} duplicate info, or null if this is the first with its fingerprint
 */
export function findBatchDuplicate(seen, file) {
  if (!file.fingerprint) return null;

  const first = seen.get(file.fingerprint);
  if (!first) {
    seen.set(file.fingerprint, file);
    return null;
  }

  return {
    kind: first.fileSize === file.fileSize ? DuplicateKind.EXACT : DuplicateKind.POSSIBLE,
    songId: null,
    title: first.fileName,
    artist: '',
    album: '',
  };
}

/**
 * Split matched files into the ones counted silently and the ones listed for the user.
 *
 * @param {Object[]} matchedFiles
 * @returns {{ exact: Object[], possible: Object[] }}
 */
export function groupMatches(matchedFiles) {
  const isSettled = (f) => f.duplicate.kind === DuplicateKind.EXACT || f.useLibrarySong;
  return {
    exact: matchedFiles.filter(isSettled),
    possible: matchedFiles.filter((f) => !isSettled(f)),
  };
}

/**
 * IDs of the library songs that matched files stand for, without repeats.
 * Used in Playlist modes to add those songs to the playlist without copying them.
 *
 * @param {Object[]} matchedFiles
 * @returns {number[]}
 */
export function matchedSongIds(matchedFiles) {
  const ids = groupMatches(matchedFiles)
    .exact.map((f) => f.duplicate.songId)
    .filter((id) => id !== null && id !== undefined);
  return [...new Set(ids)];
}
