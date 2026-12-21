/**
 * SaveToLibrary Component
 * 
 * Displays the "Ready to Save" stage of the upload workflow.
 * Shows confirmed files and provides save/back/reset actions.
 * 
 * Playlist modes:
 * - New playlist (playlistId = null): Uses save_to_playlist which saves songs 
 *   to library AND creates a new playlist with those songs.
 * - Existing playlist (playlistId = number): Saves songs to library, then adds
 *   the returned song IDs to the existing playlist.
 * - In both, library songs the selection matched by fingerprint are listed too
 *   ("already in library") and join the playlist without being copied.
 * 
 * @param {Object} props
 * @param {string} props.libraryPath - The configured library directory path
 * @param {Object} props.workflow - Workflow machine instance
 * @param {Object} props.toast - Toast instance from parent
 */

import React, { useState, useCallback, useMemo } from 'react';
import { listen } from '@tauri-apps/api/event';
import { saveToLibrary, saveToPlaylist, addSongsToPlaylist, addLibrarySongsToPlaylist, MetadataStatus, setMbids, hasMbid, searchAlbumMbidsBatch, setArtistMbid } from '../../../../services';
import { removeAlbumNotFound, removeArtistNotFound } from '../../../../services/coverArtNotFoundStore';
import { jobStore } from '../../../../services/jobStore';
import { useUploadCache } from '../../../../hooks';
import { invalidateLibraryCache } from '../../../../hooks/libraryCache';
import { UPLOAD_MODE, groupMatches } from '../../../../utils';
import styles from './SaveToLibrary.module.css';

