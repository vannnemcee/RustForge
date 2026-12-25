//! Lightweight rolling frame-time and subsystem performance profiler for RustForge Engine.

use std::collections::VecDeque;

/// Timing breakdown (in milliseconds) recorded for a single rendered frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameSample {
    /// End-to-end frame time in milliseconds.
    pub total_ms: f32,
    /// Core ECS, input, physics, and animation update time in milliseconds.
    pub update_ms: f32,
    /// Editor `egui` layout & tessellation time in milliseconds.
    pub ui_ms: f32,
    /// GPU command preparation, encoding, submission, and presentation time in milliseconds.
    pub render_ms: f32,
}

/// Aggregated statistics computed across the active rolling sample window.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ProfilerSummary {
    /// Average frames per second derived from `avg_frame_ms`.
    pub avg_fps: f32,
    /// 1% low FPS derived from the 99th-percentile (worst 1%) frame time.
    pub one_percent_low_fps: f32,
    /// Mean total frame duration in milliseconds.
    pub avg_frame_ms: f32,
    /// Best (shortest) frame duration in milliseconds.
    pub min_frame_ms: f32,
    /// Worst (longest) frame duration in milliseconds.
    pub max_frame_ms: f32,
    /// Mean core update/physics time in milliseconds.
    pub avg_update_ms: f32,
    /// Mean UI layout/tessellation time in milliseconds.
    pub avg_ui_ms: f32,
    /// Mean GPU prepare/encode/present time in milliseconds.
    pub avg_render_ms: f32,
    /// Number of samples currently in the window.
    pub sample_count: usize,
}

/// Fixed-capacity ring-buffer frame profiler storing per-frame subsystem timings.
#[derive(Debug, Clone)]
pub struct FrameProfiler {
    samples: VecDeque<FrameSample>,
    capacity: usize,
}

impl Default for FrameProfiler {
    fn default() -> Self {
        Self::new(120)
    }
}

impl FrameProfiler {
    /// Creates a [`FrameProfiler`] retaining the latest `capacity` frames (minimum `8`).
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(8);
        Self {
            samples: VecDeque::with_capacity(cap),
            capacity: cap,
        }
    }

    /// Appends a completed [`FrameSample`] to the rolling window.
    pub fn push(&mut self, sample: FrameSample) {
        if self.samples.len() >= self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    /// Clears all recorded samples.
    pub fn clear(&mut self) {
        self.samples.clear();
    }

    /// Returns chronological samples for sparkline plotting.
    pub fn iter(&self) -> impl Iterator<Item = &FrameSample> {
        self.samples.iter()
    }

    /// Computes rolling averages, min/max frame times, and 1% low FPS.
    #[must_use]
    pub fn summary(&self) -> ProfilerSummary {
        let count = self.samples.len();
        if count == 0 {
            return ProfilerSummary::default();
        }

        let mut total_sum = 0.0_f32;
        let mut update_sum = 0.0_f32;
        let mut ui_sum = 0.0_f32;
        let mut render_sum = 0.0_f32;
        let mut min_ms = f32::INFINITY;
        let mut max_ms = 0.0_f32;
        let mut sorted_totals = Vec::with_capacity(count);

        for s in &self.samples {
            total_sum += s.total_ms;
            update_sum += s.update_ms;
            ui_sum += s.ui_ms;
            render_sum += s.render_ms;
            min_ms = min_ms.min(s.total_ms);
            max_ms = max_ms.max(s.total_ms);
            sorted_totals.push(s.total_ms);
        }

        sorted_totals.sort_by(|a, b| a.total_cmp(b));
        let p99_idx = ((count as f32 * 0.99).ceil() as usize)
            .saturating_sub(1)
            .min(count - 1);
        let p99_ms = sorted_totals[p99_idx];

        let n = count as f32;
        let avg_frame_ms = total_sum / n;
        let avg_fps = if avg_frame_ms > 1e-4 {
            1000.0 / avg_frame_ms
        } else {
            0.0
        };
        let one_percent_low_fps = if p99_ms > 1e-4 {
            1000.0 / p99_ms
        } else {
            0.0
        };

        ProfilerSummary {
            avg_fps,
            one_percent_low_fps,
            avg_frame_ms,
            min_frame_ms: min_ms,
            max_frame_ms: max_ms,
            avg_update_ms: update_sum / n,
            avg_ui_ms: ui_sum / n,
            avg_render_ms: render_sum / n,
            sample_count: count,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_averages_min_max_and_one_percent_low_fps() {
        let mut profiler = FrameProfiler::new(10);
        for i in 0..10 {
            let ms = if i == 9 { 20.0 } else { 4.0 };
            profiler.push(FrameSample {
                total_ms: ms,
                update_ms: 1.0,
                ui_ms: 1.5,
                render_ms: ms - 2.5,
            });
        }

        let summary = profiler.summary();
        assert_eq!(summary.sample_count, 10);
        assert!((summary.min_frame_ms - 4.0).abs() < 1e-4);
        assert!((summary.max_frame_ms - 20.0).abs() < 1e-4);
        assert!((summary.avg_frame_ms - 5.6).abs() < 1e-4);
        assert!((summary.one_percent_low_fps - 50.0).abs() < 1e-3);
        assert!((summary.avg_update_ms - 1.0).abs() < 1e-4);
    }

    #[test]
    fn evicts_oldest_samples_when_ring_buffer_is_full() {
        let mut profiler = FrameProfiler::new(8);
        for i in 0..16 {
            profiler.push(FrameSample {
                total_ms: i as f32 + 1.0,
                ..FrameSample::default()
            });
        }
        let summary = profiler.summary();
        assert_eq!(summary.sample_count, 8);
        assert!((summary.min_frame_ms - 9.0).abs() < 1e-4);
        assert!((summary.max_frame_ms - 16.0).abs() < 1e-4);
    }
}
