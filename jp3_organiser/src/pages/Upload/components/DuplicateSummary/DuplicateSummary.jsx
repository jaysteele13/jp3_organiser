/**
 * DuplicateSummary Component
 *
 * Shows what happened to files whose audio fingerprint matched an existing song:
 * - Exact matches (same file) are only counted.
 * - Possible duplicates (same audio, different file) are listed so the user decides:
 *   "Add anyway" in library modes, "Use library song" in Playlist modes.
 *
 * In Playlist modes, matched library songs join the playlist without being
 * copied. ProcessFile lists them as "Retrieval" rows, and the save screen
 * (SaveToLibrary) lets each be left out. When every selected file matched there is nothing to review, so
 * this component offers the button that goes straight to that screen.
 *
 * @param {Object} props
 * @param {boolean} props.isProcessing - Whether files are still being processed
 * @param {function} props.onAddAnyway - Called with a matched file to treat it as a new song
 * @param {function} props.onContinue - Go to the save screen (Playlist modes, nothing to review)
 */

import React, { useMemo } from 'react';
import { useUploadCache } from '../../../../hooks';
import { UPLOAD_MODE, groupMatches, matchedSongIds } from '../../../../utils';
import styles from './DuplicateSummary.module.css';

function matchLabel({ songId, title, artist }) {
  if (songId === null) return `Sounds the same as ${title} in this selection`;
  return `Sounds the same as "${title}"${artist ? ` by ${artist}` : ''} in your library`;
}

export default function DuplicateSummary({ isProcessing, onAddAnyway, onContinue }) {
  const { matchedFiles, trackedFiles, uploadMode, updateMatchedFile } = useUploadCache();

  const isPlaylistMode = uploadMode === UPLOAD_MODE.PLAYLIST;
  const { exact, possible } = useMemo(() => groupMatches(matchedFiles), [matchedFiles]);
  const songCount = useMemo(() => matchedSongIds(matchedFiles).length, [matchedFiles]);

  // Playlist modes show library matches as "Retrieval" rows in the file list instead
  const counted = isPlaylistMode ? exact.filter(f => f.duplicate.songId === null) : exact;
  const showContinue = isPlaylistMode && !isProcessing && trackedFiles.length === 0 && songCount > 0;

  if (counted.length === 0 && possible.length === 0 && !showContinue) return null;

  return (
    <div className={styles.summary}>
      {counted.length > 0 && (
        <p className={styles.count}>
          {counted.length} {isPlaylistMode ? 'repeated in this selection' : 'already in library'} (skipped)
        </p>
      )}

      {possible.length > 0 && (
        <>
          <h4 className={styles.title}>Possible duplicates {possible.length}</h4>
          <ul className={styles.list}>
            {possible.map(file => (
              <li key={file.trackingId} className={styles.item}>
                <div className={styles.info}>
                  <span className={styles.fileName}>{file.fileName}</span>
                  <span className={styles.match}>{matchLabel(file.duplicate)}</span>
                </div>
                {!isPlaylistMode && (
                  <button className={styles.action} onClick={() => onAddAnyway(file)}>
                    Add anyway
                  </button>
                )}
                {isPlaylistMode && file.duplicate.songId !== null && (
                  <button className={styles.action} onClick={() => updateMatchedFile(file.trackingId, { useLibrarySong: true })}>
                    Use library song
                  </button>
                )}
              </li>
            ))}
          </ul>
        </>
      )}

      {showContinue && (
        <button className={styles.action} onClick={onContinue}>
          Continue with {songCount} library song(s)
        </button>
      )}
    </div>
  );
}
