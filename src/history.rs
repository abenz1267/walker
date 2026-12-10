use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{OnceLock, RwLock},
};

use crate::config::get_config;

const HISTORY_FILENAME: &str = "search_history.tsv";

static HISTORY: OnceLock<RwLock<SearchHistory>> = OnceLock::new();

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub seq: u64,
    pub provider: String,
    pub query: String,
}

#[derive(Debug, Clone, Default)]
pub struct SearchHistory {
    entries: HashMap<String, Vec<HistoryEntry>>,
    next_seq: u64,
    path: Option<PathBuf>,
}

pub fn is_excluded_provider(provider: &str) -> bool {
    matches!(
        provider,
        "" | "dmenu" | "emergency" | "actionmenu" | "history" | "providerlist"
    )
}

pub fn normalize_query_for_history<'a>(
    provider: &str,
    search: &'a str,
    consumed_prefix: &str,
) -> Option<&'a str> {
    let query = search.strip_prefix(consumed_prefix).unwrap_or(search);
    (!is_excluded_provider(provider) && !query.trim().is_empty()).then_some(query)
}

impl SearchHistory {
    pub fn new(path: Option<PathBuf>) -> Self {
        Self {
            entries: HashMap::new(),
            next_seq: 1,
            path,
        }
    }

    pub fn load_from_path(path: PathBuf, max_history: usize) -> Self {
        let mut history = Self::new(Some(path.clone()));

        let Ok(contents) = fs::read_to_string(&path) else {
            return history;
        };

        let mut max_seq: u64 = 0;

        for line in contents.lines() {
            if line.is_empty() {
                continue;
            }

            let mut parts = line.split('\t');
            let (Some(seq_str), Some(provider_esc), Some(query_esc), None) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                continue;
            };

            let Ok(seq) = seq_str.parse::<u64>() else {
                continue;
            };

            let provider = unescape_tsv_field(provider_esc);
            let query = unescape_tsv_field(query_esc);

            if is_excluded_provider(&provider) || query.trim().is_empty() {
                continue;
            }

            if seq > max_seq {
                max_seq = seq;
            }

            history
                .entries
                .entry(provider.clone())
                .or_default()
                .push(HistoryEntry {
                    seq,
                    provider,
                    query,
                });
        }

        for list in history.entries.values_mut() {
            list.sort_by(|a, b| b.seq.cmp(&a.seq).then_with(|| a.query.cmp(&b.query)));

            let mut seen = HashSet::new();
            list.retain(|entry| seen.insert(entry.query.clone()));

            if max_history > 0 {
                list.truncate(max_history);
            }
        }