export default function SaveToLibrary({ libraryPath, workflow, toast }) {
  const [isSaving, setIsSaving] = useState(false);
  const [saveError, setSaveError] = useState(null);

  const cache = useUploadCache();
  const {
    confirmedFiles, trackedFiles, matchedFiles, removeConfirmedFiles, updateMatchedFile,
    clearMatchedFiles, clearAll, uploadMode, uploadContext,
  } = cache;
  
  const isPlaylistMode = uploadMode === UPLOAD_MODE.PLAYLIST;
  const playlistName = uploadContext?.playlist;
  const playlistId = uploadContext?.playlistId;
  const isExistingPlaylist = isPlaylistMode && playlistId !== null;

  // Playlist modes: one row per library song the selection matched. These join the
  // playlist by ID and are never copied.
  const librarySongs = useMemo(() => {
    if (!isPlaylistMode) return [];
    const bySongId = new Map();
    groupMatches(matchedFiles).exact
      .filter(f => f.duplicate.songId !== null)
      .forEach(f => bySongId.has(f.duplicate.songId) || bySongId.set(f.duplicate.songId, f));
    return [...bySongId.values()];
  }, [isPlaylistMode, matchedFiles]);
  // "Don't add" only marks a song as excluded, so it can be undone
  const includedSongIds = librarySongs.filter(f => !f.excluded).map(f => f.duplicate.songId);
  const totalCount = confirmedFiles.length + includedSongIds.length;

  /**
   * Store MBIDs for albums after saving to library.
   * 
   * Uses MusicBrainz search to find accurate MBIDs based on artist+album name.
   * Falls back to AcoustID MBID if MusicBrainz search fails.
   * Skips albums that already have an MBID stored to avoid redundant API calls.
   * 
   * @param {Array} filesToSave - Files that were saved
   */
  const storeMbids = useCallback(async (filesToSave) => {
    if (!filesToSave || filesToSave.length === 0) {
      return;
    }

    // Build maps of unique albums and artists with their MBIDs
    const uniqueAlbums = new Map();
    const uniqueArtists = new Map();

    for (const file of filesToSave) {
      const artist = file.metadata?.artist;
      const album = file.metadata?.album;
      const releaseMbid = file.metadata?.releaseMbid;  // Renamed for clarity
      const artistMbid = file.metadata?.artistMbid;    // Renamed for clarity

      if (!artist) continue;  // Skip if no artist

      // Store unique albums (only if album exists)
      if (album) {
        const key = `${artist}|||${album}`;
        if (!uniqueAlbums.has(key)) {
          uniqueAlbums.set(key, { artist, album, releaseMbid });
        }
      }

      // Store unique artists (even without album)
      if (artistMbid && !uniqueArtists.has(artist)) {
        uniqueArtists.set(artist, artistMbid);
      }
    }

    // Store artist MBIDs (call a setter in mbidStore)
    for (const [artist, artistMbid] of uniqueArtists) {
      await setArtistMbid(artist, artistMbid);  // Assuming this function exists in mbidStore
    }

    if (uniqueAlbums.size === 0) {
      return;  // No albums to process
    }

    // Filter out albums that already have anMBID stored
    const albumList = Array.from(uniqueAlbums.values());
    const albumsToSearch = [];
    
    for (const albumInfo of albumList) {
      const exists = await hasMbid(albumInfo.artist, albumInfo.album);
      if (exists) {
        console.log(`[SaveToLibrary] MBID already cached for "${albumInfo.album}" by "${albumInfo.artist}" - skipping`);
      } else {
        albumsToSearch.push(albumInfo);
      }
    }
    
    if (albumsToSearch.length === 0) {
      console.log('[SaveToLibrary] All albums already have MBIDs cached');
      return;
    }

    // Prepare queries for batch MusicBrainz search
    const queries = albumsToSearch.map(({ artist, album }) => ({ artist, album }));
    
    // Search MusicBrainz for albums without cached MBIDs
    let searchResults = [];
    const jobId = jobStore.start({ kind: 'cover', label: 'Finding album covers', total: queries.length });
    let unlisten = () => {};
    try {
      unlisten = await listen('cover-batch-progress', ({ payload }) =>
        jobStore.update(jobId, { done: payload.done, failed: payload.failed }));
      searchResults = await searchAlbumMbidsBatch(queries);
    } catch (err) {
      console.error('[SaveToLibrary] MusicBrainz batch search failed:', err);
      // Fall back to AcoustID MBIDs only
      searchResults = queries.map(() => ({ found: false }));
    } finally {
      unlisten();
      jobStore.finish(jobId);
    }

    // Build entries for mbidStore, preferring MusicBrainz results
    // Also store the AcoustID MBID as a fallback for Cover Art Archive lookups
    const entries = [];
    for (let i = 0; i < albumsToSearch.length; i++) {
      const { releaseMbid, artist, album } = albumsToSearch[i];
      const searchResult = searchResults[i];
      
      // Prefer MusicBrainz MBID, fall back to AcoustID MBID
      let mbid = null;
      let acoustidMbid = releaseMbid || null; // AcoustID release MBID from fingerprinting
      let source = null;
      
      if (searchResult?.found && searchResult.mbid) {
        mbid = searchResult.mbid;
        source = 'MusicBrainz';
      } else if (acoustidMbid) {
        mbid = acoustidMbid;
        acoustidMbid = null; // Don't store as fallback if it's the primary
        source = 'AcoustID';
      }
      
      if (mbid) {
        entries.push({ artist, album, mbid, acoustidMbid });
        console.log(`[SaveToLibrary] MBID for "${album}" by "${artist}": ${mbid} (source: ${source})${acoustidMbid ? `, fallback: ${acoustidMbid}` : ''}`);
      } else {
        console.log(`[SaveToLibrary] No MBID found for "${album}" by "${artist}"`);
      }
    }
    
    if (entries.length > 0) {
      await setMbids(entries);
    }

    // Clear not-found entries so CoverArt component will re-fetch
    // for all albums and artists we just uploaded
    for (const { artist, album } of albumList) {
      await removeAlbumNotFound(artist, album);
    }
    for (const artist of uniqueArtists.keys()) {
      await removeArtistNotFound(artist);
    }
    console.log(`[SaveToLibrary] Cleared not-found entries for ${albumList.length} album(s) and ${uniqueArtists.size} artist(s)`);
  }, []);

  const handleSaveToLibrary = useCallback(async () => {
    if (!libraryPath) {
      setSaveError('Library path not configured');
      return;
    }

    const filesToSave = confirmedFiles.filter(
      f => f.metadataStatus === MetadataStatus.COMPLETE
    );

    const matchedIds = includedSongIds;

    if (filesToSave.length === 0 && matchedIds.length === 0) {
      setSaveError('No complete files to add');
      return;
    }

    try {
      setIsSaving(true);
      setSaveError(null);

      const files = filesToSave.map(f => ({
        sourcePath: f.filePath,
        metadata: f.metadata,
        fingerprint: f.fingerprint,
      }));

      let message;
      
      if (files.length === 0) {
        // Only library songs: nothing to copy, just put them in the playlist
        await addLibrarySongsToPlaylist(libraryPath, uploadContext, matchedIds);
        message = `Added ${matchedIds.length} library song(s) to playlist "${playlistName}".`;
      } else if (isExistingPlaylist) {
        // Existing playlist mode: save to library, then add songs to playlist
        const libraryResult = await saveToLibrary(libraryPath, files);
        
        // Store MBIDs for cover art fetching
        await storeMbids(filesToSave);
        
        // Combine newly saved songs AND duplicate songs (which already exist in library)
        // Both should be added to the playlist
        // A Set because a matched song can also come back as a title/artist/album duplicate
        const allSongIds = [...new Set([
          ...(libraryResult.songIds || []),
          ...(libraryResult.duplicateSongIds || []),
          ...matchedIds,
        ])];
        
        if (allSongIds.length > 0) {
          await addSongsToPlaylist(libraryPath, playlistId, allSongIds);
        }
        
        const newSongsCount = libraryResult.songIds?.length || 0;
        const duplicatesCount = (libraryResult.duplicateSongIds?.length || 0) + matchedIds.length;
        
        message = `Added ${allSongIds.length} song(s) to playlist "${playlistName}". `;
        
        if (newSongsCount > 0) {
          message += `${libraryResult.artistsAdded} artist(s), ${libraryResult.albumsAdded} album(s) added to library. `;
        }
        
        if (duplicatesCount > 0) {
          message += `${duplicatesCount} existing song(s) also added to playlist.`;
        }
      } else if (isPlaylistMode && playlistName) {
        // New playlist mode: save to library AND create playlist
        const result = await saveToPlaylist(libraryPath, playlistName, files, matchedIds);
        
        // Store MBIDs for cover art fetching
        await storeMbids(filesToSave);
        
        message = `Created playlist "${result.playlistName}" with ${result.songsAdded} song(s). ` +
          `${result.artistsAdded} artist(s), ${result.albumsAdded} album(s).`;
        
        if (result.duplicatesSkipped > 0) {
          message += ` ${result.duplicatesSkipped} skipped.`;
        }
        if (matchedIds.length > 0) {
          message += ` ${matchedIds.length} library song(s) also added.`;
        }
      } else {
        // Normal mode: save to library only
        const result = await saveToLibrary(libraryPath, files);
        
        // Store MBIDs for cover art fetching
        await storeMbids(filesToSave);
        
        message = `Added ${result.filesSaved} file(s) to library. ` +
          `${result.artistsAdded} artist(s), ${result.albumsAdded} album(s), ${result.songsAdded} song(s).`;
        
        if (result.duplicatesSkipped > 0) {
          message += ` ${result.duplicatesSkipped} duplicate(s) skipped.`;
        }
      }

      invalidateLibraryCache(libraryPath);
      invalidateLibraryCache(libraryPath);
      toast.showToast(message, 'success');
      removeConfirmedFiles();
      clearMatchedFiles();
      workflow.saveComplete();
    } catch (err) {
      setSaveError(`Failed to save to library: ${err}`);
    } finally {
      setIsSaving(false);
    }
  }, [libraryPath, confirmedFiles, includedSongIds, uploadContext, removeConfirmedFiles, clearMatchedFiles, workflow, toast, isPlaylistMode, isExistingPlaylist, playlistName, playlistId, storeMbids]);

  // Open one song in the review screen, where it can be unconfirmed and edited
  const handleOpenFile = useCallback((trackingId) => {
    const index = trackedFiles
      .filter(f => f.metadataStatus !== MetadataStatus.ERROR)
      .findIndex(f => f.trackingId === trackingId);
    workflow.backToReview(Math.max(index, 0));
  }, [workflow, trackedFiles]);

  const handleBackToReview = useCallback(() => {
    const startIndex = confirmedFiles.findIndex(f => !f.isConfirmed);
    workflow.backToReview(startIndex >= 0 ? startIndex : 0);
  }, [workflow, confirmedFiles]);

  const handleReset = useCallback(() => {
    clearAll();
    toast.hideToast();
    setSaveError(null);
  }, [clearAll, toast]);

  return (
    <div className={styles.completeContainer}>
      <div className={styles.completeHeader}>
        <h3 className={styles.completeTitle}>
          {isExistingPlaylist 
            ? 'Ready to Add to Playlist'
            : isPlaylistMode 
              ? 'Ready to Create Playlist' 
              : 'Ready to Add to Library'
          }
        </h3>
        <p className={styles.completeMessage}>
          {isExistingPlaylist
            ? `${totalCount} file(s) will be added to playlist "${playlistName}".`
            : isPlaylistMode 
              ? `${totalCount} file(s) will create a new playlist "${playlistName}".`
              : `${totalCount} file(s) confirmed and ready to be added.`
          }
        </p>
      </div>

      {saveError && (
        <div className={styles.errorMessage}>{saveError}</div>
      )}

      <div className={styles.completeActions}>
        <button
          className={styles.saveButton}
          onClick={handleSaveToLibrary}
          disabled={isSaving}
        >
          {isSaving 
            ? 'Saving...' 
            : isExistingPlaylist
              ? `Add ${totalCount} Song(s) to Playlist`
              : isPlaylistMode
                ? `Create Playlist with ${totalCount} Song(s)`
                : `Add ${totalCount} File(s) to Library`
          }
        </button>

        {/* Playlist modes keep this screen to save or cancel; songs are fixed from the list below */}
        {!isPlaylistMode && (
          <>
            <button
              className={styles.backButton}
              onClick={handleBackToReview}
              disabled={isSaving || confirmedFiles.length === 0}
            >
              Back to Review
            </button>

            <button
              className={styles.resetButton}
              onClick={handleReset}
              disabled={isSaving}
            >
              Start Over
            </button>
          </>
        )}
        {isPlaylistMode && (
          <button className={styles.resetButton} onClick={handleReset} disabled={isSaving}>
            Cancel
          </button>
        )}
      </div>

      {/* Confirmed files list */}
      <div className={styles.confirmedList}>
        <h4 className={styles.confirmedListTitle}>
          {isPlaylistMode ? `Songs for "${playlistName}":` : 'Confirmed Files:'}
        </h4>
        <ul className={styles.fileList}>
          {confirmedFiles.map(file => (
            <li key={file.trackingId}>
              <button
                className={styles.fileItem}
                onClick={() => handleOpenFile(file.trackingId)}
                disabled={isSaving}
                title="Review or edit this song"
              >
                <span className={styles.fileName}>
                  {file.metadata?.title || file.fileName}
                </span>
                <span className={styles.fileMeta}>
                  {file.metadata?.artist} - {file.metadata?.album}
                </span>
              </button>
            </li>
          ))}
          {librarySongs.map(file => (
            <li
              key={file.trackingId}
              className={`${styles.fileItem} ${styles.libraryItem} ${file.excluded ? styles.excluded : ''}`}
            >
              <span className={styles.fileName}>{file.duplicate.title}</span>
              <span className={styles.fileMeta}>
                {file.duplicate.artist} - {file.duplicate.album}
                {file.excluded ? ' (will not be added)' : ' (already in library)'}
              </span>
              <button
                className={styles.removeButton}
                onClick={() => updateMatchedFile(file.trackingId, { excluded: !file.excluded })}
                disabled={isSaving}
              >
                {file.excluded ? 'Undo' : "Don't add"}
              </button>
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
