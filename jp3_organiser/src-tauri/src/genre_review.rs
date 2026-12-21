use std::{collections::{BTreeMap, BTreeSet}, sync::Mutex};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_plugin_store::StoreExt;

use crate::{genre_catalog, services::musicbrainz_service::GenreVote};

const STORE: &str = "genre-review.json";
const KEY: &str = "review";
static REVIEW_LOCK: Mutex<()> = Mutex::new(());

#[derive(Default, Deserialize, Serialize)]
struct GenreReview {
    sampling: bool,
    samples: BTreeMap<String, Sample>,
    hidden: BTreeSet<String>,
}

#[derive(Default, Deserialize, Serialize)]
struct Sample {
    originals: BTreeSet<String>,
    recordings: BTreeSet<String>,
    highest_vote: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    key: String,
    originals: Vec<String>,
    recording_count: usize,
    highest_vote: i32,
}

#[derive(Serialize)]
pub(crate) struct GenreReviewReport {
    sampling: bool,
    candidates: Vec<Candidate>,
    hidden: Vec<String>,
}

impl GenreReview {
    fn record(&mut self, recording: &str, votes: &[GenreVote]) -> bool {
        if !self.sampling { return false; }
        let mut changed = false;
        for vote in votes.iter().filter(|vote| vote.count > 0) {
            let key = genre_catalog::normalized_key(&vote.name);
            if key.is_empty() || genre_catalog::normalize(&key).is_some() { continue; }
            let sample = self.samples.entry(key).or_default();
            changed |= sample.recordings.insert(recording.to_owned());
            changed |= sample.originals.insert(vote.name.clone());
            if vote.count > sample.highest_vote {
                sample.highest_vote = vote.count;
                changed = true;
            }
        }
        changed
    }

    fn set_hidden(&mut self, name: &str, hidden: bool) -> bool {
        let key = genre_catalog::normalized_key(name);
        if hidden {
            self.samples.contains_key(&key) && self.hidden.insert(key)
        } else {
            self.hidden.remove(&key)
        }
    }

    fn report(&self) -> GenreReviewReport {
        let mut candidates: Vec<_> = self.samples.iter()
            .filter(|(key, _)| !self.hidden.contains(*key) && genre_catalog::normalize(key).is_none())
            .map(|(key, sample)| Candidate {
                key: key.clone(),
                originals: sample.originals.iter().cloned().collect(),
                recording_count: sample.recordings.len(),
                highest_vote: sample.highest_vote,
            }).collect();
        candidates.sort_by(|left, right| right.recording_count.cmp(&left.recording_count)
            .then_with(|| right.highest_vote.cmp(&left.highest_vote))
            .then_with(|| left.key.cmp(&right.key)));
        GenreReviewReport { sampling: self.sampling, candidates, hidden: self.hidden.iter().cloned().collect() }
    }
}

fn update(app: &AppHandle, change: impl FnOnce(&mut GenreReview) -> bool) -> Result<GenreReviewReport, String> {
    let _guard = REVIEW_LOCK.lock().unwrap();
    let store = app.store(STORE).map_err(|error| error.to_string())?;
    let previous = store.get(KEY);
    let mut review: GenreReview = previous.clone().map(serde_json::from_value)
        .transpose().map_err(|error| error.to_string())?.unwrap_or_default();
    if change(&mut review) {
        store.set(KEY, serde_json::to_value(&review).map_err(|error| error.to_string())?);
        if let Err(error) = store.save() {
            match previous {
                Some(value) => store.set(KEY, value),
                None => { store.delete(KEY); }
            }
            return Err(error.to_string());
        }
    }
    Ok(review.report())
}

pub(crate) fn record_sample(app: &AppHandle, recording: &str, votes: &[GenreVote]) {
    if votes.is_empty() { return; }
    if let Err(error) = update(app, |review| review.record(recording, votes)) {
        log::warn!("Failed to save genre review sample: {error}");
    }
}

#[tauri::command]
pub(crate) fn get_genre_review(app: AppHandle) -> Result<GenreReviewReport, String> {
    update(&app, |_| false)
}

#[tauri::command]
pub(crate) fn set_genre_review_sampling(app: AppHandle, enabled: bool) -> Result<GenreReviewReport, String> {
    update(&app, |review| {
        let changed = review.sampling != enabled;
        review.sampling = enabled;
        changed
    })
}

#[tauri::command]
pub(crate) fn set_genre_suggestion_hidden(app: AppHandle, key: String, hidden: bool) -> Result<GenreReviewReport, String> {
    update(&app, |review| review.set_hidden(&key, hidden))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::musicbrainz_service::GenreVote;

    #[test]
    fn genre_review_groups_spellings_and_counts_distinct_recordings() {
        let mut review = GenreReview::default();
        let vote = |name: &str, count| GenreVote { name: name.into(), count };
        review.record("first", &[vote("Dream Pop", 4)]);
        assert!(review.report().candidates.is_empty());
        review.sampling = true;
        review.record("first", &[vote("Dream Pop", 4), vote("alt-rock", 8), vote("unknown", 0)]);
        review.record("first", &[vote("dream_pop", 8)]);
        review.record("second", &[vote("dream-pop", 5)]);
        let report = review.report();
        assert_eq!(report.candidates.len(), 1);
        assert_eq!(report.candidates[0].originals.len(), 3);
        assert_eq!(report.candidates[0].recording_count, 2);
        assert_eq!(report.candidates[0].highest_vote, 8);

        review.set_hidden("DREAM_POP", true);
        let mut reopened: GenreReview = serde_json::from_slice(&serde_json::to_vec(&review).unwrap()).unwrap();
        reopened.record("third", &[vote("dream pop", 2)]);
        assert!(reopened.report().candidates.is_empty());
        assert_eq!(reopened.report().hidden, ["dream-pop"]);
        reopened.set_hidden("dream-pop", false);
        assert_eq!(reopened.report().candidates[0].recording_count, 3);
    }
}