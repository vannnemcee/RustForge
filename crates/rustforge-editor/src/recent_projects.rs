//! Persistent last-opened timestamp store for sorting projects in the RustForge Hub.
//!
//! Persisted as RON at `projects/.rustforge_recent.ron` so the most recently opened
//! or created project always appears at the top of the compact Hub list.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rustforge_project::ProjectSummary;
use serde::{Deserialize, Serialize};

/// Default location of the persisted recent-projects metadata file.
pub const RECENT_PROJECTS_PATH: &str = "projects/.rustforge_recent.ron";

/// Persisted map from normalized project directory path to Unix epoch seconds.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecentProjects {
    /// `normalized_root_dir -> last_opened_unix_secs`.
    pub last_opened: BTreeMap<String, u64>,
}

impl RecentProjects {
    /// Loads recent project timestamps from `path`, returning an empty store if missing.
    #[must_use]
    pub fn load(path: impl AsRef<Path>) -> Self {
        std::fs::read_to_string(path.as_ref())
            .ok()
            .and_then(|raw| ron::from_str::<Self>(&raw).ok())
            .unwrap_or_default()
    }

    /// Saves recent project timestamps to `path` as pretty RON.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let p = path.as_ref();
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Could not create directory '{}': {e}", parent.display()))?;
        }
        let ron_str = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::new())
            .map_err(|e| format!("Failed to serialize recent projects: {e}"))?;
        std::fs::write(p, ron_str)
            .map_err(|e| format!("Failed to write '{}': {e}", p.display()))
    }

    /// Records `project_dir` as opened at `unix_secs`.
    pub fn record_at(&mut self, project_dir: &Path, unix_secs: u64) {
        self.last_opened
            .insert(normalize_project_key(project_dir), unix_secs);
    }

    /// Records `project_dir` as opened right now (current wall-clock Unix seconds).
    pub fn record_now(&mut self, project_dir: &Path) {
        self.record_at(project_dir, current_unix_secs());
    }

    /// Removes `project_dir` from the recent map (e.g. after deleting a project).
    pub fn remove(&mut self, project_dir: &Path) {
        self.last_opened.remove(&normalize_project_key(project_dir));
    }

    /// Looks up the last-opened Unix timestamp for `project_dir`, if recorded.
    #[must_use]
    pub fn timestamp_for(&self, project_dir: &Path) -> Option<u64> {
        self.last_opened
            .get(&normalize_project_key(project_dir))
            .copied()
    }

    /// Sorts `projects` in-place by most recently opened first (descending timestamp),
    /// breaking ties alphabetically by project name.
    pub fn sort_summaries(&self, projects: &mut [ProjectSummary]) {
        projects.sort_by(|a, b| {
            let ta = self.timestamp_for(&a.root_dir).unwrap_or(0);
            let tb = self.timestamp_for(&b.root_dir).unwrap_or(0);
            tb.cmp(&ta).then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            })
        });
    }
}

/// Normalizes a project directory path into a stable forward-slash key.
#[must_use]
pub fn normalize_project_key(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    raw.trim_start_matches("./")
        .trim_end_matches('/')
        .to_ascii_lowercase()
}

/// Returns current wall-clock Unix timestamp in seconds.
#[must_use]
pub fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Formats a compact human-readable relative label for a last-opened Unix timestamp.
#[must_use]
pub fn format_last_opened(timestamp: Option<u64>, now_secs: u64) -> String {
    let Some(ts) = timestamp else {
        return "Never".to_owned();
    };
    let elapsed = now_secs.saturating_sub(ts);
    if elapsed < 60 {
        "Just now".to_owned()
    } else if elapsed < 3600 {
        format!("{}m ago", elapsed / 60)
    } else if elapsed < 86_400 {
        format!("{}h ago", elapsed / 3600)
    } else {
        format!("{}d ago", elapsed / 86_400)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use rustforge_core::WorkspaceMode;

    use super::*;

    fn summary(name: &str, dir: &str) -> ProjectSummary {
        ProjectSummary {
            name: name.to_owned(),
            version: "1.1.0".to_owned(),
            root_dir: PathBuf::from(dir),
            default_workspace: WorkspaceMode::Mode3D,
            scene_count: 1,
        }
    }

    #[test]
    fn sorts_projects_by_most_recently_opened_and_persists_ron() {
        let mut recent = RecentProjects::default();
        recent.record_at(Path::new("projects\\alpha"), 1_000);
        recent.record_at(Path::new("projects/zeta"), 5_000);

        let mut list = vec![
            summary("Beta", "projects/beta"),
            summary("Alpha", "projects/alpha"),
            summary("Zeta", "projects/zeta"),
        ];
        recent.sort_summaries(&mut list);
        let names: Vec<&str> = list.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["Zeta", "Alpha", "Beta"]);

        let tmp = std::env::temp_dir().join("rustforge_recent_projects_test.ron");
        recent.save(&tmp).expect("save recent ron");
        let reloaded = RecentProjects::load(&tmp);
        assert_eq!(reloaded.timestamp_for(Path::new("projects/zeta")), Some(5_000));
        let _ = std::fs::remove_file(&tmp);

        assert_eq!(format_last_opened(None, 6_000), "Never");
        assert_eq!(format_last_opened(Some(5_980), 6_000), "Just now");
        assert_eq!(format_last_opened(Some(5_400), 6_000), "10m ago");
        assert_eq!(format_last_opened(Some(0), 7_200), "2h ago");
    }
}
