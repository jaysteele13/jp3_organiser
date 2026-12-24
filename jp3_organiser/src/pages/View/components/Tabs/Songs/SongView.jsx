/**
 * SongView Component
 * 
 * Displays all songs in the library with pagination and actions.
 * Uses the shared SongTable component with table variant.
 * Title, artist, and album names are clickable links that navigate to Player.
 * Clicking a song title navigates to Player and begins playback.
 * 
 * Supports external filtering via songFilter prop (one song, from Player links) and the "/" command bar query.
 * When a filter is active, shows only the filtered song with a clear button.
 * 
 * Supports multiselect mode for bulk "Add to playlist", "Move to album" and deletion via checkbox column.
 * Select mode is toggled via a button above the table.
 */

import { useState, useCallback, useMemo, useEffect } from 'react';
import { useNavigate } from 'react-router-dom';
import { SongTable, ActionMenu, AddToPlaylistModal, FilterBar, QueryFilterBar } from '../../../../../components';
import { useMultiSelect, useTextFilter } from '../../../../../hooks';
import { useGenreCatalog } from '../../../../../hooks/useGenreCatalog';
import { TABS } from '../../../../../utils/enums';
import { filterSongsByText } from '../../../../../utils/songFilter';
import { DEFAULT_COLUMNS, normalizeColumns } from '../../../../../utils/songColumns';
import { load } from '@tauri-apps/plugin-store';
import { getCachedViewData } from '../../../utils/viewDataCache';
import ColumnPicker from './ColumnPicker';
import styles from './SongView.module.css';

const STORE_NAME = 'songview.json';
const SORT_KEY = 'songSortIndex';
const PAGE_SIZE_KEY = 'songPageSize';
const PAGE_KEY = 'songPage';
const COLUMNS_KEY = 'columns';

const SORT_OPTIONS = [
  { field: 'id', direction: 'asc', label: 'Oldest' },
  { field: 'id', direction: 'desc', label: 'Newest' },
  { field: 'title', direction: 'asc', label: 'A-Z' },
  { field: 'title', direction: 'desc', label: 'Z-A' },
];

const DEFAULT_PAGE_SIZE = 10;
const PAGE_SIZE_OPTIONS = [10, 25, 50, 100];

let cachedPreferences = {
  sortIndex: 0,
  pageSize: DEFAULT_PAGE_SIZE,
  page: 1,
  columns: DEFAULT_COLUMNS,
};

async function getStoredPreferences() {
  try {
    const store = await load(STORE_NAME, { autoSave: true });
    const sortIndex = await store.get(SORT_KEY);
    const pageSize = await store.get(PAGE_SIZE_KEY);
    const page = await store.get(PAGE_KEY);
    const columns = await store.get(COLUMNS_KEY);
    const nextPreferences = {
      sortIndex: typeof sortIndex === 'number' ? sortIndex : 0,
      pageSize: typeof pageSize === 'number' && PAGE_SIZE_OPTIONS.includes(pageSize) ? pageSize : DEFAULT_PAGE_SIZE,
      page: typeof page === 'number' && page > 0 ? page : 1,
      columns: normalizeColumns(columns),
    };
  cachedPreferences = nextPreferences;
  return nextPreferences;
  } catch (error) {
    console.error('Failed to load preferences:', error);
    return { sortIndex: 0, pageSize: DEFAULT_PAGE_SIZE, page: 1, columns: DEFAULT_COLUMNS };
  }
}

async function setStoredSortIndex(index) {
  cachedPreferences = { ...cachedPreferences, sortIndex: index };
  try {
    const store = await load(STORE_NAME, { autoSave: true });
    await store.set(SORT_KEY, index);
  } catch (error) {
    console.error('Failed to save sort preference:', error);
  }
}

async function setStoredPageSize(size) {
  cachedPreferences = { ...cachedPreferences, pageSize: size };
  try {
    const store = await load(STORE_NAME, { autoSave: true });
    await store.set(PAGE_SIZE_KEY, size);
  } catch (error) {
    console.error('Failed to save page size preference:', error);
  }
}

async function setStoredPage(page) {
  cachedPreferences = { ...cachedPreferences, page: page };
  try {
    const store = await load(STORE_NAME, { autoSave: true });
    await store.set(PAGE_KEY, page);
  } catch (error) {
    console.error('Failed to save page preference:', error);
  }
}

async function setStoredColumns(columns) {
  cachedPreferences = { ...cachedPreferences, columns };
  try {
    const store = await load(STORE_NAME, { autoSave: true });
    await store.set(COLUMNS_KEY, columns);
  } catch (error) {
    console.error('Failed to save column preference:', error);
  }
}

