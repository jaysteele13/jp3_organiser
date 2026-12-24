import { describe, expect, it } from 'vitest';
import { DEFAULT_COLUMNS, normalizeColumns } from './songColumns';

describe('normalizeColumns', () => {
  it('keeps a valid saved list', () => {
    expect(normalizeColumns(['title', 'artist', 'year', 'genre'])).toEqual(['title', 'artist', 'year', 'genre']);
  });

  it('returns the defaults for a missing or non-array value', () => {
    expect(DEFAULT_COLUMNS).toEqual(['title', 'artist', 'album', 'path']);
    expect(normalizeColumns(undefined)).toEqual(DEFAULT_COLUMNS);
    expect(normalizeColumns('artist')).toEqual(DEFAULT_COLUMNS);
  });

  it('drops unknown names, adds title back and uses the fixed order', () => {
    expect(normalizeColumns(['bogus', 'artist'])).toEqual(['title', 'artist']);
    expect(normalizeColumns(['path', 'genre', 'year', 'album', 'title'])).toEqual(['title', 'album', 'year', 'genre', 'path']);
  });
});