        history.entries.retain(|_, list| !list.is_empty());
        history.next_seq = max_seq.saturating_add(1).max(1);
        history
    }

    pub fn record(&mut self, provider: &str, query: &str, max_history: usize) -> bool {
        if max_history == 0 || is_excluded_provider(provider) || query.trim().is_empty() {
            return false;
        }

        let seq = self.next_seq.max(1);
        self.next_seq = seq.saturating_add(1);

        let list = self.entries.entry(provider.to_string()).or_default();
        list.retain(|entry| entry.query != query);
        list.insert(
            0,
            HistoryEntry {
                seq,
                provider: provider.to_string(),
                query: query.to_string(),
            },
        );
        list.truncate(max_history);
        true
    }

    pub fn entries_for_providers(&self, providers: &[String]) -> Vec<HistoryEntry> {
        let mut seen_providers = HashSet::new();
        let mut result = Vec::new();

        for provider in providers {
            if !seen_providers.insert(provider.as_str()) {
                continue;
            }

            if let Some(list) = self.entries.get(provider) {
                result.extend(list.iter().cloned());
            }
        }

        result.sort_by(|a, b| {
            b.seq
                .cmp(&a.seq)
                .then_with(|| a.provider.cmp(&b.provider))
                .then_with(|| a.query.cmp(&b.query))
        });

        result
    }

    pub fn delete(&mut self, provider: &str, query: &str) -> bool {
        let Some(list) = self.entries.get_mut(provider) else {
            return false;
        };

        let before = list.len();
        list.retain(|entry| entry.query != query);
        let removed = list.len() != before;

        if list.is_empty() {
            self.entries.remove(provider);
        }

        removed
    }

    pub fn clear_providers(&mut self, providers: &[String]) -> bool {
        let mut removed = false;
        for provider in providers {
            if self.entries.remove(provider).is_some() {
                removed = true;
            }
        }
        removed
    }

    fn save_removal(&mut self, remove: impl FnOnce(&mut Self) -> bool) -> io::Result<bool> {
        let mut updated = self.clone();
        if !remove(&mut updated) {
            return Ok(false);
        }

        updated.save()?;
        *self = updated;
        Ok(true)
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = &self.path else {
            return Err(io::Error::other(
                "search history state directory is unavailable",
            ));
        };

        self.save_to_path(path)
    }

    pub fn save_to_path(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut all_entries: Vec<&HistoryEntry> = self
            .entries
            .values()
            .flat_map(|list| list.iter())
            .collect();

        all_entries.sort_by(|a, b| {
            a.seq
                .cmp(&b.seq)
                .then_with(|| a.provider.cmp(&b.provider))
                .then_with(|| a.query.cmp(&b.query))
        });

        let tmp_name = format!(
            ".{}.tmp.{}",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(HISTORY_FILENAME),
            std::process::id()
        );
        let tmp_path = path.with_file_name(tmp_name);

        let mut open_options = fs::OpenOptions::new();
        open_options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            open_options.mode(0o600);
        }

        let mut file = open_options.open(&tmp_path)?;

        let write_result: io::Result<()> = (|| {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                file.set_permissions(fs::Permissions::from_mode(0o600))?;
            }

            for entry in all_entries {
                writeln!(
                    file,
                    "{}\t{}\t{}",
                    entry.seq,
                    escape_tsv_field(&entry.provider),
                    escape_tsv_field(&entry.query)
                )?;
            }
            file.flush()?;
            Ok(())
        })();

        drop(file);

        if let Err(err) = write_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(err);
        }

        if let Err(err) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(err);
        }

        Ok(())
    }
}