export default function SongView({ library, libraryPath, onDeleteSong, onDeleteSongs, onEditSong, onMoveSongs, songFilter, onClearFilter }) {
  const navigate = useNavigate();
  const [textFilter] = useTextFilter();
  const { options: genreOptions } = useGenreCatalog(libraryPath);

  // Select mode toggle state
  const [isSelectMode, setIsSelectMode] = useState(false);

  // The songs whose "Add to playlist" popup is open (null = closed)
  const [playlistSongs, setPlaylistSongs] = useState(null);

  // Sort and pagination state - load from persistent storage
  const [sortIndex, setSortIndex] = useState(cachedPreferences.sortIndex);
  const [pageSize, setPageSize] = useState(cachedPreferences.pageSize);
  const [currentPage, setCurrentPage] = useState(cachedPreferences.page);
  const [columns, setColumns] = useState(cachedPreferences.columns);

  // Load saved preferences on mount and keep the last-used values available immediately
  useEffect(() => {
    getStoredPreferences().then(({ sortIndex: savedSort, pageSize: savedPageSize, page: savedPage, columns: savedColumns }) => {
      setSortIndex(savedSort);
      setPageSize(savedPageSize);
      setCurrentPage(savedPage);
      setColumns(savedColumns);
    });
  }, []);

  const handleToggleColumn = useCallback((column) => {
    setColumns((prev) => {
      const next = normalizeColumns(prev.includes(column) ? prev.filter((c) => c !== column) : [...prev, column]);
      setStoredColumns(next);
      return next;
    });
  }, []);

  // Genre catalog may still be loading, so fall back to the raw ID
  const genreLabel = useMemo(() => {
    const labels = new Map(genreOptions?.map(({ id, label }) => [id, label]));
    return (id) => labels.get(id) ?? id;
  }, [genreOptions]);

  // Current sort option
  const currentSort = SORT_OPTIONS[sortIndex];

  // Toggle sort option and persist
  const handleToggleSort = useCallback(() => {
    setSortIndex((prev) => {
      const next = (prev + 1) % SORT_OPTIONS.length;
      setStoredSortIndex(next);
      return next;
    });
  }, []);

  const displaySongs = useMemo(() => {
    if (!library.songs?.length) return [];

    const cacheKey = `${songFilter?.id ?? 'all'}::${textFilter}::${currentSort.field}::${currentSort.direction}`;
    return getCachedViewData(library.songs, cacheKey, () => {
      const songs = filterSongsByText(
        songFilter ? library.songs.filter(song => song.id === songFilter.id) : library.songs,
        textFilter
      );

      const { field, direction } = currentSort;
      return [...songs].sort((a, b) => {
        let comparison = 0;
        if (field === 'id') {
          comparison = a.id - b.id;
        } else if (field === 'title') {
          const aTitle = (a.title || '').toLowerCase();
          const bTitle = (b.title || '').toLowerCase();
          comparison = aTitle.localeCompare(bTitle);
        }
        return direction === 'desc' ? -comparison : comparison;
      });
    });
  }, [library.songs, songFilter, textFilter, currentSort]);

  // Handle page size change and persist
  const handlePageSizeChange = useCallback((newSize) => {
    setPageSize(newSize);
    setCurrentPage(1);
    setStoredPageSize(newSize);
    setStoredPage(1);
  }, []);

  // Handle page change and persist
  const handlePageChange = useCallback((page) => {
    setCurrentPage(page);
    setStoredPage(page);
  }, []);

  // Multiselect state
  const {
    selectedItems,
    selectedCount,
    allSelected,
    someSelected,
    hasSelection,
    toggleItem,
    selectAll,
    deselectAll,
    isSelected,
  } = useMultiSelect(displaySongs);

  // Clear selection when the filter changes or the library reloads
  // (song IDs are renumbered by compaction, so an old selection could point at other songs)
  useEffect(() => {
    deselectAll();
  }, [songFilter, textFilter, library.songs, deselectAll]);

  // Exit select mode handler - clears selection and disables mode
  const handleExitSelectMode = useCallback(() => {
    deselectAll();
    setIsSelectMode(false);
  }, [deselectAll]);

  // Toggle select mode
  const handleToggleSelectMode = useCallback(() => {
    if (isSelectMode) {
      handleExitSelectMode();
    } else {
      setIsSelectMode(true);
    }
  }, [isSelectMode, handleExitSelectMode]);

  const handleTitleClick = useCallback((song) => {
    // Navigate to Player with song data to trigger playback
    navigate(`/player?tab=${TABS.SONGS}`, { 
      state: { 
        playSong: song,
        playContext: library.songs // Provide all songs as context for next/prev
      } 
    });
  }, [navigate, library.songs]);

  const handleArtistClick = useCallback((artistId) => {
    navigate(`/player/artist/${artistId}`);
  }, [navigate]);

  const handleAlbumClick = useCallback((albumId) => {
    navigate(`/player/album/${albumId}`);
  }, [navigate]);

  // Handle bulk delete
  const handleDeleteSelected = useCallback(() => {
    if (selectedItems.length > 0 && onDeleteSongs) {
      onDeleteSongs(selectedItems);
      handleExitSelectMode();
    }
  }, [selectedItems, onDeleteSongs, handleExitSelectMode]);

  // Handle bulk move to another album
  const handleMoveSelected = useCallback(() => {
    onMoveSongs?.(selectedItems);
    handleExitSelectMode();
  }, [selectedItems, onMoveSongs, handleExitSelectMode]);

  // Handle select all checkbox toggle
  const handleSelectAllToggle = useCallback(() => {
    if (allSelected) {
      deselectAll();
    } else {
      selectAll();
    }
  }, [allSelected, deselectAll, selectAll]);

  // Handle individual checkbox toggle (with shift+click support)
  const handleCheckboxToggle = useCallback((song, index, event) => {
    toggleItem(song.id, index, event?.shiftKey);
  }, [toggleItem]);

  // Render action menu for each song row
  const renderActions = useCallback((song) => (
    <ActionMenu
      items={[
        { label: 'Edit', onClick: () => onEditSong?.(song) },
        { label: 'Add to playlist', onClick: () => setPlaylistSongs([song]) },
        { label: 'Move to album', onClick: () => onMoveSongs?.([song]) },
        { label: 'Delete', onClick: () => onDeleteSong?.(song), variant: 'danger' },
      ]}
    />
  ), [onEditSong, onDeleteSong, onMoveSongs]);

  const isEmpty = library.songs.length > 0;

  return (
    <div className={styles.container}>
      {/* Filter indicator bar */}
      {songFilter && (
        <FilterBar
          label={songFilter.title}
          sublabel={`by ${songFilter.artistName}`}
          onClear={onClearFilter}
        />
      )}
      <QueryFilterBar tab={TABS.SONGS} />

      {/* Toolbar row - Select mode toggle and selection actions */}
      <div className={styles.toolbar}>
        { isEmpty && (
          <div className={styles.toolbarLeft}>
              <button
              type="button"
              className={`${styles.selectModeBtn} ${isSelectMode ? styles.selectModeActive : ''}`}
              onClick={handleToggleSelectMode}
              aria-pressed={isSelectMode}
            >
              {isSelectMode ? 'Cancel' : 'Select'}
            </button>
            <button
              type="button"
              className={styles.sortBtn}
              onClick={handleToggleSort}
              title="Change sort order"
            >
              Sort: {currentSort.label}
            </button>
            <ColumnPicker columns={columns} onToggle={handleToggleColumn} />
          </div>
        )}
     

        {/* Selection actions - shown when in select mode with items selected */}
        {isSelectMode && hasSelection && (
          <div className={styles.selectionInfo}>
            <span className={styles.selectionCount}>
              {selectedCount} selected
            </span>
            <button
              type="button"
              className={styles.selectionActionBtn}
              onClick={() => setPlaylistSongs(selectedItems)}
            >
              Add to playlist
            </button>
            <button
              type="button"
              className={styles.selectionActionBtn}
              onClick={handleMoveSelected}
            >
              Move to album
            </button>
            <button
              type="button"
              className={styles.selectionActionBtn}
              onClick={handleDeleteSelected}
            >
              Delete
            </button>
          </div>
        )}
      </div>
      
      <SongTable
        songs={displaySongs}
        variant="table"
        columns={columns}
        genreLabel={genreLabel}
        pageSize={pageSize}
        initialPage={currentPage}
        pageSizeOptions={PAGE_SIZE_OPTIONS}
        onPageSizeChange={handlePageSizeChange}
        onPageChange={handlePageChange}
        onTitleClick={handleTitleClick}
        onArtistClick={handleArtistClick}
        onAlbumClick={handleAlbumClick}
        renderActions={renderActions}
        emptyMessage="No songs in library"
        // Multiselect props - only show checkboxes when in select mode
        showCheckboxes={isSelectMode}
        isSelected={isSelected}
        onCheckboxToggle={handleCheckboxToggle}
        allSelected={allSelected}
        someSelected={someSelected}
        onSelectAllToggle={handleSelectAllToggle}
      />

      {playlistSongs && (
        <AddToPlaylistModal songs={playlistSongs} onClose={() => setPlaylistSongs(null)} />
      )}
    </div>
  );
}
