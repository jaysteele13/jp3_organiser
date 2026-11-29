/**
 * Library Service
 * 
 * Wraps Tauri commands for managing the JP3 library configuration.
 * This includes the base library path where all music files, metadata,
 * and playlists will be stored.
 * 
 * Directory Structure:
 * {libraryPath}/
 *   jp3/
 *     music/
 *       00/  (buckets, max 256 songs each)
 *       01/
 *       ...
 *     metadata/
 *       library.bin  (binary format for ESP32)
 *     playlists/
 */

import { invoke } from '@tauri-apps/api/core';

/**
 * Get the saved library path from persistent storage
 * @returns {Promise<string|null>} The library path or null if not set
 */
export async function getLibraryPath() {
  return await invoke('get_library_path');
}

/**
 * Save the library path to persistent storage
 * Validates that the path exists and is a directory
 * @param {string} path - The directory path to save
 * @throws {Error} If path doesn't exist or is not a directory
 */
export async function setLibraryPath(path) {
  return await invoke('set_library_path', { path });
}

/**
 * Clear the library path from persistent storage
 */
export async function clearLibraryPath() {
  return await invoke('clear_library_path');
}

/**
 * Get the last folder scanned with "Add folder"; the picker opens there next time
 * @returns {Promise<string|null>} The folder or null if none yet
 */
export async function getScanDefaultPath() {
  return await invoke('get_scan_default_path');
}

/**
 * Remember the folder just scanned with "Add folder"
 * @param {string} path - An existing directory
 */
export async function setScanDefaultPath(path) {
  return await invoke('set_scan_default_path', { path });
}

/**
 * Initialize the JP3 library directory structure
 * Creates: jp3/music/00/, jp3/metadata/, jp3/playlists/
 * Also creates an empty library.bin file
 * 
 * @param {string} basePath - The base directory path
 * @returns {Promise<string>} The full path to the jp3 directory
 */
export async function initializeLibrary(basePath) {
  return await invoke('initialize_library', { basePath });
}

/**
 * Get information about the current library structure
 * 
 * @param {string} basePath - The base directory path
 * @returns {Promise<LibraryInfo>} Information about the library
 * 
 * @typedef {Object} LibraryInfo
 * @property {boolean} initialized - Whether the jp3 directory exists
 * @property {string|null} jp3Path - Full path to jp3 directory
 * @property {number} musicBuckets - Number of music bucket folders
 * @property {boolean} hasLibraryBin - Whether library.bin exists
 */
export async function getLibraryInfo(basePath) {
  return await invoke('get_library_info', { basePath });
}

/**
 * Save audio files to the library.
 * 
 * Copies files to music buckets and builds library.bin with
 * deduped artists, albums, and songs.
 * 
 * @param {string} basePath - The base library directory path
 * @param {FileToSave[]} files - Files to save with their metadata
 * @returns {Promise<SaveToLibraryResult>} Result with counts
 * 
 * @typedef {Object} FileToSave
 * @property {string} sourcePath - Original file path
 * @property {Object} metadata - Metadata object with title, artist, album, etc.
 * @property {string} [fingerprint] - Audio identity from processing, stored to recognise the song later
 * 
 * @typedef {Object} SaveToLibraryResult
 * @property {number} filesSaved - Number of files copied
 * @property {number} artistsAdded - Number of artists in library
 * @property {number} albumsAdded - Number of albums in library
 * @property {number} songsAdded - Number of songs in library
 * @property {number} duplicatesSkipped - Number of duplicate songs skipped
 * @property {number[]} songIds - IDs of the newly saved songs
 * @property {number[]} duplicateSongIds - IDs of existing songs that were duplicates (for playlists)
 */
export async function saveToLibrary(basePath, files) {
  return await invoke('save_to_library', { basePath, files });
}

/**
 * Load and parse the library.bin file from the jp3 folder.
 * 
 * This reads directly from the file on disk, parsing it
 * exactly as the ESP32 would (not from locally cached memory).
 * 
 * @param {string} basePath - The base library directory path
 * @returns {Promise<ParsedLibrary>} Parsed library data
 * 
 * @typedef {Object} ParsedArtist
 * @property {number} id - Artist ID
 * @property {string} name - Artist name
 * 
 * @typedef {Object} ParsedAlbum
 * @property {number} id - Album ID
 * @property {string} name - Album name
 * @property {number} artistId - Artist ID
 * @property {string} artistName - Artist name (resolved)
 * @property {number} year - Release year
 * 
 * @typedef {Object} ParsedSong
 * @property {number} id - Song ID
 * @property {string} title - Song title
 * @property {number} artistId - Artist ID
 * @property {string} artistName - Artist name (resolved)
 * @property {number} albumId - Album ID
 * @property {string} albumName - Album name (resolved)
 * @property {string} path - Relative path in library (e.g., "00/001.mp3")
 * @property {number} trackNumber - Track number
 * @property {number} durationSec - Duration in seconds
 * 
 * @typedef {Object} ParsedLibrary
 * @property {number} version - Library format version
 * @property {ParsedArtist[]} artists - All artists
 * @property {ParsedAlbum[]} albums - All albums
 * @property {ParsedSong[]} songs - All songs
 */
