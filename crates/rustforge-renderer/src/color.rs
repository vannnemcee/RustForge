//! Clear-color value type and dark-theme viewport presets.

/// RGBA clear color in linear floating-point space (`0.0..=1.0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClearColor {
    /// Red channel.
    pub r: f64,
    /// Green channel.
    pub g: f64,
    /// Blue channel.
    pub b: f64,
    /// Alpha channel.
    pub a: f64,
}

impl ClearColor {
    /// Default dark slate background for the 3D workspace viewport.
    pub const EDITOR_DARK_3D: Self = Self {
        r: 0.075,
        g: 0.095,
        b: 0.135,
        a: 1.0,
    };

    /// Default deep charcoal-indigo background for the 2D workspace viewport.
    pub const EDITOR_DARK_2D: Self = Self {
        r: 0.095,
        g: 0.090,
        b: 0.125,
        a: 1.0,
    };

    /// Creates a new [`ClearColor`] clamping channels to `0.0..=1.0`.
    #[must_use]
    pub fn new(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self {
            r: r.clamp(0.0, 1.0),
            g: g.clamp(0.0, 1.0),
            b: b.clamp(0.0, 1.0),
            a: a.clamp(0.0, 1.0),
        }
    }

    /// Converts this clear color into a [`wgpu::Color`].
    #[must_use]
    pub const fn to_wgpu(self) -> wgpu::Color {
        wgpu::Color {
            r: self.r,
            g: self.g,
            b: self.b,
            a: self.a,
        }
    }
}

impl Default for ClearColor {
    fn default() -> Self {
        Self::EDITOR_DARK_3D
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_out_of_range_channels() {
        let color = ClearColor::new(-0.5, 1.5, 0.5, 2.0);
        assert_eq!(color.r, 0.0);
        assert_eq!(color.g, 1.0);
        assert_eq!(color.b, 0.5);
        assert_eq!(color.a, 1.0);
    }

    #[test]
    fn converts_presets_to_wgpu_color() {
        let wgpu_3d = ClearColor::EDITOR_DARK_3D.to_wgpu();
        assert_eq!(wgpu_3d.a, 1.0);
        assert!(wgpu_3d.b > wgpu_3d.r);

        let wgpu_2d = ClearColor::EDITOR_DARK_2D.to_wgpu();
        assert_eq!(wgpu_2d.a, 1.0);
        assert_ne!(wgpu_2d.r, wgpu_3d.r);
    }
}
