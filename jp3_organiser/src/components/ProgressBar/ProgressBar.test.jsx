// @vitest-environment jsdom
import { describe, it, expect, afterEach } from 'vitest';
import { render, screen, fireEvent, cleanup, act } from '@testing-library/react';
import { MemoryRouter, Routes, Route } from 'react-router-dom';
import ProgressBar from './ProgressBar';
import { jobStore } from '../../services/jobStore';

describe('ProgressBar', () => {
  let id;

  afterEach(() => {
    act(() => jobStore.finish(id));
    cleanup();
  });

  it('opens the developer logs when clicked', () => {
    id = jobStore.start({ kind: 'lookup', label: 'Looking up songs', total: 3 });
    render(
      <MemoryRouter initialEntries={['/upload']}>
        <ProgressBar />
        <Routes>
          <Route path="/upload" element={<p>Upload page</p>} />
          <Route path="/settings/logs" element={<p>Developer logs</p>} />
        </Routes>
      </MemoryRouter>
    );

    fireEvent.click(screen.getByTitle('Open developer logs'));

    expect(screen.getByText('Developer logs')).toBeTruthy();
  });
});
