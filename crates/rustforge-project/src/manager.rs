//! Project lifecycle management: creating, opening, discovering, saving projects,
//! organizing project folders, and managing multiple scenes per project.

use std::path::{Path, PathBuf};

use rustforge_core::WorkspaceMode;
use rustforge_scene::Scene;
use tracing::info;

use crate::error::{ProjectError, ProjectResult};
use crate::manifest::{PROJECT_MANIFEST_FILENAME, ProjectManifest};
use crate::templates::ProjectTemplate;

const PROJECT_SUBDIRS: &[&str] = &[
    "scenes",
    "scripts",
    "assets/models",
    "assets/textures",
    "assets/sprites",
    "assets/audio",
    "assets/materials",
    "assets/shaders",
    "builds",
];

/// Converts a human-readable project or scene title into a filesystem-safe lowercase slug.
#[must_use]
pub fn sanitize_slug(name: &str) -> String {
    let mut slug = String::new();
    let mut prev_sep = false;
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if (ch == ' ' || ch == '-' || ch == '_') && !slug.is_empty() && !prev_sep {
            slug.push('_');
            prev_sep = true;
        }
    }
    slug.trim_end_matches('_').to_owned()
}

/// Lightweight summary returned when discovering existing projects in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSummary {
    /// Project display name.
    pub name: String,
    /// Project semantic version.
    pub version: String,
    /// Root directory containing `rustforge.ron`.
    pub root_dir: PathBuf,
    /// Configured default workspace mode.
    pub default_workspace: WorkspaceMode,
    /// Number of registered scenes.
    pub scene_count: usize,
}

/// Loaded RustForge project binding a root directory to its [`ProjectManifest`].
#[derive(Debug, Clone)]
pub struct Project {
    /// Absolute or workspace-relative directory containing `rustforge.ron`.
    pub root_dir: PathBuf,
    /// Parsed project manifest and settings.
    pub manifest: ProjectManifest,
}

impl Project {
    /// Returns the path to this project's `rustforge.ron` manifest file.
    #[must_use]
    pub fn manifest_path(&self) -> PathBuf {
        self.root_dir.join(PROJECT_MANIFEST_FILENAME)
    }

    /// Returns the `scenes/` directory inside this project.
    #[must_use]
    pub fn scenes_dir(&self) -> PathBuf {
        self.root_dir.join("scenes")
    }

    /// Returns the `assets/` directory inside this project.
    #[must_use]
    pub fn assets_dir(&self) -> PathBuf {
        self.root_dir.join("assets")
    }

    /// Returns the `scripts/` directory inside this project.
    #[must_use]
    pub fn scripts_dir(&self) -> PathBuf {
        self.root_dir.join("scripts")
    }

    /// Resolves a project-relative script path (e.g., `"scripts/player.rf"`) to a full path.
    #[must_use]
    pub fn resolve_script_path(&self, rel_path: &str) -> PathBuf {
        self.root_dir.join(rel_path)
    }

