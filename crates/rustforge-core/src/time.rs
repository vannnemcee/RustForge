//! Frame clock, variable delta time, smoothed FPS, and fixed-timestep accumulator.

use std::time::{Duration, Instant};

/// Default fixed simulation frequency in Hertz (`60 Hz`).
pub const DEFAULT_FIXED_HZ: f64 = 60.0;

/// Default maximum clamped frame delta (`100 ms`) to prevent simulation instability
/// after window drags or debugger pauses.
pub const DEFAULT_MAX_DELTA_SECS: f32 = 0.1;

/// Tracks real-time frame deltas, total elapsed runtime, smoothed FPS, and a fixed-step
/// simulation accumulator for physics and deterministic gameplay updates.
#[derive(Debug, Clone)]
pub struct Time {
    last_tick: Instant,
    raw_delta: Duration,
    delta: Duration,
    elapsed: Duration,
    frame_count: u64,
    time_scale: f32,
    max_delta_seconds: f32,
    fixed_timestep: Duration,
    fixed_accumulator: Duration,
    smoothed_fps: f32,
}

impl Default for Time {
    fn default() -> Self {
        Self::new()
    }
}

impl Time {
    /// Creates a new [`Time`] clock initialized at `Instant::now()` with a `60 Hz` fixed step.
    #[must_use]
    pub fn new() -> Self {
        Self::with_fixed_hz(DEFAULT_FIXED_HZ)
    }

    /// Creates a new [`Time`] clock with a custom fixed simulation rate in Hertz.
    #[must_use]
    pub fn with_fixed_hz(hz: f64) -> Self {
        let clamped_hz = hz.clamp(1.0, 1000.0);
        Self {
            last_tick: Instant::now(),
            raw_delta: Duration::ZERO,
            delta: Duration::ZERO,
            elapsed: Duration::ZERO,
            frame_count: 0,
            time_scale: 1.0,
            max_delta_seconds: DEFAULT_MAX_DELTA_SECS,
            fixed_timestep: Duration::from_secs_f64(1.0 / clamped_hz),
            fixed_accumulator: Duration::ZERO,
            smoothed_fps: 0.0,
        }
    }

    /// Advances the clock using wall-clock time since the previous [`Self::tick`] call.
    pub fn tick(&mut self) {
        let now = Instant::now();
        let raw_dt = now.saturating_duration_since(self.last_tick);
        self.last_tick = now;
        self.advance(raw_dt);
    }

    /// Deterministically advances the clock by `raw_dt` (ideal for tests and headless stepping).
    pub fn advance(&mut self, raw_dt: Duration) {
        self.raw_delta = raw_dt;

        let clamped_secs = raw_dt.as_secs_f32().min(self.max_delta_seconds).max(0.0);
        let scaled_secs = clamped_secs * self.time_scale.max(0.0);
        let scaled_dt = Duration::from_secs_f32(scaled_secs);

        self.delta = scaled_dt;
        self.elapsed = self.elapsed.saturating_add(scaled_dt);
        self.fixed_accumulator = self.fixed_accumulator.saturating_add(scaled_dt);
        self.frame_count = self.frame_count.saturating_add(1);

        let raw_secs = raw_dt.as_secs_f32();
        if raw_secs > 0.0 {
            let instant_fps = 1.0 / raw_secs;
            if self.smoothed_fps == 0.0 {
                self.smoothed_fps = instant_fps;
            } else {
                const SMOOTHING: f32 = 0.1;
                self.smoothed_fps += (instant_fps - self.smoothed_fps) * SMOOTHING;
            }
        }
    }

    /// Consumes one fixed-timestep slice from the accumulator if enough time has elapsed.
    ///
    /// Call this in a `while time.consume_fixed_step() { ... }` loop to step physics
    /// deterministically independent of render frame rate.
    pub fn consume_fixed_step(&mut self) -> bool {
        if self.fixed_accumulator >= self.fixed_timestep {
            self.fixed_accumulator -= self.fixed_timestep;
            true
        } else {
            false
        }
    }

