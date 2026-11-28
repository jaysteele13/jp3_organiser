/**
 * MoveToAlbumModal
 *
 * Popup for moving one or more songs into another album. Two buttons choose between an
 * existing album (searchable dropdown; albums that already hold every chosen song are
 * left out) and a new album (name, artist, year). The artist field suggests artists already
 * in the library (Tab to accept), the same input the Upload page uses.
 *
 * @param {Object} props
 * @param {Array} props.songs - Songs to move: { id, title, artistName, albumId }
 * @param {Object} props.library - Loaded library, for its albums and song counts
 * @param {function} props.onConfirm - Called with an existing album { id } or a new one { name, artistName, year }
 * @param {function} props.onCancel - Called when the popup should close
 * @param {boolean} props.isSaving - True while the move is in progress
 */

import { useMemo, useState } from 'react';
import { ConfirmModal, PlaylistComboBox } from '../../../../components';
import { pluralize } from '../../../../utils/pluralize';
import { SuggestibleInput } from '../../../Upload/components/ContextForm';
import styles from './MoveToAlbumModal.module.css';

export default function MoveToAlbumModal({ songs, library, onConfirm, onCancel, isSaving }) {
  const [isNew, setIsNew] = useState(false);
  const [selected, setSelected] = useState(null);
  // Start with the songs' artist when they all share one
  const sharedArtist = songs.every((song) => song.artistName === songs[0].artistName) ? songs[0].artistName : '';
  const [newAlbum, setNewAlbum] = useState({ name: '', artistName: sharedArtist || '', year: '' });

  const albums = useMemo(() => {
    const songCounts = new Map();
    library.songs.forEach((song) => songCounts.set(song.albumId, (songCounts.get(song.albumId) ?? 0) + 1));

    return library.albums
      .filter((album) => songs.some((song) => song.albumId !== album.id))
      .map((album) => ({
        id: album.id,
        name: `${album.name} - ${album.artistName}`,
        songCount: songCounts.get(album.id) ?? 0,
      }));
  }, [library, songs]);

  const artistNames = useMemo(() => library.artists.map((artist) => artist.name), [library]);

  const setField = (e) => setNewAlbum((current) => ({ ...current, [e.target.name]: e.target.value }));

  const handleConfirm = () => onConfirm(isNew
    ? { name: newAlbum.name.trim(), artistName: newAlbum.artistName.trim(), year: parseInt(newAlbum.year, 10) || null }
    : selected);

  const canMove = isNew ? newAlbum.name.trim() && newAlbum.artistName.trim() : selected;

  return (
    <ConfirmModal
      title="Move to Album"
      message={songs.length === 1
        ? `"${songs[0].title}" by ${songs[0].artistName || 'Unknown'}`
        : pluralize(songs.length, 'song')}
      confirmLabel="Move"
      onConfirm={handleConfirm}
      onCancel={onCancel}
      isLoading={isSaving}
      confirmDisabled={!canMove}
    >
      <div className={styles.modes}>
        {['Existing album', 'New album'].map((label, index) => (
          <button
            key={label}
            type="button"
            className={`${styles.modeBtn} ${isNew === Boolean(index) ? styles.modeBtnActive : ''}`}
            onClick={() => setIsNew(Boolean(index))}
            aria-pressed={isNew === Boolean(index)}
          >
            {label}
          </button>
        ))}
      </div>

      {isNew ? (
        <div className={styles.fields}>
          <input name="name" className={styles.input} value={newAlbum.name} onChange={setField} placeholder="Album name" aria-label="Album name" autoFocus />
          <SuggestibleInput name="artistName" value={newAlbum.artistName} onChange={setField} libraryEntries={artistNames} placeholder="Artist name" />
          <input name="year" type="number" min="1900" max="2100" className={styles.input} value={newAlbum.year} onChange={setField} placeholder="Year (optional)" aria-label="Year (optional)" />
        </div>
      ) : (
        <div className={styles.picker}>
          <PlaylistComboBox
            playlists={albums}
            selectedPlaylist={selected}
            onSelect={setSelected}
            placeholder="Search albums..."
            noun="albums"
          />
        </div>
      )}
    </ConfirmModal>
  );
}
