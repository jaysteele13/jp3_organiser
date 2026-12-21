import { attachLogger } from '@tauri-apps/plugin-log';
import { parseRecord } from '../utils/devLogFormat';

export const MAX_LINES = 500;

export function createDevLogStore(maxLines = MAX_LINES) {
  let lines = [];
  let nextId = 1;
  const listeners = new Set();
  const notify = () => listeners.forEach((listener) => listener());

  return {
    push(line) {
      lines = [...lines.slice(-(maxLines - 1)), { ...line, id: nextId++ }];
      notify();
    },
    clear() {
      lines = [];
      notify();
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    getSnapshot: () => lines,
  };
}

export const devLogStore = createDevLogStore();

// Outside Tauri (plain browser, tests) there is no backend to listen to, so do nothing.
export function startDevLogCapture() {
  attachLogger((record) => devLogStore.push(parseRecord(record))).catch(() => {});
}
