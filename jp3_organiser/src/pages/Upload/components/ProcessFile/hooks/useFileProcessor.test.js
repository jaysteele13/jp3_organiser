import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }));

const { applyUploadContext } = await import('./useFileProcessor');
const { withGenre, MetadataStatus } = await import('../../../../../services');
const { UPLOAD_MODE } = await import('../../../../../utils');

const looked = {
  metadataStatus: MetadataStatus.COMPLETE,
  metadata: { title: 'Song', artist: 'Found', album: 'Found', genre: 'jazz' },
};

describe('album genre chosen by the user', () => {
  it('is set before lookup so the backend skips its own lookup', () => {
    expect(withGenre({ metadata: { title: 'Song' } }, 'rock').metadata).toEqual({ title: 'Song', genre: 'rock' });
    const file = { metadata: { genre: null } };
    expect(withGenre(file, null)).toBe(file);
  });

  it('replaces any looked-up genre in album mode', () => {
    const context = { album: 'Album', artist: 'Artist', genre: 'rock' };
    expect(applyUploadContext(looked, UPLOAD_MODE.ALBUM, context).metadata.genre).toBe('rock');
  });

  it('keeps the looked-up genre when no album genre was chosen', () => {
    const context = { album: 'Album', artist: 'Artist', genre: null };
    expect(applyUploadContext(looked, UPLOAD_MODE.ALBUM, context).metadata.genre).toBe('jazz');
  });
});
