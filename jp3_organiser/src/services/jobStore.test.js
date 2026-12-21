import { describe, expect, it, vi } from 'vitest';
import { createJobStore, hasFailures, jobText } from './jobStore';

describe('jobStore', () => {
  it('starts, updates and finishes a job', () => {
    const store = createJobStore();
    const id = store.start({ kind: 'lookup', label: 'Looking up songs', total: 40 });

    expect(store.getSnapshot()).toEqual([
      { id, kind: 'lookup', label: 'Looking up songs', total: 40, done: 0, failed: 0 },
    ]);

    store.update(id, { done: 12 });
    expect(jobText(store.getSnapshot()[0])).toBe('Looking up songs · 12 / 40');

    store.finish(id);
    expect(store.getSnapshot()).toEqual([]);
  });

  it('shows the label only when there is no total', () => {
    const store = createJobStore();
    store.start({ kind: 'cover', label: 'Searching covers' });
    expect(jobText(store.getSnapshot()[0])).toBe('Searching covers');
  });

  it('flags a job once any item failed', () => {
    const store = createJobStore();
    const id = store.start({ kind: 'lookup', label: 'Looking up songs', total: 3 });
    expect(hasFailures(store.getSnapshot()[0])).toBe(false);

    store.update(id, { done: 1, failed: 1 });
    expect(hasFailures(store.getSnapshot()[0])).toBe(true);
  });

  it('removes the job when the work throws and finish runs in finally', async () => {
    const store = createJobStore();
    const work = async () => {
      const id = store.start({ kind: 'fingerprint', label: 'Fingerprinting library' });
      try {
        throw new Error('backend down');
      } finally {
        store.finish(id);
      }
    };

    await expect(work()).rejects.toThrow('backend down');
    expect(store.getSnapshot()).toEqual([]);
  });

  it('ignores updates and finishes for unknown jobs and notifies listeners on change', () => {
    const store = createJobStore();
    const listener = vi.fn();
    store.subscribe(listener);

    store.update(99, { done: 1 });
    store.finish(99);
    expect(listener).not.toHaveBeenCalled();

    const id = store.start({ kind: 'cover', label: 'Finding album covers', total: 2 });
    store.finish(id);
    expect(listener).toHaveBeenCalledTimes(2);
  });
});
