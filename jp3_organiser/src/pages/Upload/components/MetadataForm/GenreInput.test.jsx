// @vitest-environment jsdom
import { describe, it, expect, vi, afterEach } from 'vitest';
import { render, screen, fireEvent, waitFor, cleanup } from '@testing-library/react';
import GenreInput from './GenreInput';

const options = [
  { id: 'jazz', label: 'Jazz' },
  { id: 'pop', label: 'Pop' },
  { id: 'r-and-b', label: 'R&B' },
  { id: 'custom:dream-pop', label: 'Dream Pop' },
];

function setup(props = {}) {
  const onChange = vi.fn();
  const onCreate = vi.fn(async () => 'custom:shoegaze');
  render(<GenreInput id="genre" value="" options={options} canCreate onChange={onChange} onCreate={onCreate} {...props} />);
  return { input: screen.getByRole('combobox'), onChange, onCreate };
}

const labels = () => screen.getAllByRole('option').map(option => option.textContent);

afterEach(cleanup);

describe('GenreInput', () => {
  it('lists every genre on focus and filters as you type, starts-with first', () => {
    const { input } = setup();
    fireEvent.focus(input);
    expect(labels()).toEqual(['Jazz', 'Pop', 'R&B', 'Dream Pop']);
    fireEvent.change(input, { target: { value: 'pop' } });
    expect(labels()).toEqual(['Pop', 'Dream Pop']);
  });

  it('selects the highlighted genre with the keyboard', () => {
    const { input, onChange } = setup();
    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: 'pop' } });
    fireEvent.keyDown(input, { key: 'ArrowDown' });
    fireEvent.keyDown(input, { key: 'Enter' });
    expect(onChange).toHaveBeenCalledWith('custom:dream-pop');
  });

  it('offers to create an unknown genre and selects the new id', async () => {
    const { input, onChange, onCreate } = setup();
    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: '  Shoegaze ' } });
    expect(labels()).toEqual(['Create genre "Shoegaze"']);
    fireEvent.click(screen.getByRole('option'));
    expect(onCreate).toHaveBeenCalledWith('Shoegaze');
    await waitFor(() => expect(onChange).toHaveBeenCalledWith('custom:shoegaze'));
  });

  it('does not offer create for an exact match or without a library', () => {
    const { input } = setup();
    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: 'jazz' } });
    expect(labels()).toEqual(['Jazz']);
    cleanup();
    const { input: noLibrary } = setup({ canCreate: false });
    fireEvent.focus(noLibrary);
    fireEvent.change(noLibrary, { target: { value: 'Shoegaze' } });
    expect(screen.queryAllByRole('option')).toHaveLength(0);
  });

  it('shows the create error and keeps the typed text', async () => {
    const { input } = setup({ onCreate: vi.fn(async () => { throw 'Enter a genre name of 1 to 64 characters'; }) });
    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: 'Bad' } });
    fireEvent.click(screen.getByRole('option'));
    expect(await screen.findByRole('alert')).toHaveProperty('textContent', 'Enter a genre name of 1 to 64 characters');
    expect(input.value).toBe('Bad');
  });

  it('clears the genre when the box is emptied, but keeps it when just leaving', () => {
    const { input, onChange } = setup({ value: 'jazz' });
    expect(input.value).toBe('Jazz');
    fireEvent.focus(input);
    fireEvent.blur(input);
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: '' } });
    fireEvent.blur(input);
    expect(onChange).toHaveBeenCalledWith('');
  });

  it('Escape closes without changing the genre', () => {
    const { input, onChange } = setup({ value: 'jazz' });
    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: 'po' } });
    fireEvent.keyDown(input, { key: 'Escape' });
    expect(screen.queryByRole('listbox')).toBeNull();
    expect(input.value).toBe('Jazz');
    expect(onChange).not.toHaveBeenCalled();
  });
});