fn escape_tsv_field(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_tsv_field(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn init_history() {
    let max_history = get_config().providers.max_history;
    let path = xdg::BaseDirectories::with_prefix("walker")
        .place_state_file(HISTORY_FILENAME)
        .ok();

    let history = match path {
        Some(p) => SearchHistory::load_from_path(p, max_history),
        None => SearchHistory::new(None),
    };

    let _ = HISTORY.set(RwLock::new(history));
}

pub fn record_query(provider: &str, search: &str, consumed_prefix: &str) {
    let cfg = get_config();
    if cfg.providers.max_history == 0 {
        return;
    }

    let Some(normalized) = normalize_query_for_history(provider, search, consumed_prefix) else {
        return;
    };

    if normalized
        .strip_prefix(&cfg.exact_search_prefix)
        .unwrap_or(normalized)
        .trim()
        .is_empty()
    {
        return;
    }

    let Some(lock) = HISTORY.get() else {
        return;
    };

    if let Ok(mut history) = lock.write()
        && history.record(provider, normalized, cfg.providers.max_history)
        && let Err(err) = history.save()
    {
        eprintln!("Failed to save search history: {err}");
    }
}

pub fn get_entries_for_providers(providers: &[String]) -> Vec<HistoryEntry> {
    let Some(lock) = HISTORY.get() else {
        return Vec::new();
    };

    lock.read()
        .map(|history| history.entries_for_providers(providers))
        .unwrap_or_default()
}

pub fn delete_entry(provider: &str, query: &str) -> io::Result<bool> {
    save_removal(|history| history.delete(provider, query))
}

pub fn clear_providers(providers: &[String]) -> io::Result<bool> {
    save_removal(|history| history.clear_providers(providers))
}

fn save_removal(remove: impl FnOnce(&mut SearchHistory) -> bool) -> io::Result<bool> {
    HISTORY
        .get()
        .ok_or_else(|| io::Error::other("search history is unavailable"))?
        .write()
        .map_err(|_| io::Error::other("search history lock is poisoned"))?
        .save_removal(remove)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "walker-history-test-{}-{id}",
                std::process::id()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn file(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn records_per_provider_in_mru_order_with_dedup_and_cap() {
        let mut history = SearchHistory::new(None);
        assert!(history.record("websearch", "rust", 3));
        assert!(history.record("websearch", "gtk4", 3));
        assert!(history.record("files", "notes", 3));
        assert!(history.record("websearch", "wayland", 3));
        // Duplicate moves to top
        assert!(history.record("websearch", "rust", 3));
        // Adding a fourth evicts oldest ("gtk4")
        assert!(history.record("websearch", "cargo", 3));

        let web = history.entries_for_providers(&["websearch".to_string()]);
        let queries: Vec<&str> = web.iter().map(|e| e.query.as_str()).collect();
        assert_eq!(queries, vec!["cargo", "rust", "wayland"]);

        let files = history.entries_for_providers(&["files".to_string()]);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].query, "notes");
    }

    #[test]
    fn zero_max_history_disables_recording() {
        let mut history = SearchHistory::new(None);
        assert!(!history.record("websearch", "rust", 0));
        assert!(history
            .entries_for_providers(&["websearch".to_string()])
            .is_empty());
    }

    #[test]
    fn excludes_internal_providers_and_empty_queries() {
        for excluded in [
            "",
            "dmenu",
            "emergency",
            "actionmenu",
            "history",
            "providerlist",
        ] {
            assert_eq!(normalize_query_for_history(excluded, "hello", ""), None);
        }

        assert_eq!(normalize_query_for_history("websearch", "   ", ""), None);
        assert_eq!(normalize_query_for_history("websearch", "@   ", "@"), None);
        assert_eq!(
            normalize_query_for_history("websearch", "@rust lang", "@"),
            Some("rust lang")
        );
        // Explicit-provider searches have no consumed prefix.
        assert_eq!(
            normalize_query_for_history("files", "@readme", ""),
            Some("@readme")
        );
    }

    #[test]
    fn merges_multiple_providers_newest_first_without_duplicate_provider_entries() {
        let mut history = SearchHistory::new(None);
        history.record("desktopapplications", "firefox", 10);
        history.record("websearch", "rust docs", 10);
        history.record("desktopapplications", "alacritty", 10);
        history.record("calc", "2+2", 10);

        let merged = history.entries_for_providers(&[
            "desktopapplications".to_string(),
            "websearch".to_string(),
            "desktopapplications".to_string(),
        ]);

        let pairs: Vec<(&str, &str)> = merged
            .iter()
            .map(|e| (e.provider.as_str(), e.query.as_str()))
            .collect();
        assert_eq!(
            pairs,
            vec![
                ("desktopapplications", "alacritty"),
                ("websearch", "rust docs"),
                ("desktopapplications", "firefox"),
            ]
        );
    }

    #[test]
    fn deletes_single_entry_and_clears_active_providers() {
        let mut history = SearchHistory::new(None);
        history.record("websearch", "a", 10);
        history.record("websearch", "b", 10);
        history.record("files", "c", 10);

        assert!(history.delete("websearch", "a"));
        assert!(!history.delete("websearch", "missing"));

        let web = history.entries_for_providers(&["websearch".to_string()]);
        assert_eq!(web.len(), 1);
        assert_eq!(web[0].query, "b");

        assert!(history.clear_providers(&["websearch".to_string()]));
        assert!(history
            .entries_for_providers(&["websearch".to_string()])
            .is_empty());
        assert_eq!(
            history.entries_for_providers(&["files".to_string()]).len(),
            1
        );
    }

    #[test]
    fn failed_removals_keep_entries_until_they_can_be_saved() {
        let dir = TempDir::new();
        let blocked = dir.file("blocked");
        fs::write(&blocked, "").unwrap();
        let path = blocked.join(HISTORY_FILENAME);
        let mut history = SearchHistory::new(Some(path.clone()));
        let providers = ["files".to_string()];
        history.record("files", "one", 10);
        history.record("files", "two", 10);

        assert!(history.save_removal(|store| store.delete("files", "one")).is_err());
        assert!(history.save_removal(|store| store.clear_providers(&providers)).is_err());
        assert_eq!(history.entries_for_providers(&providers).len(), 2);

        fs::remove_file(blocked).unwrap();
        assert!(history.save_removal(|store| store.delete("files", "one")).unwrap());
        let remaining = history.entries_for_providers(&providers);
        assert_eq!(remaining[0].query, "two");
        assert_eq!(SearchHistory::load_from_path(path.clone(), 10)
            .entries_for_providers(&providers), remaining);

        assert!(history.save_removal(|store| store.clear_providers(&providers)).unwrap());
        assert!(SearchHistory::load_from_path(path, 10)
            .entries_for_providers(&providers).is_empty());
    }

    #[test]
    fn persists_round_trip_with_special_characters_and_tolerates_malformed_lines() {
        let dir = TempDir::new();
        let path = dir.file("search_history.tsv");

        let mut history = SearchHistory::new(Some(path.clone()));
        history.record("websearch", "tab\there\\slash", 10);
        history.record("menus:custom", "line1\nline2\r", 10);
        history.save().unwrap();

        // Append malformed lines to the file
        let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
        writeln!(file, "not-a-number\twebsearch\tbad").unwrap();
        writeln!(file, "99\tonly-two-columns").unwrap();
        writeln!(file, "100\tdmenu\tshould-be-ignored").unwrap();
        writeln!(file, "101\twebsearch\t   ").unwrap();
        writeln!(file, "102\twebsearch\tvalid\textra-col").unwrap();
        drop(file);

        let loaded = SearchHistory::load_from_path(path.clone(), 10);
        let merged = loaded.entries_for_providers(&[
            "websearch".to_string(),
            "menus:custom".to_string(),
        ]);

        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].provider, "menus:custom");
        assert_eq!(merged[0].query, "line1\nline2\r");
        assert_eq!(merged[1].provider, "websearch");
        assert_eq!(merged[1].query, "tab\there\\slash");

        // Missing file does not panic
        let missing = SearchHistory::load_from_path(dir.file("does_not_exist.tsv"), 10);
        assert!(missing
            .entries_for_providers(&["websearch".to_string()])
            .is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn saves_history_with_0600_permissions_and_tightens_existing_temp_file() {
        use std::os::unix::fs::PermissionsExt;

        let dir = TempDir::new();
        let path = dir.file(HISTORY_FILENAME);
        let tmp_path = dir.file(&format!(".{HISTORY_FILENAME}.tmp.{}", std::process::id()));

        let mut history = SearchHistory::new(Some(path.clone()));
        history.record("websearch", "rust", 10);
        history.save().unwrap();

        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert!(!tmp_path.exists());

        // Pre-existing world-readable temp file is tightened to 0600 on save.
        fs::write(&tmp_path, "stale").unwrap();
        fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o644)).unwrap();

        history.record("websearch", "gtk4", 10);
        history.save().unwrap();

        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert!(!tmp_path.exists());
    }

    #[test]
    fn cleans_up_temp_file_when_save_fails() {
        let dir = TempDir::new();
        let path = dir.file(HISTORY_FILENAME);
        let tmp_path = dir.file(&format!(".{HISTORY_FILENAME}.tmp.{}", std::process::id()));

        // Make the destination path a directory so writing the temp file succeeds
        // but renaming over the target fails.
        fs::create_dir(&path).unwrap();

        let mut history = SearchHistory::new(Some(path));
        history.record("websearch", "rust", 10);

        assert!(history.save().is_err());
        assert!(!tmp_path.exists());
    }
}
