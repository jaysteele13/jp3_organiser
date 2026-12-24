/**
 * ColumnPicker Component
 *
 * "Columns" toolbar button that opens a checkbox list for the Songs tab table.
 * Title is always shown, so it has no checkbox. Closes on outside click or Escape.
 */

import { useState, useRef, useEffect } from 'react';
import { TOGGLEABLE_COLUMNS } from '../../../../../utils/songColumns';
import styles from './SongView.module.css';

const LABELS = { artist: 'Artist', album: 'Album', year: 'Year', genre: 'Genre', path: 'Path' };

export default function ColumnPicker({ columns, onToggle }) {
  const [isOpen, setIsOpen] = useState(false);
  const containerRef = useRef(null);

  useEffect(() => {
    if (!isOpen) return;

    const handleClickOutside = (e) => {
      if (!containerRef.current?.contains(e.target)) setIsOpen(false);
    };
    const handleEscape = (e) => {
      if (e.key === 'Escape') setIsOpen(false);
    };

    document.addEventListener('mousedown', handleClickOutside);
    document.addEventListener('keydown', handleEscape);
    return () => {
      document.removeEventListener('mousedown', handleClickOutside);
      document.removeEventListener('keydown', handleEscape);
    };
  }, [isOpen]);

  return (
    <div className={styles.columnPicker} ref={containerRef}>
      <button
        type="button"
        className={styles.sortBtn}
        onClick={() => setIsOpen((prev) => !prev)}
        aria-expanded={isOpen}
        title="Choose which columns to show"
      >
        Filter
      </button>
      {isOpen && (
        <div className={styles.columnPopover}>
          {TOGGLEABLE_COLUMNS.map((column) => (
            <label key={column} className={styles.columnOption}>
              <input
                type="checkbox"
                checked={columns.includes(column)}
                onChange={() => onToggle(column)}
              />
              {LABELS[column]}
            </label>
          ))}
        </div>
      )}
    </div>
  );
}
