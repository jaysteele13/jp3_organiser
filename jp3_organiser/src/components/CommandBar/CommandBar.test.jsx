// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import CommandBar from './CommandBar';
import { EDIT_COMMAND_EVENT } from '../../utils/commandParser';

vi.mock('@tauri-apps/plugin-store', () => ({ load: () => Promise.resolve({ get: async () => [], set: async () => {} }) }));
vi.mock('../../hooks/useLibraryConfig', () => ({ useLibraryConfig: () => ({ libraryPath: null }) }));

function openBar() {
  render(<MemoryRouter><CommandBar /></MemoryRouter>);
  act(() => window.dispatchEvent(new CustomEvent(EDIT_COMMAND_EVENT, { detail: '' })));
  return screen.getByLabelText('Command bar');
}

const helpList = () => screen.queryByRole('list', { name: 'Command bar help' });

afterEach(cleanup);

describe('CommandBar help', () => {
  it('shows the help list when you type "help" and press Enter', () => {
    const input = openBar();
    fireEvent.change(input, { target: { value: 'help' } });
    fireEvent.keyDown(input, { key: 'Enter' });

    expect(helpList()).not.toBeNull();
    expect(helpList().textContent).toContain('library <search>');
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('is read-only: its lines are not options and clicking one changes nothing', () => {
    const input = openBar();
    fireEvent.change(input, { target: { value: 'help' } });
    fireEvent.keyDown(input, { key: 'Enter' });

    expect(screen.queryAllByRole('option')).toEqual([]);
    fireEvent.mouseDown(screen.getByText('library <search>'));
    expect(input.value).toBe('help');
  });

  it('hides the help once you type again', () => {
    const input = openBar();
    fireEvent.change(input, { target: { value: 'help' } });
    fireEvent.keyDown(input, { key: 'Enter' });
    fireEvent.change(input, { target: { value: 'l' } });

    expect(helpList()).toBeNull();
  });
});
