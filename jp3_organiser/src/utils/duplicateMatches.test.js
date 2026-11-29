import { describe, expect, it } from 'vitest';
import { findBatchDuplicate, groupMatches, matchedSongIds } from './duplicateMatches';

const file = (fileName, fingerprint, fileSize) => ({ fileName, fingerprint, fileSize });
const matched = (kind, songId, extra = {}) => ({ duplicate: { kind, songId }, ...extra });

describe('findBatchDuplicate', () => {
  it('reports later files with the same fingerprint as matches of the first', () => {
    const seen = new Map();

    expect(findBatchDuplicate(seen, file('a.mp3', '180:AQAD', 100))).toBeNull();
    expect(findBatchDuplicate(seen, file('copy.mp3', '180:AQAD', 100))).toMatchObject({
      kind: 'exact', songId: null, title: 'a.mp3',
    });
    expect(findBatchDuplicate(seen, file('retagged.mp3', '180:AQAD', 120)).kind).toBe('possible');
    expect(findBatchDuplicate(seen, file('other.mp3', '200:ZZZZ', 100))).toBeNull();
  });

  it('never matches files that have no fingerprint', () => {
    const seen = new Map();

    expect(findBatchDuplicate(seen, file('a.mp3', null, 100))).toBeNull();
    expect(findBatchDuplicate(seen, file('b.mp3', null, 100))).toBeNull();
  });
});

describe('groupMatches', () => {
  it('lists only possible duplicates the user has not settled', () => {
    const files = [
      matched('exact', 1),
      matched('possible', 2),
      matched('possible', 3, { useLibrarySong: true }),
    ];

    const { exact, possible } = groupMatches(files);

    expect(exact.map((f) => f.duplicate.songId)).toEqual([1, 3]);
    expect(possible.map((f) => f.duplicate.songId)).toEqual([2]);
  });
});

describe('matchedSongIds', () => {
  it('returns each library song once and skips batch-only and unsettled matches', () => {
    const files = [
      matched('exact', 5),
      matched('exact', 5),
      matched('exact', null),
      matched('possible', 6),
      matched('possible', 7, { useLibrarySong: true }),
    ];

    expect(matchedSongIds(files)).toEqual([5, 7]);
  });
});
