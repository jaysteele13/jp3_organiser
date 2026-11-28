import { useState, useCallback } from 'react';
import { useEntityModal } from './useEntityModal';
import { deleteSongs, editSongMetadata, moveSongsToAlbum, moveSongsToNewAlbum } from '../services/libraryService';
import { invalidateLibraryCache } from './libraryCache';
import { pluralize } from '../utils/pluralize';

export function useSongActions(libraryPath, handleRefresh, toast) {
  const songDelete = useEntityModal();
  const songEdit = useEntityModal();
  const songMove = useEntityModal();
  const [isDeleting, setIsDeleting] = useState(false);
  const [isSaving, setIsSaving] = useState(false);

  const handleDeleteSongRequest = useCallback(
    (song) => {
      songDelete.open([song]);
    },
    [songDelete]
  );

  const handleDeleteSongsRequest = useCallback(
    (songs) => {
      songDelete.open(songs);
    },
    [songDelete]
  );

  const handleConfirmDeleteSong = useCallback(async () => {
    const songsToDelete = songDelete.item ?? [];
    if (songsToDelete.length === 0 || !libraryPath) return;

    setIsDeleting(true);
    try {
      const songIds = songsToDelete.map((song) => song.id);
      await deleteSongs(libraryPath, songIds);
      invalidateLibraryCache(libraryPath);
      songDelete.close();
      handleRefresh();
    } catch (err) {
      console.error('Failed to delete songs:', err);
      toast.showToast('Failed to delete song', 'error');
    } finally {
      setIsDeleting(false);
    }
  }, [libraryPath, songDelete, handleRefresh, toast, setIsDeleting]);

  const handleCancelDeleteSong = useCallback(() => {
    if (isDeleting) return;
    songDelete.close();
  }, [isDeleting, songDelete]);

  const handleEditRequest = useCallback(
    (song) => {
      songEdit.open(song);
    },
    [songEdit]
  );

  const handleConfirmEdit = useCallback(
    async (songId, metadata) => {
      if (!libraryPath) return;

      setIsSaving(true);
      try {
        const result = await editSongMetadata(libraryPath, songId, metadata);
        invalidateLibraryCache(libraryPath);
        songEdit.close();
        handleRefresh();

        const messages = ['Song updated'];
        if (result.artistCreated) messages.push('new artist created');
        if (result.albumCreated) messages.push('new album created');
        if (result.playlistsUpdated > 0) {
          messages.push(`${result.playlistsUpdated} playlist${result.playlistsUpdated > 1 ? 's' : ''} updated`);
        }
        toast.showToast(messages.join(', '), 'success');
      } catch (err) {
        console.error('Failed to edit song:', err);
        toast.showToast('Failed to edit song', 'error');
      } finally {
        setIsSaving(false);
      }
    },
    [libraryPath, songEdit, handleRefresh, toast, setIsSaving]
  );

  const handleCancelEdit = useCallback(() => {
    if (isSaving) return;
    songEdit.close();
  }, [isSaving, songEdit]);

  const handleMoveSongsRequest = useCallback(
    (songs) => {
      songMove.open(songs);
    },
    [songMove]
  );

  const handleConfirmMove = useCallback(
    async (album) => {
      if (!libraryPath || !songMove.item) return;

      setIsSaving(true);
      try {
        const songIds = songMove.item.map((song) => song.id);
        // An album picked from the list has an id; a new one has only the typed details
        const { songsMoved, songsSkipped, albumName } = album.id === undefined
          ? await moveSongsToNewAlbum(libraryPath, songIds, album)
          : await moveSongsToAlbum(libraryPath, songIds, album.id);
        invalidateLibraryCache(libraryPath);
        songMove.close();
        handleRefresh();

        const skipped = songsSkipped ? ` (${songsSkipped} skipped: title already in album)` : '';
        toast.showToast(`Moved ${pluralize(songsMoved, 'song')} to "${albumName}"${skipped}`, songsMoved ? 'success' : 'error');
      } catch (err) {
        console.error('Failed to move songs:', err);
        toast.showToast('Failed to move songs', 'error');
      } finally {
        setIsSaving(false);
      }
    },
    [libraryPath, songMove, handleRefresh, toast]
  );

  const handleCancelMove = useCallback(() => {
    if (isSaving) return;
    songMove.close();
  }, [isSaving, songMove]);

  return {
    songDelete,
    songEdit,
    songMove,
    isDeleting,
    isSaving,
    handleDeleteSongRequest,
    handleDeleteSongsRequest,
    handleConfirmDeleteSong,
    handleCancelDeleteSong,
    handleEditRequest,
    handleConfirmEdit,
    handleCancelEdit,
    handleMoveSongsRequest,
    handleConfirmMove,
    handleCancelMove,
  };
}

export default useSongActions;