export async function loadLibrary(basePath) {
  return await invoke('load_library', { basePath });
}

/**
 * Soft delete songs by their IDs.
 * 
 * This marks the song as deleted in library.bin (minimal binary write) AND
 * deletes the actual audio file from music/ (frees disk space immediately).
 * Use `compactLibrary` to reclaim metadata space in library.bin.
 * 
 * @param {string} basePath - The base library directory path
 * @param {number[]} songIds - Array of song IDs to delete
 * @returns {Promise<DeleteSongsResult>} Result with deletion counts
 * 
 * @typedef {Object} DeleteSongsResult
 * @property {number} songsDeleted - Number of songs successfully marked as deleted
 * @property {number[]} notFound - Song IDs that were not found
 * @property {number} filesDeleted - Number of audio files deleted from music/
 */
export async function deleteSongs(basePath, songIds) {
  return await invoke('delete_songs', { basePath, songIds });
}

/**
 * Delete all songs belonging to an album.
 * 
 * This soft-deletes all songs in the album AND deletes their audio files.
 * Use `compactLibrary` to clean up orphaned albums/artists afterward.
 * 
 * @param {string} basePath - The base library directory path
 * @param {number} albumId - Album ID to delete
 * @returns {Promise<DeleteAlbumResult>} Result with deletion counts
 * 
 * @typedef {Object} DeleteAlbumResult
 * @property {number} songsDeleted - Number of songs deleted
 * @property {number} filesDeleted - Number of audio files deleted
 * @property {string} albumName - Name of the deleted album
 * @property {string} artistName - Name of the album's artist
 */
export async function deleteAlbum(basePath, albumId) {
  return await invoke('delete_album', { basePath, albumId });
}

/**
 * Delete all songs belonging to an artist.
 * 
 * This soft-deletes all songs by the artist AND deletes their audio files.
 * Use `compactLibrary` to clean up orphaned albums/artists afterward.
 * 
 * @param {string} basePath - The base library directory path
 * @param {number} artistId - Artist ID to delete
 * @returns {Promise<DeleteArtistResult>} Result with deletion counts
 * 
 * @typedef {Object} DeleteArtistResult
 * @property {number} songsDeleted - Number of songs deleted
 * @property {number} filesDeleted - Number of audio files deleted
 * @property {number} albumsAffected - Number of albums affected
 * @property {string} artistName - Name of the deleted artist
 */
export async function deleteArtist(basePath, artistId) {
  return await invoke('delete_artist', { basePath, artistId });
}

/**
 * Get library statistics including deleted song count.
 * 
 * Use this to determine if compaction is needed.
 * 
 * @param {string} basePath - The base library directory path
 * @returns {Promise<LibraryStats>} Library statistics
 * 
 * @typedef {Object} LibraryStats
 * @property {number} totalSongs - Total songs (including deleted)
 * @property {number} activeSongs - Active songs (not deleted)
 * @property {number} deletedSongs - Deleted songs
 * @property {number} totalArtists - Total artists
 * @property {number} totalAlbums - Total albums
 * @property {number} totalStrings - Total strings in string table
 * @property {number} deletedPercentage - Percentage of deleted songs (0-100)
 * @property {boolean} shouldCompact - Recommended to compact (deleted > 20%)
 * @property {number} fileSizeBytes - File size in bytes
 */
export async function getLibraryStats(basePath) {
  return await invoke('get_library_stats', { basePath });
}

/**
 * Edit a song's metadata.
 * 
 * This soft-deletes the old song entry and creates a new one with updated metadata.
 * The audio file path is preserved. Use `compactLibrary` to clean up the old entry.
 * 
 * Note: If the song is in playlists, those playlists will reference the old (deleted) ID
 * until compaction remaps them to the new ID.
 * 
 * @param {string} basePath - The base library directory path
 * @param {number} songId - ID of the song to edit
 * @param {Object} metadata - New metadata object with title, artist, album, year (optional)
 * @returns {Promise<EditSongResult>} Result with new song ID
 * 
 * @typedef {Object} EditSongResult
 * @property {number} newSongId - The new song ID
 * @property {boolean} artistCreated - Whether a new artist was created
 * @property {boolean} albumCreated - Whether a new album was created
 */
export async function editSongMetadata(basePath, songId, metadata) {
  return await invoke('edit_song_metadata', { basePath, songId, newMetadata: metadata });
}

