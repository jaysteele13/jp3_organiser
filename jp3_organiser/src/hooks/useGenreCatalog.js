import { useCallback, useEffect, useMemo, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';

const pendingCatalog = { options: null, error: false };
const catalogEvents = new EventTarget();

export function useGenreCatalog(basePath) {
  const [catalog, setCatalog] = useState(null);

  useEffect(() => {
    let active = true;
    function syncCatalog({ detail }) {
      if (detail.basePath !== basePath) return;
      setCatalog(current => current?.basePath === basePath && current.options
        ? { ...current, options: current.options.filter(option => option.id !== detail.id) }
        : current);
    }
    catalogEvents.addEventListener('remove', syncCatalog);
    invoke('get_genre_catalog', { basePath }).then(options => {
      if (active) setCatalog({ basePath, options, error: false });
    }).catch(() => {
      if (active) setCatalog({ basePath, options: null, error: true });
    });
    return () => {
      active = false;
      catalogEvents.removeEventListener('remove', syncCatalog);
    };
  }, [basePath]);

  const addGenre = useCallback(async (label) => {
    const id = await invoke('add_custom_genre', { basePath, label });
    const options = await invoke('get_genre_catalog', { basePath });
    setCatalog(current => current?.basePath === basePath ? { basePath, options, error: false } : current);
    return id;
  }, [basePath]);

  const removeGenre = useCallback(async (id) => {
    await invoke('remove_custom_genre', { basePath, id });
    catalogEvents.dispatchEvent(new CustomEvent('remove', { detail: { basePath, id } }));
  }, [basePath]);

  return useMemo(
    () => ({ ...(catalog?.basePath === basePath ? catalog : pendingCatalog), addGenre, removeGenre }),
    [catalog, basePath, addGenre, removeGenre],
  );
}