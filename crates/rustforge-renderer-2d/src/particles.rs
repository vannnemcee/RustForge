//! Lightweight 2D particle emitter rendered through [`crate::Renderer2D`]'s sprite batcher.

use rustforge_core::{Color, Transform, Vec2};

use crate::renderer::Renderer2D;
use crate::sprite::Sprite;
use crate::texture::TextureHandle;

#[derive(Debug, Clone, Copy)]
struct Particle2D {
    position: Vec2,
    velocity: Vec2,
    age: f32,
    lifetime: f32,
}

/// Configurable 2D particle emitter supporting continuous rate emission, burst emission,
/// gravity, size interpolation, and color/alpha fade-out.
#[derive(Debug, Clone)]
pub struct ParticleEmitter2D {
    /// Emitter origin in 2D world coordinates.
    pub position: Vec2,
    /// Particles spawned per second when [`Self::emitting`] is `true`.
    pub emission_rate: f32,
    /// Maximum live particles retained simultaneously.
    pub max_particles: usize,
    /// Particle lifetime range `(min_secs, max_secs)`.
    pub lifetime_range: (f32, f32),
    /// Initial velocity box minimum `(vx, vy)` in world units/sec.
    pub velocity_min: Vec2,
    /// Initial velocity box maximum `(vx, vy)` in world units/sec.
    pub velocity_max: Vec2,
    /// Constant acceleration applied each second (e.g., downward gravity or upward buoyancy).
    pub gravity: Vec2,
    /// Initial square particle size.
    pub start_size: f32,
    /// Final square particle size at end of lifetime.
    pub end_size: f32,
    /// Initial RGBA color.
    pub start_color: Color,
    /// Final RGBA color (set `a = 0.0` for smooth fade-out).
    pub end_color: Color,
    /// Sorting layer passed to emitted sprites.
    pub sorting_layer: i32,
    /// Enables continuous emission when `true`.
    pub emitting: bool,
    accumulator: f32,
    rng_state: u32,
    particles: Vec<Particle2D>,
}

impl Default for ParticleEmitter2D {
    fn default() -> Self {
        Self::new(Vec2::ZERO)
    }
}

impl ParticleEmitter2D {
    /// Creates a warm glowing spark/ember [`ParticleEmitter2D`] at `position`.
    #[must_use]
    pub fn new(position: Vec2) -> Self {
        Self {
            position,
            emission_rate: 28.0,
            max_particles: 128,
            lifetime_range: (0.45, 1.05),
            velocity_min: Vec2::new(-45.0, 35.0),
            velocity_max: Vec2::new(45.0, 120.0),
            gravity: Vec2::new(0.0, -90.0),
            start_size: 10.0,
            end_size: 2.0,
            start_color: Color::rgba(0.45, 0.90, 1.0, 0.95),
            end_color: Color::rgba(0.95, 0.55, 0.20, 0.0),
            sorting_layer: 3,
            emitting: true,
            accumulator: 0.0,
            rng_state: 0x9E37_79B9,
            particles: Vec::new(),
        }
    }

    /// Immediately spawns `count` particles at [`Self::position`] (respecting `max_particles`).
    pub fn emit_burst(&mut self, count: usize) {
        for _ in 0..count {
            if self.particles.len() >= self.max_particles {
                break;
            }
            self.spawn_one();
        }
    }

    /// Advances active particles and spawns new particles according to [`Self::emission_rate`].
    pub fn update(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }

        // Integrate existing particles and remove expired ones.
        let mut i = 0;
        while i < self.particles.len() {
            let p = &mut self.particles[i];
            p.age += dt;
            if p.age >= p.lifetime {
                self.particles.swap_remove(i);
            } else {
                p.velocity += self.gravity * dt;
                p.position += p.velocity * dt;
                i += 1;
            }
        }

        if self.emitting && self.emission_rate > 0.0 {
            self.accumulator += dt * self.emission_rate;
            while self.accumulator >= 1.0 {
                self.accumulator -= 1.0;
                if self.particles.len() < self.max_particles {
                    self.spawn_one();
                }
            }
        }
    }

    /// Submits all live particles as alpha-blended sprites into `renderer`.
    pub fn draw(&self, renderer: &mut Renderer2D, texture: TextureHandle) {
        for p in &self.particles {
            let t = (p.age / p.lifetime).clamp(0.0, 1.0);
            let size = self.start_size + (self.end_size - self.start_size) * t;
            let color = lerp_color(self.start_color, self.end_color, t);
            let sprite = Sprite::new(texture, Vec2::splat(size.max(0.5)))
                .with_color(color)
                .with_layer_order(self.sorting_layer, 0);
            renderer.draw_sprite(Transform::from_xy(p.position.x, p.position.y), sprite);
        }
    }

    /// Returns the number of currently active particles.
    #[must_use]
    pub fn active_count(&self) -> usize {
        self.particles.len()
    }

    fn spawn_one(&mut self) {
        let min_life = self.lifetime_range.0.max(0.05);
        let max_life = self.lifetime_range.1.max(min_life);
        let lifetime = min_life + (max_life - min_life) * self.next_unit_f32();
        let vx =
            self.velocity_min.x + (self.velocity_max.x - self.velocity_min.x) * self.next_unit_f32();
        let vy =
            self.velocity_min.y + (self.velocity_max.y - self.velocity_min.y) * self.next_unit_f32();

        self.particles.push(Particle2D {
            position: self.position,
            velocity: Vec2::new(vx, vy),
            age: 0.0,
            lifetime,
        });
    }

    fn next_unit_f32(&mut self) -> f32 {
        // Deterministic xorshift32 PRNG (no external crate dependency needed).
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        ((x >> 8) as f32) / ((1u32 << 24) as f32)
    }
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color::rgba(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emits_integrates_and_expires_particles() {
        let mut emitter = ParticleEmitter2D::new(Vec2::ZERO);
        emitter.emitting = false;
        emitter.lifetime_range = (0.5, 0.5);
        emitter.emit_burst(10);
        assert_eq!(emitter.active_count(), 10);

        emitter.update(0.25);
        assert_eq!(emitter.active_count(), 10);

        emitter.update(0.30);
        assert_eq!(emitter.active_count(), 0);
    }
}
