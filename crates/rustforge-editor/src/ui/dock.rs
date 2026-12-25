//! Unity-style dockable workspace layout powered by `egui_dock 0.16` with automatic
//! RON layout persistence (`editor_layout.ron`) and `Window -> Reset Layout`.

use std::path::Path;

use egui_dock::{DockState, NodeIndex};
use serde::{Deserialize, Serialize};

/// File path where the editor automatically persists user dock panel arrangements.
pub const DEFAULT_LAYOUT_PATH: &str = "editor_layout.ron";

/// Dockable editor panel tabs inside the Unity-style workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EditorTab {
    /// Scene Hierarchy tree (left by default).
    Hierarchy,
    /// Interactive 2D/3D Scene Viewport (center by default).
    Viewport,
    /// Selected Entity & Component Inspector (right by default).
    Inspector,
    /// Project Asset Browser with folder tree & breadcrumbs (bottom tab 1 by default).
    Project,
    /// Live Console log viewer (bottom tab 2 by default).
    Console,
}

impl EditorTab {
    /// All standard dockable editor panels in menu display order.
    pub const ALL: [Self; 5] = [
        Self::Hierarchy,
        Self::Viewport,
        Self::Inspector,
        Self::Project,
        Self::Console,
    ];

    /// Human-readable tab title displayed on dock headers and in the `Window` menu.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Hierarchy => "Hierarchy",
            Self::Viewport => "Scene",
            Self::Inspector => "Inspector",
            Self::Project => "Project",
            Self::Console => "Console",
        }
    }
}

/// Builds the default Unity-style docking layout:
/// - Left: `Hierarchy`
/// - Center: `Scene` (Viewport)
/// - Right: `Inspector`
/// - Bottom (below Scene + Hierarchy): `Project` & `Console` merged as tabs
#[must_use]
pub fn default_unity_dock_state() -> DockState<EditorTab> {
    let mut state = DockState::new(vec![EditorTab::Viewport]);
    let surface = state.main_surface_mut();

    // Right: Inspector (~24% width)
    let [left_and_center, _inspector] =
        surface.split_right(NodeIndex::root(), 0.76, vec![EditorTab::Inspector]);

    // Bottom: Project + Console tabs (~28% height below Hierarchy + Scene)
    let [top_area, _bottom] = surface.split_below(
        left_and_center,
        0.72,
        vec![EditorTab::Project, EditorTab::Console],
    );

    // Left: Hierarchy (~23% of left+center area ≈ 18% total width)
    let [_scene, _hierarchy] = surface.split_left(top_area, 0.23, vec![EditorTab::Hierarchy]);

    state
}

/// Checks whether `tab` is currently present anywhere in `dock_state`.
#[must_use]
pub fn is_tab_open(dock_state: &DockState<EditorTab>, tab: EditorTab) -> bool {
    dock_state.find_tab(&tab).is_some()
}

/// Focuses `tab` if already docked, or re-opens it in the main surface if closed.
pub fn focus_or_open_tab(dock_state: &mut DockState<EditorTab>, tab: EditorTab) {
    if let Some((surface_idx, node_idx, tab_idx)) = dock_state.find_tab(&tab) {
        dock_state.set_active_tab((surface_idx, node_idx, tab_idx));
    } else {
        dock_state.push_to_focused_leaf(tab);
    }
}

/// Closes `tab` if it is open in `dock_state`.
pub fn close_tab(dock_state: &mut DockState<EditorTab>, tab: EditorTab) {
    if let Some(loc) = dock_state.find_tab(&tab) {
        dock_state.remove_tab(loc);
    }
}

/// Loads a previously saved [`DockState<EditorTab>`] from RON, falling back to
/// [`default_unity_dock_state`] if the file does not exist or fails validation.
#[must_use]
pub fn load_dock_layout(path: impl AsRef<Path>) -> DockState<EditorTab> {
    let Ok(raw) = std::fs::read_to_string(path.as_ref()) else {
        return default_unity_dock_state();
    };
    match ron::from_str::<DockState<EditorTab>>(&raw) {
        Ok(state) if state.iter_all_tabs().count() > 0 => state,
        _ => default_unity_dock_state(),
    }
}

/// Serializes `dock_state` to a human-readable RON string.
#[must_use]
pub fn serialize_dock_layout(dock_state: &DockState<EditorTab>) -> Option<String> {
    let pretty = ron::ser::PrettyConfig::new().depth_limit(10);
    ron::ser::to_string_pretty(dock_state, pretty).ok()
}

/// Saves `dock_state` to disk at `path` (ignoring non-fatal I/O errors cleanly).
pub fn save_dock_layout(dock_state: &DockState<EditorTab>, path: impl AsRef<Path>) -> bool {
    let Some(serialized) = serialize_dock_layout(dock_state) else {
        return false;
    };
    std::fs::write(path.as_ref(), serialized).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_unity_layout_contains_all_five_panels_and_round_trips_ron() {
        let mut dock = default_unity_dock_state();
        for tab in EditorTab::ALL {
            assert!(is_tab_open(&dock, tab), "Missing default tab: {tab:?}");
        }

        // Round-trip via RON string
        let serialized = serialize_dock_layout(&dock).expect("serialize dock layout");
        let restored: DockState<EditorTab> = ron::from_str(&serialized).expect("deserialize layout");
        for tab in EditorTab::ALL {
            assert!(is_tab_open(&restored, tab), "Missing restored tab: {tab:?}");
        }

        // Close and re-open a tab
        close_tab(&mut dock, EditorTab::Console);
        assert!(!is_tab_open(&dock, EditorTab::Console));
        focus_or_open_tab(&mut dock, EditorTab::Console);
        assert!(is_tab_open(&dock, EditorTab::Console));
    }
}
