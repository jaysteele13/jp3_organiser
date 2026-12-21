/**
 * useFileProcessor Hook
 * 
 * Manages audio file selection and processing.
 * Extracts the file processing logic from the original useFileUpload hook.
 * 
 * This hook handles:
 * - File or folder selection via native dialog
 * - One-time fingerprinting of songs already in the library
 * - Skipping the AcoustID lookup for files that match an existing song
 * - Incremental processing with rate limiting
 * - Progress tracking
 * - Cancellation support
 */

import { useState, useCallback, useRef } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import {
  processAudioFilesIncremental,
  backfillFingerprints,
  listAudioFiles,
  lookupAudioMetadata,
  getScanDefaultPath,
  setScanDefaultPath,
  withGenre,
  MetadataStatus,
} from '../../../../../services';
import { useUploadCache } from '../../../../../hooks';
import { jobStore } from '../../../../../services/jobStore';
import { UPLOAD_MODE } from '../../../../../utils';

const AUDIO_EXTENSIONS = ['mp3', 'wav', 'flac', 'm4a', 'ogg', 'opus'];

/**
 * Extract filename from a file path.
 * @param {string} filePath - Full file path
 * @returns {string} Just the filename
 */
function getFileName(filePath) {
  return filePath.split('/').pop() || filePath.split('\\').pop() || filePath;
}

/**
 * Extract file extension from a file path.
 * @param {string} filePath - Full file path
 * @returns {string} File extension without dot
 */
function getFileExtension(filePath) {
  const fileName = getFileName(filePath);
  const lastDot = fileName.lastIndexOf('.');
  return lastDot > 0 ? fileName.slice(lastDot + 1).toLowerCase() : '';
}

/**
 * Create a placeholder file entry for failed processing.
 * @param {string} filePath - Original file path
 * @param {Error|string} error - The error that occurred
 * @returns {Object} TrackedAudioFile-like object with error status
 */
function createErrorFile(filePath, error) {
  return {
    trackingId: crypto.randomUUID(),
    filePath,
    fileName: getFileName(filePath),
    fileExtension: getFileExtension(filePath),
    fileSize: 0,
    metadataStatus: MetadataStatus.ERROR,
    metadataSource: 'unknown',
    metadata: {
      title: null,
      artist: null,
      album: null,
      trackNumber: null,
      year: null,
      durationSecs: null,
    },
    errorMessage: error?.toString() || 'Unknown error',
    isConfirmed: false,
  };
}

/**
 * Enhance a processed file with confirmation tracking.
 * The metadataSource is now provided by the backend.
 * @param {Object} file - Processed file from backend
 * @returns {Object} File with isConfirmed flag added
 */
function enhanceFile(file) {
  return {
    ...file,
    isConfirmed: false, // User hasn't confirmed yet
  };
}

/**
 * Apply upload context overrides to a processed file.
 * Overrides AcousticID results with user-provided context based on upload mode.
 * 
 * @param {Object} file - Processed file (already enhanced)
 * @param {string} uploadMode - Current upload mode (SONGS, ALBUM, ARTIST)
 * @param {Object} uploadContext - User-provided context { album, artist, year }
 * @returns {Object} File with context applied
 */
export function applyUploadContext(file, uploadMode, uploadContext) {
  // SONGS mode: no overrides, use AcousticID as-is
  if (uploadMode === UPLOAD_MODE.SONGS) {
    return file;
  }

  // Don't apply context to error files
  if (file.metadataStatus === MetadataStatus.ERROR) {
    return file;
  }

  const updatedMetadata = { ...file.metadata };

  // ALBUM mode: override album + artist (+ year if provided)
  if (uploadMode === UPLOAD_MODE.ALBUM) {
    if (uploadContext.album) {
      updatedMetadata.album = uploadContext.album;
    }
    if (uploadContext.artist) {
      updatedMetadata.artist = uploadContext.artist;
    }
    if (uploadContext.year) {
      updatedMetadata.year = uploadContext.year;
    }
    if (uploadContext.genre) {
      updatedMetadata.genre = uploadContext.genre;
    }
  }

  // ARTIST mode: override artist only
  if (uploadMode === UPLOAD_MODE.ARTIST) {
    if (uploadContext.artist) {
      updatedMetadata.artist = uploadContext.artist;
    }
    // Note: year could be applied here too if desired
  }

  // Recalculate metadata status after applying context
  const isComplete = updatedMetadata.title && updatedMetadata.artist && updatedMetadata.album;
  const newStatus = isComplete ? MetadataStatus.COMPLETE : MetadataStatus.INCOMPLETE;

  return {
    ...file,
    metadata: updatedMetadata,
    metadataStatus: newStatus,
  };
}

/** Library songs fingerprinted per backend call, so progress can be shown. */
const BACKFILL_CHUNK = 10;

/** The genre the user chose for the whole album, if any. */
function albumGenre(cache) {
  return cache.uploadMode === UPLOAD_MODE.ALBUM ? cache.uploadContext.genre : null;
}

