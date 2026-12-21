use log::LevelFilter;
use tauri_plugin_log::{Builder, Target, TargetKind};

/// Log targets owned by this app; everything else (reqwest, hyper, tauri) stays at `warn`.
pub const APP_TARGETS: [&str; 5] = [
    "jp3_organiser_lib",
    "jp3_genre",
    "jp3_acoustid",
    "jp3_fingerprint",
    "jp3_cover",
];

/// Separates the target from the message in lines sent to the webview (unit separator).
pub const WEBVIEW_SEPARATOR: char = '\u{1f}';

pub fn webview_line(target: &str, message: &str) -> String {
    format!("{target}{WEBVIEW_SEPARATOR}{message}")
}

/// Logs show file names only, never full paths.
pub fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `HTTP GET host/path`: the query string is dropped because it can carry API keys.
pub fn http_line(method: &str, url: &str) -> String {
    match reqwest::Url::parse(url) {
        Ok(url) => format!("HTTP {method} {}{}", url.host_str().unwrap_or(""), url.path()),
        Err(_) => format!("HTTP {method} (invalid URL)"),
    }
}

/// Terminal gets `info` and above; the webview gets app `debug` so the logs screen can show it.
pub fn plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    let mut builder = Builder::new()
        .clear_targets()
        .level(LevelFilter::Warn)
        .target(Target::new(TargetKind::Stdout).filter(|m| m.level() <= log::Level::Info))
        .target(Target::new(TargetKind::Webview).format(|out, message, record| {
            out.finish(format_args!("{}", webview_line(record.target(), &message.to_string())))
        }));
    for target in APP_TARGETS {
        builder = builder.level_for(target, LevelFilter::Debug);
    }
    builder.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webview_line_puts_target_before_separator() {
        assert_eq!(webview_line("jp3_genre", "hello"), "jp3_genre\u{1f}hello");
    }

    #[test]
    fn webview_line_keeps_separator_free_message_intact() {
        let line = webview_line("jp3_cover", "a|b: c");
        assert_eq!(line.split_once(WEBVIEW_SEPARATOR), Some(("jp3_cover", "a|b: c")));
    }

    #[test]
    fn file_name_drops_the_directories() {
        assert_eq!(file_name(std::path::Path::new("/Users/me/Music/song.mp3")), "song.mp3");
    }

    #[test]
    fn http_line_drops_the_query_string() {
        assert_eq!(
            http_line("GET", "https://api.acoustid.org/v2/lookup?client=SECRET&format=json"),
            "HTTP GET api.acoustid.org/v2/lookup"
        );
    }
}
