import { useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useDevLogs, useJobs } from '../../hooks';
import { JobRows } from '../../components/ProgressBar';
import { devLogStore } from '../../services/devLogStore';
import { SOURCES, clockTime, filterLines, isApiLine, toCopyText } from '../../utils/devLogFormat';
import styles from './LogsSection.module.css';

export default function LogsSection() {
    const lines = useDevLogs();
    const jobs = useJobs();
    const [level, setLevel] = useState('info');
    const [sources, setSources] = useState(SOURCES);
    const [copied, setCopied] = useState(false);
    const listRef = useRef(null);
    const stickToBottom = useRef(true);

    const visible = useMemo(() => filterLines(lines, { level, sources }), [lines, level, sources]);

    useLayoutEffect(() => {
        const list = listRef.current;
        if (list && stickToBottom.current) list.scrollTop = list.scrollHeight;
    }, [visible]);

    const onScroll = () => {
        const list = listRef.current;
        stickToBottom.current = list.scrollHeight - list.scrollTop - list.clientHeight < 8;
    };

    const toggleSource = (source) =>
        setSources((current) =>
            current.includes(source) ? current.filter((s) => s !== source) : [...current, source]
        );

    const copy = async () => {
        await navigator.clipboard.writeText(toCopyText(visible));
        setCopied(true);
        setTimeout(() => setCopied(false), 1500);
    };

    return (
        <section className={styles.logs} aria-label="Developer logs">
            <div className={styles.running}>
                <h2 className={styles.runningTitle}>Running now</h2>
                {jobs.length ? <JobRows jobs={jobs} /> : <span className={styles.count}>Nothing running</span>}
            </div>
            <div className={styles.controls}>
                <fieldset className={styles.sources}>
                    <legend className={styles.srOnly}>Sources</legend>
                    {SOURCES.map((source) => (
                        <label key={source} className={styles.check}>
                            <input
                                type="checkbox"
                                checked={sources.includes(source)}
                                onChange={() => toggleSource(source)}
                            />
                            {source}
                        </label>
                    ))}
                </fieldset>
                <label className={styles.check}>
                    Level
                    <select value={level} onChange={(e) => setLevel(e.target.value)} className={styles.select}>
                        <option value="info">info</option>
                        <option value="debug">debug</option>
                    </select>
                </label>
                <button type="button" className={styles.btn} onClick={copy} disabled={!visible.length}>
                    {copied ? 'Copied' : 'Copy'}
                </button>
                <button type="button" className={styles.btn} onClick={devLogStore.clear} disabled={!lines.length}>
                    Clear
                </button>
            </div>

            <p className={styles.count} role="status">
                Showing {visible.length} of {lines.length}
            </p>

            <ol className={styles.list} ref={listRef} onScroll={onScroll}>
                {visible.length === 0 && <li className={styles.empty}>No background activity yet</li>}
                {visible.map((line) => (
                    <li key={line.id} className={`${styles.line} ${styles[line.level] ?? ''}`}>
                        <span className={styles.time}>{clockTime(line.time)}</span>
                        <span className={styles.level}>{line.level.toUpperCase()}</span>
                        <span className={styles.source}>{line.source}</span>
                        {isApiLine(line.message) && <span className={styles.badge}>API</span>}
                        <span className={styles.message}>{line.message}</span>
                    </li>
                ))}
            </ol>
        </section>
    );
}