export function useFileProcessor(libraryPath) {
  const cache = useUploadCache();
  
  // Local state (transient)
  const [isProcessing, setIsProcessing] = useState(false);
  const [processingProgress, setProcessingProgress] = useState({ current: 0, total: 0 });
  
  // Ref for cancellation
  const cancelRef = useRef(false);

  // Check if all files are processed (not still processing)
  const isProcessingComplete = !isProcessing && cache.trackedFiles.length > 0;

  // Fingerprint library songs saved before fingerprints were stored, so they can be recognised.
  // After the first full run this finds nothing to do.
  const fingerprintLibrary = useCallback(async () => {
    let jobId = null;
    try {
      let failed = 0;
      let total = null;
      while (!cancelRef.current) {
        const result = await backfillFingerprints(libraryPath, failed, BACKFILL_CHUNK);
        failed += result.failed;
        total ??= result.remaining + result.fingerprinted;

        const pending = result.remaining - failed;
        if (pending <= 0 || result.fingerprinted + result.failed === 0) break;
        setProcessingProgress({ current: total - pending, total, label: 'Fingerprinting library' });
        jobId ??= jobStore.start({ kind: 'fingerprint', label: 'Fingerprinting library', total });
        jobStore.update(jobId, { done: total - pending, failed });
      }
    } catch (err) {
      // Not fatal: songs without a fingerprint are simply treated as new
      console.error('Failed to fingerprint existing library songs:', err);
    } finally {
      jobStore.finish(jobId);
    }
  }, [libraryPath]);

  // Process files one at a time, appending each as it completes
  const processPaths = useCallback(async (paths) => {
    let jobId = null;
    try {
      // Reset state for new batch
      cache.setFiles([]);
      cache.clearMatchedFiles();
      setIsProcessing(true);

      await fingerprintLibrary();
      setProcessingProgress({ current: 0, total: paths.length });
      jobId = jobStore.start({ kind: 'lookup', label: 'Looking up songs', total: paths.length });
      let failed = 0;

      const advance = (currentIndex, totalFiles) => {
        setProcessingProgress({ current: currentIndex + 1, total: totalFiles });
        jobStore.update(jobId, { done: currentIndex + 1, failed });
      };

      await processAudioFilesIncremental(paths, libraryPath, {
        onFileProcessed: (file, currentIndex, totalFiles) => {
          // Apply upload context overrides (album/artist from user)
          cache.addFile(applyUploadContext(enhanceFile(file), cache.uploadMode, cache.uploadContext));
          advance(currentIndex, totalFiles);
        },
        onFileMatched: (file, currentIndex, totalFiles) => {
          cache.addMatchedFile(file);
          advance(currentIndex, totalFiles);
        },
        onFileError: (err, filePath, currentIndex, totalFiles) => {
          console.error(`Failed to process ${filePath}:`, err);
          cache.addFile(createErrorFile(filePath, err));
          failed += 1;
          advance(currentIndex, totalFiles);
        },
        shouldCancel: () => cancelRef.current,
      }, albumGenre(cache));

      return true;
    } catch (err) {
      cache.setError(err.toString());
      console.error('Failed to process files:', err);
      return false;
    } finally {
      jobStore.finish(jobId);
      setIsProcessing(false);
      setProcessingProgress({ current: 0, total: 0 });
    }
  }, [cache, libraryPath, fingerprintLibrary]);

  // Pick individual files and process them
  const selectFiles = useCallback(async () => {
    cache.clearError();
    cancelRef.current = false;

    const selected = await open({
      multiple: true,
      directory: false,
      filters: [{
        name: 'Audio Files',
        extensions: AUDIO_EXTENSIONS,
      }],
    });
    if (!selected) return false;

    return processPaths(Array.isArray(selected) ? selected : [selected]);
  }, [cache, processPaths]);

  // Pick a folder and process every audio file in it and its subfolders
  const selectFolder = useCallback(async () => {
    cache.clearError();
    cancelRef.current = false;

    try {
      // Open the picker where the last scanned folder was
      const lastFolder = await getScanDefaultPath().catch(() => null);
      const folder = await open({ directory: true, defaultPath: lastFolder || undefined });
      if (!folder) return false;
      setScanDefaultPath(folder).catch(err => console.error('Failed to remember folder:', err));

      const paths = await listAudioFiles(folder);
      if (paths.length === 0) {
        cache.setError('No audio files found in that folder.');
        return false;
      }
      return processPaths(paths);
    } catch (err) {
      cache.setError(err.toString());
      return false;
    }
  }, [cache, processPaths]);

  // Treat a matched file as a new song after all: look it up and move it into the review list
  const addAnyway = useCallback(async (file) => {
    cache.removeMatchedFile(file.trackingId);
    try {
      const looked = await lookupAudioMetadata(withGenre({ ...file, duplicate: null }, albumGenre(cache)));
      cache.addFile(applyUploadContext(enhanceFile(looked), cache.uploadMode, cache.uploadContext));
    } catch (err) {
      cache.addFile(createErrorFile(file.filePath, err));
    }
  }, [cache]);

  // Cancel ongoing processing
  const cancelProcessing = useCallback(() => {
    cancelRef.current = true;
  }, []);

  // Clear all files and reset state
  const clearFiles = useCallback(() => {
    cancelRef.current = true;
    cache.clearAll();
    setProcessingProgress({ current: 0, total: 0 });
  }, [cache]);

  return {
    // State
    trackedFiles: cache.trackedFiles,
    error: cache.error,
    isProcessing,
    processingProgress,
    
    // Computed
    stats: cache.stats,
    isProcessingComplete,
    
    // Actions
    selectFiles,
    selectFolder,
    addAnyway,
    cancelProcessing,
    clearFiles,
    clearError: cache.clearError,
  };
}
