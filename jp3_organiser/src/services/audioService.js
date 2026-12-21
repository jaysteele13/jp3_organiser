/**
 * Audio Service
 * 
 * Handles audio file processing, metadata extraction, and fingerprinting.
 * 
 * Workflow:
 * 1. User selects files -> processAudioFilesIncremental() processes each file
 * 2. ID3 metadata is extracted with AcoustID fingerprint matching
 * 3. UI shows files as they complete for better UX
 * 4. Manual confirmation for incomplete files
 * 5. Write to library.bin
 */

import { invoke } from '@tauri-apps/api/core';
import { findBatchDuplicate } from '../utils/duplicateMatches';

/**
 * Metadata extraction status for a tracked file.
 * @readonly
 * @enum {string}
 */
export const MetadataStatus = {
  /** Waiting to be processed */
  PENDING: 'pending',
  /** All required fields present (artist, album, title) */
  COMPLETE: 'complete',
  /** Missing one or more required fields */
  INCOMPLETE: 'incomplete',
  /** Failed to read file or parse metadata */
  ERROR: 'error',
};

/**
 * Rate limit delay between API calls (ms).
 * AcoustID allows 3 requests/second, we use 500ms for safety margin.
 */
export const API_RATE_LIMIT_DELAY = 500;

/**
 * Process a single audio file with fingerprinting and AcoustID lookup.
 * 
 * This is the preferred method for processing files as it allows
 * the UI to show files as they complete rather than waiting for
 * all files to finish.
 * 
 * @param {string} filePath - Absolute file path
 * @returns {Promise<TrackedAudioFile>} Processed file with metadata
 */
export async function processSingleAudioFile(filePath) {
  return await invoke('process_single_audio_file', { filePath });
}

/**
 * Fingerprint one file (local, no network) and check it against the library.
 *
 * @param {string} filePath - Absolute file path
 * @param {string} basePath - The base library directory path
 * @returns {Promise<TrackedAudioFile>} File with `fingerprint`, and `duplicate`
 *   set when a library song has the same fingerprint
 */
export async function fingerprintAudioFile(filePath, basePath) {
  return await invoke('fingerprint_audio_file', { filePath, basePath });
}

/**
 * Look up a fingerprinted file in AcoustID and fill in its metadata.
 *
 * @param {TrackedAudioFile} file - File returned by fingerprintAudioFile
 * @returns {Promise<TrackedAudioFile>} File with metadata
 */
export async function lookupAudioMetadata(file, batchId) {
  return await invoke('lookup_audio_metadata', { file, batchId });
}

/**
 * Fingerprint library songs that have no stored fingerprint yet (no network).
 *
 * @param {string} basePath - The base library directory path
 * @param {number} skip - Songs that already failed in earlier calls
 * @param {number} limit - Most songs to attempt in this call
 * @returns {Promise<{fingerprinted: number, failed: number, remaining: number}>}
 */
export async function backfillFingerprints(basePath, skip, limit) {
  return await invoke('backfill_fingerprints', { basePath, skip, limit });
}

/**
 * List supported audio files in a folder and all of its subfolders.
 *
 * @param {string} dir - Absolute folder path
 * @returns {Promise<string[]>} Absolute file paths, sorted
 */
export async function listAudioFiles(dir) {
  return await invoke('list_audio_files', { dir });
}

/**
 * Process multiple audio files incrementally with rate limiting.
 *
 * Each file is fingerprinted first. A file whose fingerprint is already in the
 * library, or was seen earlier in this batch, is reported through
 * onFileMatched and is NOT looked up in AcoustID. Only new files are looked
 * up, with a delay between lookups to respect the API rate limit.
 *
 * @param {string[]} filePaths - Array of absolute file paths
 * @param {string} basePath - The base library directory path
 * @param {Object} callbacks - Callback functions
 * @param {function(TrackedAudioFile, number, number): void} callbacks.onFileProcessed
 *   Called when a new file completes: (file, currentIndex, totalFiles)
 * @param {function(TrackedAudioFile, number, number): void} callbacks.onFileMatched
 *   Called when a file matches an existing song: (file, currentIndex, totalFiles)
 * @param {function(Error, string, number, number): void} [callbacks.onFileError]
 *   Called when a file fails: (error, filePath, currentIndex, totalFiles)
 * @param {function(): boolean} [callbacks.shouldCancel]
 *   Return true to cancel remaining files
 * @param {string|null} [genre] - Genre chosen by the user for every file; the
 *   backend keeps it and skips the MusicBrainz genre lookup
 * @returns {Promise<void>}
 */
export async function processAudioFilesIncremental(filePaths, basePath, callbacks, genre = null) {
  const batchId = crypto.randomUUID();
  try {
    await processBatch(filePaths, basePath, callbacks, batchId, genre);
  } finally {
    await invoke('finish_genre_batch', { batchId }).catch(console.warn);
  }
}

/** Set a user-chosen genre before lookup, so the backend keeps it instead of looking one up. */
export function withGenre(file, genre) {
  return genre ? { ...file, metadata: { ...file.metadata, genre } } : file;
}

async function processBatch(filePaths, basePath, callbacks, batchId, genre) {
  const { onFileProcessed, onFileMatched, onFileError, shouldCancel } = callbacks;
  const totalFiles = filePaths.length;
  const seenInBatch = new Map();
  let hasLookedUp = false;

  for (let i = 0; i < filePaths.length; i++) {
    if (shouldCancel && shouldCancel()) {
      break;
    }

    const filePath = filePaths[i];

    try {
      const file = await fingerprintAudioFile(filePath, basePath);
      const duplicate = file.duplicate || findBatchDuplicate(seenInBatch, file);

      if (duplicate) {
        onFileMatched({ ...file, duplicate }, i, totalFiles);
        continue;
      }

      // A file that failed to fingerprint has nothing to look up
      if (!file.fingerprint) {
        onFileProcessed(file, i, totalFiles);
        continue;
      }

      // Rate limiting: wait between AcoustID lookups only
      if (hasLookedUp) {
        await sleep(API_RATE_LIMIT_DELAY);
      }
      hasLookedUp = true;

      onFileProcessed(await lookupAudioMetadata(withGenre(file, genre), batchId), i, totalFiles);
    } catch (error) {
      if (onFileError) {
        onFileError(error, filePath, i, totalFiles);
      }
      // Continue processing remaining files even if one fails
    }
  }
}

/**
 * Sleep for a specified number of milliseconds.
 * @param {number} ms - Milliseconds to sleep
 * @returns {Promise<void>}
 */
function sleep(ms) {
  return new Promise(resolve => setTimeout(resolve, ms));
}

