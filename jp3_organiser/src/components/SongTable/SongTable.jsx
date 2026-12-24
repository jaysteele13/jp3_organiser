/**
 * SongTable Component
 * 
 * Reusable song list component with pagination.
 * Supports two display variants: 'table' (traditional rows) and 'card' (Spotify-style).
 * 
 * Note: Search is handled externally via the "/" command bar.
**/

import React, { useCallback } from 'react';
import { useSongTableState } from './useSongTableState';
import SongTableRow from './SongTableRow';
import SongTableCard from './SongTableCard';
import styles from './SongTable.module.css';

const DEFAULT_PAGE_SIZE = 25;
const DEFAULT_PAGE_SIZE_OPTIONS = [10, 25, 50, 100];
const DEFAULT_COLUMNS = ['title', 'artist', 'album', 'duration'];

// Column header labels
const COLUMN_LABELS = {
  title: 'Title',
  artist: 'Artist',
  album: 'Album',
  year: 'Year',
  genre: 'Genre',
  duration: 'Duration',
  path: 'Path',
};

function SongTable({
  songs = [],
  variant = 'table',
  pageSize = DEFAULT_PAGE_SIZE,
  initialPage = 1,
  pageSizeOptions = DEFAULT_PAGE_SIZE_OPTIONS,
  onPageSizeChange,
  onPageChange,
  emptyMessage = 'No songs available',
  columns = DEFAULT_COLUMNS,
  genreLabel,
  renderActions,
  onRowClick,
  onTitleClick,
  onArtistClick,
  onAlbumClick,
  highlightId,
  showTrackNumber = false,
  cardSubtitle,
  renderCard,
  // Multiselect props
  showCheckboxes = false,
  isSelected,
  onCheckboxToggle,
  allSelected = false,
  someSelected = false,
  onSelectAllToggle,
}) {
  const state = useSongTableState({
    songs,
    pageSize,
    initialPage,
    onPageChange,
  });

  const {
    paginatedSongs,
    totalItems,
    totalPages,
    currentPage,
    itemsPerPage,
    hasNextPage,
    hasPreviousPage,
    startIndex,
    endIndex,
    updateItemsPerPage,
    goToNextPage,
    goToPreviousPage,
    goToFirstPage,
    goToLastPage,
  } = state;

  const handlePageSizeChange = useCallback((e) => {
    const newSize = Number(e.target.value);
    updateItemsPerPage(newSize);
    onPageSizeChange?.(newSize);
  }, [updateItemsPerPage, onPageSizeChange]);

  // Calculate the actual display index for each song (accounting for pagination)
  const getDisplayIndex = useCallback((index) => {
    return startIndex - 1 + index;
  }, [startIndex]);

  // Check if songs array is empty
  const isEmpty = songs.length === 0;

  return (
    <div className={styles.container}>
      {/* Content Area */}
      {isEmpty ? (
        <div className={styles.emptyState}>{emptyMessage}</div>
      ) : variant === 'table' ? (
        /* Table Variant */
        <div className={styles.tableContainer}>
          <table className={styles.table}>
            <thead>
              <tr>
                {showCheckboxes && (
                  <th className={styles.thCheckbox}>
                    <input
                      type="checkbox"
                      className={`${styles.checkbox} ${styles.checkboxAll}`}
                      checked={allSelected}
                      ref={(el) => {
                        if (el) el.indeterminate = someSelected;
                      }}
                      onChange={onSelectAllToggle}
                      aria-label="Select all"
                    />
                  </th>
                )}
                <th className={styles.thIndex}>#</th>
                {columns.includes('title') && <th className={styles.thTitle}>{COLUMN_LABELS.title}</th>}
                {columns.includes('artist') && <th className={styles.thArtist}>{COLUMN_LABELS.artist}</th>}
                {columns.includes('album') && <th className={styles.thAlbum}>{COLUMN_LABELS.album}</th>}
                {columns.includes('year') && <th className={styles.thYear}>{COLUMN_LABELS.year}</th>}
                {columns.includes('genre') && <th className={styles.thGenre}>{COLUMN_LABELS.genre}</th>}
                {columns.includes('duration') && (
                  <th className={styles.thDuration}>{COLUMN_LABELS.duration}</th>
                )}
                {columns.includes('path') && <th className={styles.thPath}>{COLUMN_LABELS.path}</th>}
                {renderActions && <th className={styles.thActions}></th>}
              </tr>
            </thead>
            <tbody>
              {paginatedSongs.map((song, index) => (
                <SongTableRow
                  key={song.id}
                  song={song}
                  index={getDisplayIndex(index)}
                  isHighlighted={highlightId === song.id}
                  columns={columns}
                  genreLabel={genreLabel}
                  onRowClick={onRowClick}
                  onTitleClick={onTitleClick}
                  onArtistClick={onArtistClick}
                  onAlbumClick={onAlbumClick}
                  renderActions={renderActions}
                  showCheckbox={showCheckboxes}
                  isSelected={isSelected?.(song.id)}
                  onCheckboxToggle={(event) => onCheckboxToggle?.(song, getDisplayIndex(index), event)}
                />
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        /* Card Variant */
        <div className={styles.cardList}>
          {paginatedSongs.map((song) => (
            renderCard ? (
              // Custom card component provided
              <React.Fragment key={song.id}>
                {renderCard(song, {
                  isHighlighted: highlightId === song.id,
                  onRowClick,
                  showTrackNumber,
                })}
              </React.Fragment>
            ) : (
              // Default SongTableCard
              <SongTableCard
                key={song.id}
                song={song}
                isHighlighted={highlightId === song.id}
                onRowClick={onRowClick}
                onArtistClick={onArtistClick}
                onAlbumClick={onAlbumClick}
                renderActions={renderActions}
                showTrackNumber={showTrackNumber}
                subtitle={cardSubtitle}
              />
            )
          ))}
        </div>
      )}

      {/* Pagination Controls - always show page size selector */}
      <div className={styles.pagination}>
        <div className={styles.paginationLeft}>
          <label className={styles.pageSizeLabel}>
            Show:
            <select
              className={styles.pageSizeSelect}
              value={itemsPerPage}
              onChange={handlePageSizeChange}
            >
              {pageSizeOptions.map((size) => (
                <option key={size} value={size}>
                  {size}
                </option>
              ))}
            </select>
          </label>
        </div>

        {totalPages > 1 && (
          <>
            <div className={styles.paginationCenter}>
              <button
                className={styles.pageBtn}
                onClick={goToFirstPage}
                disabled={!hasPreviousPage}
                aria-label="First page"
                type="button"
              >
                ««
              </button>
              <button
                className={styles.pageBtn}
                onClick={goToPreviousPage}
                disabled={!hasPreviousPage}
                aria-label="Previous page"
                type="button"
              >
                «
              </button>
              
              <span className={styles.pageInfo}>
                {startIndex}–{endIndex} of {totalItems}
              </span>
              
              <button
                className={styles.pageBtn}
                onClick={goToNextPage}
                disabled={!hasNextPage}
                aria-label="Next page"
                type="button"
              >
                »
              </button>
              <button
                className={styles.pageBtn}
                onClick={goToLastPage}
                disabled={!hasNextPage}
                aria-label="Last page"
                type="button"
              >
                »»
              </button>
            </div>

            <div className={styles.paginationRight}>
              <span className={styles.pageNumber}>
                Page {currentPage} of {totalPages}
              </span>
            </div>
          </>
        )}
      </div>
    </div>
  );
}

export default React.memo(SongTable, (prev, next) => {
  const pKeys = Object.keys(prev);
  if (pKeys.length !== Object.keys(next).length) return false;
  return pKeys.every(k => prev[k] === next[k]);
});