/**
 * Edit an album's metadata (name, artist, year).
 * 
 * This updates the album entry and all songs in the album to reflect the changes.
 * If the artist changes, a new artist entry is created if needed.
 * 
 * @param {string} basePath - The base library directory path
 * @param {number} albumId - ID of the album to edit
 * @param {string} newName - New album name
 * @param {string} newArtistName - New artist name
 * @param {number|null} newYear - New year (optional)
 * @returns {Promise<EditAlbumResult>} Result with update info
 * 
 * @typedef {Object} EditAlbumResult
 * @property {number} songsUpdated - Number of songs updated
 * @property {boolean} artistCreated - Whether a new artist was created
 * @property {string} oldName - Previous album name
 * @property {string} newName - New album name
 */
export async function editAlbum(basePath, albumId, newName, newArtistName, newYear = null) {
  return await invoke('edit_album', { basePath, albumId, newName, newArtistName, newYear });
}

/**
 * Move songs into another existing album.
 *
 * Songs keep their IDs (playlists stay valid) and take the album's artist.
 * A song is skipped when the album already has a song with that title.
 *
 * @param {string} basePath - The base library directory path
 * @param {number[]} songIds - IDs of the songs to move
 * @param {number} albumId - ID of the album to move them to
 * @returns {Promise<{songsMoved: number, songsSkipped: number, albumName: string}>}
 */
export async function moveSongsToAlbum(basePath, songIds, albumId) {
  return await invoke('move_songs_to_album', { basePath, songIds, albumId });
}

/**
 * Move songs into an album given by name, creating the album (and artist) if needed.
 *
 * @param {string} basePath - The base library directory path
 * @param {number[]} songIds - IDs of the songs to move
 * @param {{name: string, artistName: string, year: number|null}} album - The album to create
 * @returns {Promise<{songsMoved: number, songsSkipped: number, albumName: string}>}
 */
export async function moveSongsToNewAlbum(basePath, songIds, { name, artistName, year = null }) {
  return await invoke('move_songs_to_new_album', { basePath, songIds, albumName: name, artistName, year });
}

/**
 * Edit an artist's metadata (name only).
 * 
 * This updates the artist's name. All songs and albums by this artist
 * will automatically reflect the change since they reference artist by ID.
 * 
 * @param {string} basePath - The base library directory path
 * @param {number} artistId - ID of the artist to edit
 * @param {string} newName - New artist name
 * @returns {Promise<EditArtistResult>} Result with update info
 * 
 * @typedef {Object} EditArtistResult
 * @property {number} songsAffected - Number of songs affected
 * @property {number} albumsAffected - Number of albums affected
 * @property {string} oldName - Previous artist name
 * @property {string} newName - New artist name
 */
export async function editArtist(basePath, artistId, newName) {
  return await invoke('edit_artist', { basePath, artistId, newName });
}

/**
 * Compact the library by removing deleted entries and orphaned data.
 * 
 * This rebuilds the entire library.bin, removing:
 * - Soft-deleted songs
 * - Artists with no remaining songs
 * - Albums with no remaining songs
 * - Strings not referenced by any active entry
 * 
 * This is a full rewrite operation - use sparingly to minimize SD card wear.
 * 
 * @param {string} basePath - The base library directory path
 * @returns {Promise<CompactResult>} Result with removal counts
 * 
 * @typedef {Object} CompactResult
 * @property {number} songsRemoved - Songs removed (were soft-deleted)
 * @property {number} artistsRemoved - Orphaned artists removed
 * @property {number} albumsRemoved - Orphaned albums removed
 * @property {number} stringsRemoved - Orphaned strings removed
 * @property {number} oldSizeBytes - Old file size
 * @property {number} newSizeBytes - New file size
 * @property {number} bytesSaved - Bytes saved
 */
export async function compactLibrary(basePath) {
  return await invoke('compact_library', { basePath });
}

// =============================================================================
// Playlist Functions
// =============================================================================

/**
 * Create a new playlist with the given song IDs.
 * 
 * Songs must already exist in library.bin.
 * 
 * @param {string} basePath - The base library directory path
 * @param {string} name - Playlist name
 * @param {number[]} songIds - Array of song IDs to include
 * @returns {Promise<CreatePlaylistResult>} Result with playlist ID
 * 
 * @typedef {Object} CreatePlaylistResult
 * @property {number} playlistId - The created playlist's ID
 * @property {number} songsAdded - Number of songs added
 */
export async function createPlaylist(basePath, name, songIds) {
  return await invoke('create_playlist', { basePath, name, songIds });
}

