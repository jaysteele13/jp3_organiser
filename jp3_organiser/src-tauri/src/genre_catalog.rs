use serde::Serialize;

const CATALOG: &[(&str, &str, &[&str])] = &[
    ("alternative-rock", "Alternative Rock", &["alt-rock"]),
    ("blues", "Blues", &[]),
    ("classical", "Classical", &[]),
    ("country", "Country", &[]),
    ("electronic", "Electronic", &[]),
    ("folk", "Folk", &[]),
    ("hip-hop", "Hip Hop", &[]),
    ("jazz", "Jazz", &[]),
    ("metal", "Metal", &[]),
    ("pop", "Pop", &[]),
    ("punk", "Punk", &[]),
    ("r-and-b", "R&B", &["r&b", "rhythm-and-blues"]),
    ("reggae", "Reggae", &[]),
    ("rock", "Rock", &[]),
    ("soul", "Soul", &[]),
];

#[derive(Serialize)]
pub struct GenreOption {
    pub(crate) id: String,
    pub(crate) label: String,
}

pub(crate) fn built_in_options() -> Vec<GenreOption> {
    CATALOG.iter().map(|(id, label, _)| GenreOption {
        id: (*id).into(),
        label: (*label).into(),
    }).collect()
}

pub(crate) fn normalized_key(name: &str) -> String {
    name.split(|character: char| character.is_whitespace() || matches!(character, '-' | '_'))
        .filter(|part| !part.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

pub(crate) fn normalize(name: &str) -> Option<&'static str> {
    let key = normalized_key(name);
    CATALOG.iter().find_map(|(id, _, aliases)| {
        (*id == key || aliases.iter().any(|alias| *alias == key)).then_some(*id)
    })
}

pub(crate) fn is_canonical(id: &str) -> bool {
    CATALOG.iter().any(|(canonical_id, _, _)| *canonical_id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genre_catalog_normalizes_provider_aliases_but_validates_saved_ids() {
        for alias in [" Alternative Rock ", "alternative-rock", "alt-rock", "ALT_ROCK"] {
            assert_eq!(normalize(alias), Some("alternative-rock"));
        }
        assert_eq!(normalize("unlisted rock"), None);
        assert!(is_canonical("alternative-rock"));
        assert!(!is_canonical("alt-rock"));
    }

    #[test]
    fn genre_catalog_only_exposes_unique_canonical_options() {
        let options = built_in_options();
        let ids: std::collections::HashSet<_> = options.iter().map(|option| &option.id).collect();
        assert_eq!(ids.len(), options.len());
        assert!(options.iter().any(|option| option.id == "alternative-rock" && option.label == "Alternative Rock"));
        for (id, _, aliases) in CATALOG {
            for name in std::iter::once(id).chain(aliases.iter()) {
                assert_eq!(normalize(name), Some(*id), "conflicting alias: {name}");
            }
        }
    }
}