    /// Lists all ForgeScript (`.rf`) files under `<project>/scripts/` as project-relative paths.
    #[must_use]
    pub fn list_script_files(&self) -> Vec<String> {
        let mut scripts = Vec::new();
        if let Ok(entries) = std::fs::read_dir(self.scripts_dir()) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("rf")) {
                    if let Some(fname) = path.file_name().and_then(|n| n.to_str()) {
                        scripts.push(format!("scripts/{fname}"));
                    }
                }
            }
        }
        scripts.sort();
        scripts
    }

    /// Reads a project-relative `.rf` script source file.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::Io`] if the file cannot be read.
    pub fn load_script(&self, rel_path: &str) -> ProjectResult<String> {
        let full = self.resolve_script_path(rel_path);
        std::fs::read_to_string(&full).map_err(|source| ProjectError::Io { path: full, source })
    }

    /// Writes `source` to a project-relative `.rf` script file (creating `scripts/` if needed).
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::Io`] if writing fails.
    pub fn save_script(&self, rel_path: &str, source: &str) -> ProjectResult<()> {
        let full = self.resolve_script_path(rel_path);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).map_err(|err| ProjectError::Io {
                path: parent.to_path_buf(),
                source: err,
            })?;
        }
        std::fs::write(&full, source).map_err(|err| ProjectError::Io {
            path: full,
            source: err,
        })
    }

    /// Resolves a project-relative scene path (e.g., `"scenes/main.ron"`) to a full path.
    #[must_use]
    pub fn resolve_scene_path(&self, rel_path: &str) -> PathBuf {
        self.root_dir.join(rel_path)
    }

    /// Persists the current [`ProjectManifest`] back to `rustforge.ron`.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError`] on validation or I/O failure.
    pub fn save(&self) -> ProjectResult<()> {
        self.manifest.save_to_file(self.manifest_path())
    }

    /// Lists all scene relative paths registered in the manifest or present under `scenes/`.
    #[must_use]
    pub fn list_scene_files(&self) -> Vec<String> {
        let mut scenes = self.manifest.scenes.clone();
        if let Ok(entries) = std::fs::read_dir(self.scenes_dir()) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("ron") || e.eq_ignore_ascii_case("json"))
                {
                    if let Some(fname) = path.file_name().and_then(|n| n.to_str()) {
                        let rel = format!("scenes/{fname}");
                        if !scenes.contains(&rel) {
                            scenes.push(rel);
                        }
                    }
                }
            }
        }
        scenes.sort();
        scenes.dedup();
        scenes
    }

    /// Creates a new scene file inside `<project>/scenes/`, registers it in `manifest.scenes`,
    /// saves `rustforge.ron`, and returns the new project-relative scene path.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError`] if the scene name is empty or writing fails.
    pub fn create_scene(
        &mut self,
        scene_name: &str,
        mode: WorkspaceMode,
        template_scene: Option<&Scene>,
    ) -> ProjectResult<String> {
        let slug = sanitize_slug(scene_name);
        if slug.is_empty() {
            return Err(ProjectError::InvalidName(scene_name.to_owned()));
        }
        let rel_path = format!("scenes/{slug}.ron");
        let full_path = self.resolve_scene_path(&rel_path);

        if let Some(template) = template_scene {
            template.save_to_file(&full_path)?;
        } else {
            let mut fresh = Scene::new(scene_name.trim(), mode);
            fresh.update_global_transforms();
            fresh.save_to_file(&full_path)?;
        }

        if !self.manifest.scenes.contains(&rel_path) {
            self.manifest.scenes.push(rel_path.clone());
        }
        self.save()?;
        info!(project = %self.manifest.name, scene = %rel_path, "Created new project scene");
        Ok(rel_path)
    }

    /// Saves `scene` to `rel_path` inside this project and ensures it is registered in `manifest.scenes`.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError`] if saving the scene or manifest fails.
    pub fn save_scene(&mut self, rel_path: &str, scene: &Scene) -> ProjectResult<()> {
        let full_path = self.resolve_scene_path(rel_path);
        scene.save_to_file(&full_path)?;
        let norm = rel_path.replace('\\', "/");
        if !self.manifest.scenes.contains(&norm) {
            self.manifest.scenes.push(norm);
            self.save()?;
        }
        Ok(())
    }

    /// Loads a [`Scene`] from a project-relative path (e.g., `"scenes/main.ron"`).
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::Scene`] if the scene cannot be read or deserialized.
    pub fn load_scene(&self, rel_path: &str) -> ProjectResult<Scene> {
        let full_path = self.resolve_scene_path(rel_path);
        Ok(Scene::load_from_file(&full_path)?)
    }
}

/// Stateless helpers for creating, opening, and discovering RustForge projects on disk.
pub struct ProjectManager;

impl ProjectManager {
    /// Creates a brand-new project directory structure, starter scene, and `rustforge.ron` manifest.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError`] if `name` is invalid, the project already exists, or I/O fails.
    pub fn create_project(
        projects_root: impl AsRef<Path>,
        name: &str,
        author: &str,
        default_workspace: WorkspaceMode,
        starter_scene: Option<&Scene>,
    ) -> ProjectResult<Project> {
        let slug = sanitize_slug(name);
        if slug.is_empty() {
            return Err(ProjectError::InvalidName(name.to_owned()));
        }

        let root_dir = projects_root.as_ref().join(&slug);
        let manifest_path = root_dir.join(PROJECT_MANIFEST_FILENAME);
        if manifest_path.exists() {
            return Err(ProjectError::AlreadyExists(root_dir));
        }

        for sub in PROJECT_SUBDIRS {
            let sub_path = root_dir.join(sub);
            std::fs::create_dir_all(&sub_path).map_err(|source| ProjectError::Io {
                path: sub_path,
                source,
            })?;
        }

        let manifest = ProjectManifest::new(name.trim(), author.trim(), default_workspace);
        let project = Project { root_dir, manifest };

        let main_scene_path = project.resolve_scene_path(&project.manifest.settings.startup_scene);
        if let Some(template) = starter_scene {
            template.save_to_file(&main_scene_path)?;
        } else {
            let mut empty = Scene::new("Main Scene", default_workspace);
            empty.update_global_transforms();
            empty.save_to_file(&main_scene_path)?;
        }

        project.save()?;
        info!(
            name = %project.manifest.name,
            dir = %project.root_dir.display(),
            "Created new RustForge project"
        );
        Ok(project)
    }

    /// Creates a brand-new project from one of the built-in Unity/Godot-style [`ProjectTemplate`]s,
    /// populating both `scenes/main.ron` and its starter `scripts/*.rf` behaviors.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError`] if `name` is invalid, the folder exists, or I/O fails.
    pub fn create_project_from_template(
        projects_root: impl AsRef<Path>,
        name: &str,
        author: &str,
        template: ProjectTemplate,
    ) -> ProjectResult<Project> {
        let (scene, scripts) = template.build_starter_content();
        let project = Self::create_project(
            projects_root,
            name,
            author,
            template.workspace_mode(),
            Some(&scene),
        )?;
        for (rel_path, source) in scripts {
            project.save_script(&rel_path, &source)?;
        }
        Ok(project)
    }

    /// Opens an existing RustForge project from `project_dir` (containing `rustforge.ron`).
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError`] if `rustforge.ron` is missing or invalid.
    pub fn open_project(project_dir: impl AsRef<Path>) -> ProjectResult<Project> {
        let root_dir = project_dir.as_ref().to_path_buf();
        let manifest = ProjectManifest::load_from_file(root_dir.join(PROJECT_MANIFEST_FILENAME))?;
        info!(
            name = %manifest.name,
            dir = %root_dir.display(),
            scenes = manifest.scenes.len(),
            "Opened RustForge project"
        );
        Ok(Project { root_dir, manifest })
    }

    /// Safely deletes a RustForge project directory from disk after verifying it contains
    /// a `rustforge.ron` manifest file.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::InvalidManifest`] if `rustforge.ron` does not exist inside
    /// `project_dir`, or [`ProjectError::Io`] if removal fails.
    pub fn delete_project(project_dir: impl AsRef<Path>) -> ProjectResult<()> {
        let root = project_dir.as_ref();
        let manifest_path = root.join(PROJECT_MANIFEST_FILENAME);
        if !manifest_path.is_file() {
            return Err(ProjectError::ManifestNotFound(manifest_path));
        }
        std::fs::remove_dir_all(root).map_err(|source| ProjectError::Io {
            path: root.to_path_buf(),
            source,
        })?;
        info!(dir = %root.display(), "Deleted RustForge project directory");
        Ok(())
    }

    /// Ensures a default starter project exists under `<projects_root>/default_project` and opens it.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError`] on filesystem or manifest failure.
    pub fn ensure_default_project(
        projects_root: impl AsRef<Path>,
        default_workspace: WorkspaceMode,
        starter_scene: &Scene,
    ) -> ProjectResult<Project> {
        let default_dir = projects_root.as_ref().join("default_project");
        if default_dir.join(PROJECT_MANIFEST_FILENAME).exists() {
            Self::open_project(default_dir)
        } else {
            Self::create_project(
                projects_root,
                "Default Project",
                "RustForge Developer",
                default_workspace,
                Some(starter_scene),
            )
        }
    }

    /// Scans `projects_root` for subdirectories containing valid `rustforge.ron` manifests.
    #[must_use]
    pub fn discover_projects(projects_root: impl AsRef<Path>) -> Vec<ProjectSummary> {
        let Ok(entries) = std::fs::read_dir(projects_root.as_ref()) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let manifest_path = path.join(PROJECT_MANIFEST_FILENAME);
            if let Ok(manifest) = ProjectManifest::load_from_file(&manifest_path) {
                found.push(ProjectSummary {
                    name: manifest.name,
                    version: manifest.version,
                    root_dir: path,
                    default_workspace: manifest.settings.default_workspace,
                    scene_count: manifest.scenes.len(),
                });
            }
        }
        found.sort_by_key(|a| a.name.to_ascii_lowercase());
        found
    }
}

