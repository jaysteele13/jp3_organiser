import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import CustomGenres from './CustomGenres';
import styles from './ThemeSettings.module.css';

export default function GenreSuggestions() {
    const [report, setReport] = useState(null);
    const [error, setError] = useState('');
    const [saving, setSaving] = useState(false);

    useEffect(() => {
        let active = true;
        invoke('get_genre_review').then(value => {
            if (active) setReport(value);
        }).catch(() => {
            if (active) setError('Could not load genre suggestions.');
        });
        return () => { active = false; };
    }, []);

    async function update(command, args) {
        setSaving(true);
        setError('');
        try {
            setReport(await invoke(command, args));
        } catch {
            setError('Could not save genre settings.');
        } finally {
            setSaving(false);
        }
    }

    const setHidden = (key, hidden) => update('set_genre_suggestion_hidden', { key, hidden });

    return (
        <section className={styles.genreSection} aria-label="Genres">
            <CustomGenres />
            <h2>Genre Suggestions</h2>
            {error && <p role="alert" className={styles.hint}>{error}</p>}
            {!report && !error && <p role="status" className={styles.hint}>Loading suggestions</p>}
            {report && <>
                <label className={styles.samplingToggle}>
                    <input
                        type="checkbox"
                        checked={report.sampling}
                        disabled={saving}
                        onChange={event => update('set_genre_review_sampling', { enabled: event.target.checked })}
                    />
                    Collect genre suggestions from uploads
                </label>
                {report.candidates.length === 0 && <p className={styles.hint}>No genre suggestions yet.</p>}
                <ul className={styles.themeList} aria-label="Suggestions">
                    {report.candidates.map(candidate => (
                        <li key={candidate.key} className={styles.genreRow}>
                            <span>{candidate.originals.join(', ')}</span>
                            <small>{candidate.recordingCount} matched tracks · Highest vote: {candidate.highestVote}</small>
                            <button
                                type="button"
                                className={styles.btn}
                                aria-label={`Hide suggestion: ${candidate.key}`}
                                disabled={saving}
                                onClick={() => setHidden(candidate.key, true)}
                            >Hide suggestion</button>
                        </li>
                    ))}
                </ul>
                <h3>Hidden suggestions</h3>
                {report.hidden.length === 0 && <p className={styles.hint}>No hidden suggestions.</p>}
                <ul className={styles.themeList} aria-label="Hidden suggestions">
                    {report.hidden.map(key => (
                        <li key={key} className={styles.genreRow}>
                            <span>{key}</span>
                            <button
                                type="button"
                                className={styles.btn}
                                aria-label={`Restore ${key}`}
                                disabled={saving}
                                onClick={() => setHidden(key, false)}
                            >Restore</button>
                        </li>
                    ))}
                </ul>
            </>}
        </section>
    );
}