    /// Returns the interpolation factor `0.0..1.0` representing leftover time between
    /// fixed simulation steps.
    #[must_use]
    pub fn fixed_alpha(&self) -> f32 {
        let step_secs = self.fixed_timestep.as_secs_f32();
        if step_secs <= 0.0 {
            return 0.0;
        }
        (self.fixed_accumulator.as_secs_f32() / step_secs).clamp(0.0, 1.0)
    }

    /// Resets elapsed counters, frame count, and accumulator while preserving configuration.
    pub fn reset(&mut self) {
        self.last_tick = Instant::now();
        self.raw_delta = Duration::ZERO;
        self.delta = Duration::ZERO;
        self.elapsed = Duration::ZERO;
        self.frame_count = 0;
        self.fixed_accumulator = Duration::ZERO;
        self.smoothed_fps = 0.0;
    }

    /// Returns the scaled frame delta as a [`Duration`].
    #[must_use]
    pub const fn delta(&self) -> Duration {
        self.delta
    }

    /// Returns the scaled frame delta in seconds (`f32`).
    #[must_use]
    pub fn delta_seconds(&self) -> f32 {
        self.delta.as_secs_f32()
    }

    /// Returns the unclamped, unscaled raw wall-clock delta for the last frame.
    #[must_use]
    pub const fn raw_delta(&self) -> Duration {
        self.raw_delta
    }

    /// Returns the total scaled elapsed time since creation or [`Self::reset`].
    #[must_use]
    pub const fn elapsed(&self) -> Duration {
        self.elapsed
    }

    /// Returns the total scaled elapsed time in seconds (`f64`).
    #[must_use]
    pub fn elapsed_seconds(&self) -> f64 {
        self.elapsed.as_secs_f64()
    }

    /// Returns the fixed simulation timestep [`Duration`].
    #[must_use]
    pub const fn fixed_timestep(&self) -> Duration {
        self.fixed_timestep
    }

    /// Returns the fixed simulation timestep in seconds (`f32`).
    #[must_use]
    pub fn fixed_delta_seconds(&self) -> f32 {
        self.fixed_timestep.as_secs_f32()
    }

    /// Returns the total number of frames ticked so far.
    #[must_use]
    pub const fn frame_count(&self) -> u64 {
        self.frame_count
    }

    /// Returns the exponentially smoothed frames-per-second estimate.
    #[must_use]
    pub const fn fps(&self) -> f32 {
        self.smoothed_fps
    }

    /// Returns the active simulation time scale (`1.0` = normal speed, `0.0` = paused).
    #[must_use]
    pub const fn time_scale(&self) -> f32 {
        self.time_scale
    }

    /// Sets the simulation time scale (clamped to `>= 0.0`).
    pub fn set_time_scale(&mut self, scale: f32) {
        self.time_scale = scale.max(0.0);
    }

    /// Sets the maximum delta clamp in seconds (clamped to `>= 0.001`).
    pub fn set_max_delta_seconds(&mut self, max_secs: f32) {
        self.max_delta_seconds = max_secs.max(0.001);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advances_elapsed_and_consumes_fixed_steps() {
        let mut time = Time::with_fixed_hz(50.0); // 20 ms per fixed step
        time.advance(Duration::from_millis(50)); // should yield 2 fixed steps + 10 ms remainder

        assert_eq!(time.frame_count(), 1);
        assert!((time.delta_seconds() - 0.05).abs() < 1e-4);

        let mut steps = 0;
        while time.consume_fixed_step() {
            steps += 1;
        }
        assert_eq!(steps, 2);
        assert!((time.fixed_alpha() - 0.5).abs() < 1e-3);
    }

    #[test]
    fn clamps_large_frame_spikes() {
        let mut time = Time::new();
        time.set_max_delta_seconds(0.05);
        time.advance(Duration::from_secs(2));

        assert!((time.delta_seconds() - 0.05).abs() < 1e-4);
        assert_eq!(time.raw_delta(), Duration::from_secs(2));
    }

    #[test]
    fn time_scale_zero_pauses_simulation_time() {
        let mut time = Time::new();
        time.set_time_scale(0.0);
        time.advance(Duration::from_millis(33));

        assert_eq!(time.delta(), Duration::ZERO);
        assert_eq!(time.elapsed(), Duration::ZERO);
        assert!(!time.consume_fixed_step());
        assert_eq!(time.frame_count(), 1);
        assert!(time.fps() > 25.0);
    }
}
