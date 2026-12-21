import { useEffect, useState } from 'react';
import { useGenreCatalog } from '../../hooks/useGenreCatalog';
import { getLibraryPath } from '../../services/libraryService';
import styles from './ThemeSettings.module.css';

function CustomGenreList({ libraryPath }) {
    const { options, error, removeGenre } = useGenreCatalog(libraryPath);
    const [removingId, setRemovingId] = useState(null);
    const [removalError, setRemovalError] = useState('');
    const customGenres = options?.filter(option => option.id.startsWith('custom:'));

    async function remove(id) {
        setRemovingId(id);
        setRemovalError('');
        try {
            await removeGenre(id);
        } catch (reason) {
            setRemovalError(String(reason));
        } finally {
            setRemovingId(null);
        }
    }

    if (error) return <p role="alert" className={styles.hint}>Could not load custom genres.</p>;
    if (!customGenres) return <p role="status" className={styles.hint}>Loading custom genres</p>;
    if (!customGenres.length) return <p className={styles.hint}>No custom genres.</p>;

    return <>
        {removalError && <p role="alert" className={styles.hint}>{removalError}</p>}
        <ul className={styles.themeList} aria-label="Custom genres">
            {customGenres.map(({ id, label }) => (
                <li key={id} className={styles.genreRow}>
                    <span>{label}</span>
                    <button
                        type="button"
                        className={styles.btn}
                        aria-label={`Remove ${label}`}
                        disabled={removingId !== null}
                        onClick={() => remove(id)}
                    >{removingId === id ? 'Removing' : 'Remove'}</button>
                </li>
            ))}
        </ul>
    </>;
}

export default function CustomGenres() {
    const [libraryPath, setLibraryPath] = useState(undefined);
    const [error, setError] = useState(false);

    useEffect(() => {
        let active = true;
        getLibraryPath().then(path => {
            if (active) setLibraryPath(path);
        }).catch(() => {
            if (active) setError(true);
        });
        return () => { active = false; };
    }, []);

    return <section className={styles.genreSection} aria-label="Custom genres">
        <h3>Custom genres</h3>
        {error && <p role="alert" className={styles.hint}>Could not load the library location.</p>}
        {!error && libraryPath === undefined && <p role="status" className={styles.hint}>Loading library</p>}
        {libraryPath === null && <p className={styles.hint}>No library selected.</p>}
        {libraryPath && <CustomGenreList libraryPath={libraryPath} />}
    </section>;
}