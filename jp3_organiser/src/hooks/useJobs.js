import { useSyncExternalStore } from 'react';
import { jobStore } from '../services/jobStore';

export function useJobs() {
  return useSyncExternalStore(jobStore.subscribe, jobStore.getSnapshot);
}
