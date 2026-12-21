import { NavLink, Navigate, Route, Routes } from 'react-router-dom';
import styles from './Settings.module.css';
import ThemeSettings, { GenreSuggestions } from '../../components/ThemeSettings';
import LogsSection from './LogsSection';

const SECTIONS = [
    // Absolute paths: in a splat route, React Router v7 resolves relative links from the full URL.
    { to: '/settings/theme', label: 'Theme' },
    { to: '/settings/genres', label: 'Genres' },
    { to: '/settings/logs', label: 'Developer logs' },
];

export default function Settings() {
    return (
        <div className={styles.settings}>
            <h1 className={styles.title}>Settings</h1>
            <div className={styles.body}>
                <nav className={styles.sectionList} aria-label="Settings sections">
                    {SECTIONS.map(({ to, label }) => (
                        <NavLink
                            key={to}
                            to={to}
                            className={({ isActive }) => `${styles.sectionLink} ${isActive ? styles.active : ''}`}
                        >
                            {label}
                        </NavLink>
                    ))}
                </nav>
                <div className={styles.panel}>
                    <Routes>
                        <Route index element={<Navigate to="/settings/theme" replace />} />
                        <Route path="theme" element={<ThemeSettings />} />
                        <Route path="genres" element={<GenreSuggestions />} />
                        <Route path="logs" element={<LogsSection />} />
                        <Route path="*" element={<Navigate to="/settings/theme" replace />} />
                    </Routes>
                </div>
            </div>
        </div>
    );
}
