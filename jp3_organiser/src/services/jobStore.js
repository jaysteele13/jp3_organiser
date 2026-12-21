export function createJobStore() {
  let jobs = [];
  let nextId = 1;
  const listeners = new Set();
  const notify = () => listeners.forEach((listener) => listener());

  return {
    start({ kind, label, total = null }) {
      const id = nextId++;
      jobs = [...jobs, { id, kind, label, total, done: 0, failed: 0 }];
      notify();
      return id;
    },
    update(id, patch) {
      if (!jobs.some((job) => job.id === id)) return;
      jobs = jobs.map((job) => (job.id === id ? { ...job, ...patch } : job));
      notify();
    },
    finish(id) {
      if (!jobs.some((job) => job.id === id)) return;
      jobs = jobs.filter((job) => job.id !== id);
      notify();
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    getSnapshot: () => jobs,
  };
}

export const jobStore = createJobStore();

export function hasFailures(job) {
  return job.failed > 0;
}

export function jobText(job) {
  return job.total == null ? job.label : `${job.label} · ${job.done} / ${job.total}`;
}
