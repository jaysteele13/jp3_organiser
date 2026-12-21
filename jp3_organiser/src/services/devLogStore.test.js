import { describe, expect, it, vi } from 'vitest';
import { createDevLogStore } from './devLogStore';

const line = (message) => ({ time: 0, level: 'info', source: 'Other', message });

describe('devLogStore', () => {
  it('drops the oldest lines past the limit', () => {
    const store = createDevLogStore(3);
    ['a', 'b', 'c', 'd'].forEach((m) => store.push(line(m)));
    expect(store.getSnapshot().map((l) => l.message)).toEqual(['b', 'c', 'd']);
  });

  it('gives each line a unique id', () => {
    const store = createDevLogStore(3);
    store.push(line('a'));
    store.push(line('b'));
    const [first, second] = store.getSnapshot();
    expect(first.id).not.toBe(second.id);
  });

  it('returns a new snapshot only when lines change', () => {
    const store = createDevLogStore();
    const before = store.getSnapshot();
    expect(store.getSnapshot()).toBe(before);
    store.push(line('a'));
    expect(store.getSnapshot()).not.toBe(before);
  });

  it('notifies subscribers on push and clear, and stops after unsubscribe', () => {
    const store = createDevLogStore();
    const listener = vi.fn();
    const unsubscribe = store.subscribe(listener);
    store.push(line('a'));
    store.clear();
    expect(listener).toHaveBeenCalledTimes(2);
    expect(store.getSnapshot()).toEqual([]);
    unsubscribe();
    store.push(line('b'));
    expect(listener).toHaveBeenCalledTimes(2);
  });
});