/**
 * Load a single playlist by ID.
 * 
 * @param {string} basePath - The base library directory path
 * @param {number} playlistId - Playlist ID to load
 * @returns {Promise<ParsedPlaylist>} Parsed playlist data
 * 
 * @typedef {Object} ParsedPlaylist
 * @property {number} id - Playlist ID
 * @property {string} name - Playlist name
 * @property {number} songCount - Number of songs
 * @property {number[]} songIds - Array of song IDs
 */
export async function loadPlaylist(basePath, playlistId) {
  return await invoke('load_playlist', { basePath, playlistId });
}

/**
 * List all playlists (summaries only).
 * 
 * @param {string} basePath - The base library directory path
 * @returns {Promise<PlaylistSummary[]>} Array of playlist summaries
 * 
 * @typedef {Object} PlaylistSummary
 * @property {number} id - Playlist ID
 * @property {string} name - Playlist name
 * @property {number} songCount - Number of songs
 */
export async function listPlaylists(basePath) {
  return await invoke('list_playlists', { basePath });
}

/**
 * Delete a playlist by name.
 * 
 * Searches all playlist files to find one with the matching name and deletes it.
 * 
 * @param {string} basePath - The base library directory path
 * @param {string} playlistName - Playlist name to delete
 * @returns {Promise<DeletePlaylistResult>} Result indicating if deleted
 * 
 * @typedef {Object} DeletePlaylistResult
 * @property {boolean} deleted - Whether the playlist was deleted
 */
export async function deletePlaylistByName(basePath, playlistName) {
  return await invoke('delete_playlist_by_name', { basePath, playlistName });
}

/**
 * Save audio files to library AND create a playlist with them.
 * 
 * This is the combined operation for "Add Playlist" mode:
 * 1. First saves all songs to library.bin
 * 2. Then creates a playlist with the song IDs
 * 
 * @param {string} basePath - The base library directory path
 * @param {string} playlistName - Name for the new playlist
 * @param {FileToSave[]} files - Files to save with their metadata
 * @param {number[]} [existingSongIds] - Library songs to include as well (not copied)
 * @returns {Promise<SaveToPlaylistResult>} Result with counts and playlist info
 * 
 * @typedef {Object} SaveToPlaylistResult
 * @property {number} filesSaved - Number of files copied
 * @property {number} artistsAdded - Number of artists in library
 * @property {number} albumsAdded - Number of albums in library
 * @property {number} songsAdded - Number of songs in library
 * @property {number} duplicatesSkipped - Number of duplicate songs skipped
 * @property {number} playlistId - The created playlist's ID
 * @property {string} playlistName - The playlist name
 */
export async function saveToPlaylist(basePath, playlistName, files, existingSongIds = []) {
  return await invoke('save_to_playlist', { basePath, playlistName, files, existingSongIds });
}

/**
 * Add songs to an existing playlist.
 * 
 * @param {string} basePath - The base library directory path
 * @param {number} playlistId - Playlist ID to modify
 * @param {number[]} songIds - Song IDs to add
 * @returns {Promise<CreatePlaylistResult>} Result with count of songs added
 */
export async function addSongsToPlaylist(basePath, playlistId, songIds) {
  return await invoke('add_songs_to_playlist', { basePath, playlistId, songIds });
}

/**
 * Remove songs from an existing playlist.
 * 
 * @param {string} basePath - The base library directory path
 * @param {number} playlistId - Playlist ID to modify
 * @param {number[]} songIds - Song IDs to remove
 * @returns {Promise<CreatePlaylistResult>} Result with count of songs removed
 */
export async function removeSongsFromPlaylist(basePath, playlistId, songIds) {
  return await invoke('remove_songs_from_playlist', { basePath, playlistId, songIds });
}

/**
 * Rename a playlist by ID.
 * 
 * @param {string} basePath - The base library directory path
 * @param {number} playlistId - Playlist ID to rename
 * @param {string} newName - New playlist name
 * @returns {Promise<RenamePlaylistResult>} Result with old and new names
 * 
 * @typedef {Object} RenamePlaylistResult
 * @property {boolean} success - Whether the rename succeeded
 * @property {string} oldName - Previous playlist name
 * @property {string} newName - New playlist name
 */
export async function renamePlaylist(basePath, playlistId, newName) {
  return await invoke('rename_playlist', { basePath, playlistId, newName });
}

/**
 * Add songs that are already in the library to the playlist chosen in the upload flow.
 * Creates the playlist when it is new. No audio is copied.
 *
 * @param {string} basePath - The base library directory path
 * @param {{playlist: string, playlistId: number|null}} uploadContext - null playlistId = new playlist
 * @param {number[]} songIds - Library song IDs
 */
export async function addLibrarySongsToPlaylist(basePath, { playlist, playlistId }, songIds) {
  if (playlistId !== null && playlistId !== undefined) {
    return await addSongsToPlaylist(basePath, playlistId, songIds);
  }
  return await saveToPlaylist(basePath, playlist, [], songIds);
}
