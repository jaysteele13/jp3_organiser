import { describe, expect, it } from 'vitest';
import {
  SOURCES,
  filterLines,
  isApiLine,
  parseRecord,
  targetToSource,
  toCopyText,
} from './devLogFormat';

const SEP = '\u001f';

describe('targetToSource', () => {
  it.each([
    ['jp3_genre', 'Genre'],
    ['jp3_acoustid', 'AcoustID'],
    ['jp3_fingerprint', 'Fingerprint'],
    ['jp3_cover', 'Cover art'],
  ])('maps %s to %s', (target, source) => {
    expect(targetToSource(target)).toBe(source);
  });

  it('maps anything else to Other', () => {
    expect(targetToSource('reqwest::connect')).toBe('Other');
    expect(targetToSource('jp3_organiser_lib::services::x')).toBe('Other');
  });

  it('lists every source once, Other last', () => {
    expect(SOURCES).toEqual(['Genre', 'AcoustID', 'Fingerprint', 'Cover art', 'Other']);
  });
});

describe('parseRecord', () => {
  it('splits target and message and names the level', () => {
    const line = parseRecord({ level: 3, message: `jp3_genre${SEP}found 2 genres` }, 1000);
    expect(line).toMatchObject({ time: 1000, level: 'info', source: 'Genre', message: 'found 2 genres' });
  });

  it('treats a message without a separator as Other', () => {
    const line = parseRecord({ level: 4, message: 'plain text' }, 1000);
    expect(line).toMatchObject({ level: 'warn', source: 'Other', message: 'plain text' });
  });
});

describe('isApiLine', () => {
  it('detects lines that start with "HTTP "', () => {
    expect(isApiLine('HTTP GET api.acoustid.org/v2/lookup')).toBe(true);
    expect(isApiLine('AcoustID HTTP 429: rate limited')).toBe(false);
  });
});

describe('filterLines', () => {
  const lines = [
    { id: 1, level: 'debug', source: 'Genre', message: 'a' },
    { id: 2, level: 'info', source: 'Genre', message: 'b' },
    { id: 3, level: 'warn', source: 'Other', message: 'c' },
    { id: 4, level: 'error', source: 'AcoustID', message: 'd' },
  ];

  it('hides debug at the info level', () => {
    expect(filterLines(lines, { level: 'info', sources: SOURCES }).map((l) => l.id)).toEqual([2, 3, 4]);
  });

  it('shows debug at the debug level', () => {
    expect(filterLines(lines, { level: 'debug', sources: SOURCES })).toHaveLength(4);
  });

  it('keeps only the chosen sources', () => {
    expect(filterLines(lines, { level: 'debug', sources: ['Other'] }).map((l) => l.id)).toEqual([3]);
  });
});

describe('toCopyText', () => {
  it('writes one HH:MM:SS LEVEL source message line per entry', () => {
    const time = new Date(2026, 0, 1, 9, 5, 7).getTime();
    const text = toCopyText([
      { time, level: 'info', source: 'Genre', message: 'one' },
      { time, level: 'warn', source: 'Cover art', message: 'two' },
    ]);
    expect(text).toBe('09:05:07 INFO Genre one\n09:05:07 WARN Cover art two');
  });
});
