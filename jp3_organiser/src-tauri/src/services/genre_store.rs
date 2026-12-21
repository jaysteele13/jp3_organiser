use std::{collections::BTreeMap, fs, io, path::Path};

const FILE_NAME: &str = "genres.json";
const CUSTOM_FILE_NAME: &str = "custom-genres.json";
static GENRE_WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());
pub(crate) type Genres = BTreeMap<String, String>;

pub(crate) fn lock_writes() -> Result<std::sync::MutexGuard<'static, ()>, String> {
    GENRE_WRITE.lock().map_err(|error| error.to_string())
}

pub(crate) fn load(directory: &Path) -> Result<Genres, String> {
    load_map(directory, FILE_NAME).map_err(|error| format!("Failed to load song genres: {error}"))
}

fn load_map(directory: &Path, filename: &str) -> Result<Genres, String> {
    match fs::read(directory.join(filename)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| error.to_string()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Genres::new()),
        Err(error) => Err(error.to_string()),
    }
}

pub(crate) fn save(directory: &Path, genres: &Genres) -> Result<(), String> {
    save_map(directory, FILE_NAME, genres).map_err(|error| format!("Failed to save song genres: {error}"))
}

fn save_map(directory: &Path, filename: &str, genres: &Genres) -> Result<(), String> {
    let write = || -> Result<(), Box<dyn std::error::Error>> {
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        serde_json::to_writer(file.as_file_mut(), genres)?;
        file.as_file().sync_all()?;
        file.persist(directory.join(filename))?;
        Ok(())
    };
    write().map_err(|error| error.to_string())
}

pub(crate) fn load_custom(directory: &Path) -> Result<Genres, String> {
    load_map(directory, CUSTOM_FILE_NAME).map_err(|error| format!("Failed to load custom genres: {error}"))
}

pub(crate) fn add_custom(directory: &Path, label: &str) -> Result<String, String> {
    let label = label.trim();
    let key = crate::genre_catalog::normalized_key(label);
    if key.is_empty() || label.chars().count() > 64 || label.chars().any(char::is_control) {
        return Err("Enter a genre name of 1 to 64 characters without control characters.".into());
    }
    if let Some(id) = crate::genre_catalog::normalize(label) {
        return Ok(id.into());
    }
    let id = format!("custom:{key}");
    let _guard = lock_writes()?;
    let mut genres = load_custom(directory)?;
    if !genres.contains_key(&id) {
        genres.insert(id.clone(), label.into());
        save_map(directory, CUSTOM_FILE_NAME, &genres)
            .map_err(|error| format!("Failed to save custom genre: {error}"))?;
    }
    Ok(id)
}

pub(crate) fn remove_custom(directory: &Path, id: &str) -> Result<(), String> {
    let _guard = lock_writes()?;
    let mut genres = load_custom(directory)?;
    if genres.remove(id).is_none() {
        return Err("Only custom genres in this library can be removed.".into());
    }
    if load(directory)?.values().any(|assigned| assigned == id) {
        return Err("This genre is in use. Reassign or clear it from its songs before removing it.".into());
    }
    save_map(directory, CUSTOM_FILE_NAME, &genres)
        .map_err(|error| format!("Failed to remove custom genre: {error}"))
}

pub(crate) fn validate(genre: Option<&str>, custom: &Genres) -> Result<(), String> {
    if let Some(id) = genre.filter(|id| !crate::genre_catalog::is_canonical(id) && !custom.contains_key(*id)) {
        return Err(format!("Unknown genre ID: {id}"));
    }
    Ok(())
}

pub(crate) fn set(genres: &mut Genres, path: &str, genre: Option<&str>) -> bool {
    if genres.get(path).map(String::as_str) == genre {
        return false;
    }
    match genre {
        Some(genre) => { genres.insert(path.to_owned(), genre.to_owned()); }
        None => { genres.remove(path); }
    }
    true
}