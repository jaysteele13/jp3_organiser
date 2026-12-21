import { useNavigate } from 'react-router-dom';
import { useJobs } from '../../hooks/useJobs';
import { hasFailures, jobText } from '../../services/jobStore';
import styles from './ProgressBar.module.css';

export function JobRows({ jobs }) {
    return jobs.map((job) => (
        <span key={job.id} className={`${styles.row} ${hasFailures(job) ? styles.failed : ''}`}>
            {jobText(job)}
            {hasFailures(job) && ` · ${job.failed} failed`}
        </span>
    ));
}

export default function ProgressBar() {
    const jobs = useJobs();
    const navigate = useNavigate();

    if (!jobs.length) return null;

    return (
        <button
            type="button"
            className={styles.bar}
            onClick={() => navigate('/settings/logs')}
            title="Open developer logs"
            aria-live="polite"
        >
            <JobRows jobs={jobs} />
        </button>
    );
}
