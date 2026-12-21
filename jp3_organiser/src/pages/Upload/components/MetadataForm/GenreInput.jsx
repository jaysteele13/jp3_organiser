import { useEffect, useId, useMemo, useState } from 'react';
import styles from './GenreInput.module.css';

const MAX_LABEL_LENGTH = 64;
const DROPDOWN_HEIGHT = 204; // .dropdown max-height plus its offset

// The fixed PlayerBar covers the bottom of the window, so open upward when it would hide the list.
function shouldOpenUp(input) {
  const playerBar = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--player-bar-height')) || 0;
  const rect = input.getBoundingClientRect();
  const below = window.innerHeight - playerBar - rect.bottom;
  return below < DROPDOWN_HEIGHT && rect.top > below;
}

/**
 * Type-to-search genre picker. Offers to create a library genre when nothing matches.
 * An empty box on blur or Enter means no genre.
 */
export default function GenreInput({ id, value, options, loadError, canCreate, onChange, onCreate, className }) {
  const listId = useId();
  const [query, setQuery] = useState(null);
  const [typed, setTyped] = useState(false);
  const [highlighted, setHighlighted] = useState(0);
  const [creating, setCreating] = useState(false);
  const [createError, setCreateError] = useState('');
  const [openUp, setOpenUp] = useState(false);

  const selectedLabel = options?.find(option => option.id === value)?.label ?? '';
  const isOpen = query !== null;
  const term = (query ?? '').trim();

  const items = useMemo(() => {
    if (!isOpen || !options) return [];
    const search = typed ? term.toLowerCase() : '';
    const matches = options
      .filter(option => option.label.toLowerCase().includes(search))
      .sort((a, b) => Number(b.label.toLowerCase().startsWith(search)) - Number(a.label.toLowerCase().startsWith(search)));
    const exists = options.some(option => option.label.toLowerCase() === search);
    const creatable = canCreate && search && !exists && term.length <= MAX_LABEL_LENGTH;
    return creatable ? [...matches, { create: term }] : matches;
  }, [isOpen, options, typed, term, canCreate]);

  const active = Math.min(highlighted, items.length - 1);
  const optionId = index => `${listId}-option-${index}`;

  useEffect(() => {
    if (isOpen && active >= 0) {
      document.getElementById(`${listId}-option-${active}`)?.scrollIntoView?.({ block: 'nearest' });
    }
  }, [isOpen, active, listId]);

  const close = () => {
    setQuery(null);
    setTyped(false);
  };

  async function choose(item) {
    if (!item.create) {
      onChange(item.id);
      close();
      return;
    }
    setCreating(true);
    setCreateError('');
    try {
      onChange(await onCreate(item.create));
      close();
    } catch (error) {
      setCreateError(String(error));
    } finally {
      setCreating(false);
    }
  }

  function handleBlur() {
    if (creating) return;
    if (typed && !term) onChange('');
    close();
  }

  function handleKeyDown(event) {
    if (event.nativeEvent.isComposing || creating) return;
    switch (event.key) {
      case 'ArrowDown':
      case 'ArrowUp':
        event.preventDefault();
        if (!isOpen) {
          setOpenUp(shouldOpenUp(event.currentTarget));
          setQuery(selectedLabel);
        }
        setHighlighted(Math.max(0, Math.min(active + (event.key === 'ArrowDown' ? 1 : -1), items.length - 1)));
        break;
      case 'Enter':
        if (!isOpen) break;
        event.preventDefault();
        if (typed && !term) {
          onChange('');
          close();
        } else if (items[active]) {
          choose(items[active]);
        }
        break;
      case 'Escape':
        if (isOpen) {
          event.preventDefault();
          close();
        }
        break;
      default:
        break;
    }
  }

  const placeholder = !options
    ? (loadError ? 'Genres unavailable' : 'Loading genres')
    : value && !selectedLabel ? 'Genre unavailable' : 'Type to search genres';

  return (
    <div className={styles.container}>
      <input
        id={id}
        type="text"
        role="combobox"
        aria-autocomplete="list"
        aria-expanded={isOpen}
        aria-controls={listId}
        aria-activedescendant={isOpen && active >= 0 ? optionId(active) : undefined}
        className={className}
        value={query ?? selectedLabel}
        placeholder={placeholder}
        disabled={!options}
        readOnly={creating}
        maxLength={MAX_LABEL_LENGTH}
        onFocus={event => {
          setOpenUp(shouldOpenUp(event.target));
          setQuery(selectedLabel);
          setHighlighted(0);
          event.target.select();
        }}
        onChange={event => {
          setQuery(event.target.value);
          setTyped(true);
          setHighlighted(0);
          setCreateError('');
        }}
        onBlur={handleBlur}
        onKeyDown={handleKeyDown}
      />
      {isOpen && (
        <ul id={listId} role="listbox" className={`${styles.dropdown} ${openUp ? styles.up : ''}`}>
          {items.length === 0 && <li className={styles.empty}>No matching genres</li>}
          {items.map((item, index) => (
            <li
              key={item.create ? 'create' : item.id}
              id={optionId(index)}
              role="option"
              aria-selected={index === active}
              className={`${styles.item} ${index === active ? styles.highlighted : ''} ${item.create ? styles.create : ''}`}
              onMouseDown={event => event.preventDefault()}
              onMouseEnter={() => setHighlighted(index)}
              onClick={() => choose(item)}
            >
              {item.create ? (creating ? `Creating "${item.create}"…` : `Create genre "${item.create}"`) : item.label}
            </li>
          ))}
        </ul>
      )}
      {createError && <span role="alert" className={styles.error}>{createError}</span>}
    </div>
  );
}
