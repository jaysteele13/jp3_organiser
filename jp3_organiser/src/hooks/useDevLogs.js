import { useSyncExternalStore } from 'react';
import { devLogStore } from '../services/devLogStore';

export function useDevLogs() {
  return useSyncExternalStore(devLogStore.subscribe, devLogStore.getSnapshot);
}