#[cfg(test)]
mod tests {
    use rustforge_scene::GameObjectKind;

    use super::*;

    #[test]
    fn manifest_round_trips_through_ron_and_rejects_future_version() {
        let manifest = ProjectManifest::new("Space Quest", "Evan", WorkspaceMode::Mode2D);
        let ron = manifest.to_ron_string().expect("serialize manifest");
        let parsed = ProjectManifest::from_ron_str(&ron).expect("parse manifest");
        assert_eq!(parsed, manifest);

        let mut future = manifest;
        future.format_version = 999;
        let bad_ron = future.to_ron_string().expect("serialize future");
        assert!(matches!(
            ProjectManifest::from_ron_str(&bad_ron),
            Err(ProjectError::UnsupportedVersion { found: 999, .. })
        ));
    }

    #[test]
    fn creates_opens_discovers_projects_and_manages_multiple_scenes() {
        let temp_root = std::env::temp_dir().join("rustforge_project_mgr_test");
        let _ = std::fs::remove_dir_all(&temp_root);

        let mut starter = Scene::new("Starter", WorkspaceMode::Mode3D);
        let _ = starter.create_object("Hero Cube", GameObjectKind::Cube3D);
        starter.update_global_transforms();

        let mut project = ProjectManager::create_project(
            &temp_root,
            "My Forge Game",
            "Evan",
            WorkspaceMode::Mode3D,
            Some(&starter),
        )
        .expect("create project");

        assert!(project.manifest_path().exists());
        assert!(project.assets_dir().join("models").exists());
        assert_eq!(project.list_scene_files(), vec!["scenes/main.ron".to_owned()]);

        // Create a second scene inside the project
        let level2_rel = project
            .create_scene("Level 2 Arena", WorkspaceMode::Mode2D, None)
            .expect("create level 2");
        assert_eq!(level2_rel, "scenes/level_2_arena.ron");
        assert_eq!(project.list_scene_files().len(), 2);

        // Re-open and discover
        let reopened = ProjectManager::open_project(&project.root_dir).expect("reopen");
        assert_eq!(reopened.manifest.name, "My Forge Game");
        assert_eq!(reopened.manifest.scenes.len(), 2);

        let loaded_main = reopened.load_scene("scenes/main.ron").expect("load main");
        assert_eq!(loaded_main.entity_count(), 1);

        let discovered = ProjectManager::discover_projects(&temp_root);
        assert_eq!(discovered.len(), 1);
        assert_eq!(discovered[0].name, "My Forge Game");

        // Refuses to delete a folder without rustforge.ron
        let random_dir = temp_root.join("not_a_project");
        std::fs::create_dir_all(&random_dir).expect("create random dir");
        assert!(ProjectManager::delete_project(&random_dir).is_err());
        assert!(random_dir.exists());

        // Safely deletes a verified RustForge project directory
        ProjectManager::delete_project(&project.root_dir).expect("delete verified project");
        assert!(!project.root_dir.exists());

        let _ = std::fs::remove_dir_all(&temp_root);
    }
}
