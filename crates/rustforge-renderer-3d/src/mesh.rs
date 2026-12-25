//! 3D mesh vertex layout, procedural 3D primitives, and GPU vertex/index buffer storage.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bytemuck::{Pod, Zeroable};
use rustforge_assets::ImportedMesh;
use rustforge_core::{Handle, Vec3};
use rustforge_renderer::wgpu;
use rustforge_renderer::wgpu::util::DeviceExt;

/// Generational handle referencing a GPU-resident [`GpuMesh`] owned by [`crate::Renderer3D`].
pub type MeshHandle = Handle<GpuMesh>;

/// Interleaved 3D mesh vertex with position, normal, UV, and vertex color tint.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct MeshVertex {
    /// Local-space position `[x, y, z]`.
    pub position: [f32; 3],
    /// Unit outward surface normal `[nx, ny, nz]`.
    pub normal: [f32; 3],
    /// Texture coordinates `[u, v]`.
    pub uv: [f32; 2],
    /// Per-vertex linear RGBA tint `[r, g, b, a]`.
    pub color: [f32; 4],
}

impl MeshVertex {
    const ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x2,
        3 => Float32x4,
    ];

    /// Creates a white-tinted [`MeshVertex`].
    #[must_use]
    pub const fn new(position: [f32; 3], normal: [f32; 3], uv: [f32; 2]) -> Self {
        Self {
            position,
            normal,
            uv,
            color: [1.0, 1.0, 1.0, 1.0],
        }
    }

    /// Creates a [`MeshVertex`] with an explicit RGBA vertex tint.
    #[must_use]
    pub const fn with_color(
        position: [f32; 3],
        normal: [f32; 3],
        uv: [f32; 2],
        color: [f32; 4],
    ) -> Self {
        Self {
            position,
            normal,
            uv,
            color,
        }
    }

    /// Returns the `wgpu::VertexBufferLayout` matching `assets/shaders/mesh_3d.wgsl`.
    #[must_use]
    pub fn buffer_layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBUTES,
        }
    }
}

/// CPU-side indexed triangle mesh ready to be uploaded into a [`GpuMesh`].
#[derive(Debug, Clone)]
pub struct MeshData {
    /// Interleaved mesh vertices.
    pub vertices: Vec<MeshVertex>,
    /// Counter-clockwise `u32` triangle indices.
    pub indices: Vec<u32>,
}

impl MeshData {
    /// Creates a [`MeshData`] from explicit vertex and index lists.
    #[must_use]
    pub fn new(vertices: Vec<MeshVertex>, indices: Vec<u32>) -> Self {
        Self { vertices, indices }
    }

    /// Converts an [`ImportedMesh`] decoded from glTF/GLB into GPU-ready [`MeshData`].
    #[must_use]
    pub fn from_imported_mesh(imported: &ImportedMesh) -> Self {
        let vertices = imported
            .vertices
            .iter()
            .map(|v| MeshVertex {
                position: v.position,
                normal: v.normal,
                uv: v.uv,
                color: v.color,
            })
            .collect();
        Self {
            vertices,
            indices: imported.indices.clone(),
        }
    }

    /// Returns the number of triangles in this mesh (`indices.len() / 3`).
    #[must_use]
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Generates an axis-aligned cube centered at the origin with edge length `size`.
    #[must_use]
    pub fn cube(size: f32) -> Self {
        let h = size * 0.5;
        let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
            // +Z front
            (
                [0.0, 0.0, 1.0],
                [[-h, -h, h], [h, -h, h], [h, h, h], [-h, h, h]],
            ),
            // -Z back
            (
                [0.0, 0.0, -1.0],
                [[h, -h, -h], [-h, -h, -h], [-h, h, -h], [h, h, -h]],
            ),
            // +X right
            (
                [1.0, 0.0, 0.0],
                [[h, -h, h], [h, -h, -h], [h, h, -h], [h, h, h]],
            ),
            // -X left
            (
                [-1.0, 0.0, 0.0],
                [[-h, -h, -h], [-h, -h, h], [-h, h, h], [-h, h, -h]],
            ),
            // +Y top
            (
                [0.0, 1.0, 0.0],
                [[-h, h, h], [h, h, h], [h, h, -h], [-h, h, -h]],
            ),
            // -Y bottom
            (
                [0.0, -1.0, 0.0],
                [[-h, -h, -h], [h, -h, -h], [h, -h, h], [-h, -h, h]],
            ),
        ];

        let uvs = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        let mut vertices = Vec::with_capacity(24);
        let mut indices = Vec::with_capacity(36);

        for (normal, corners) in faces {
            let base = vertices.len() as u32;
            for (pos, uv) in corners.into_iter().zip(uvs) {
                vertices.push(MeshVertex::new(pos, normal, uv));
            }
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }

        Self { vertices, indices }
    }

    /// Generates a horizontal `+Y`-facing subdivided ground plane with subtle checker tinting.
    #[must_use]
    pub fn checkered_plane(width: f32, depth: f32, cells_x: u32, cells_z: u32) -> Self {
        let cx = cells_x.max(1);
        let cz = cells_z.max(1);
        let cell_w = width / (cx as f32);
        let cell_d = depth / (cz as f32);
        let start_x = -width * 0.5;
        let start_z = -depth * 0.5;

        let mut vertices = Vec::with_capacity((cx * cz * 4) as usize);
        let mut indices = Vec::with_capacity((cx * cz * 6) as usize);

        for gz in 0..cz {
            for gx in 0..cx {
                let x0 = start_x + (gx as f32) * cell_w;
                let x1 = x0 + cell_w;
                let z0 = start_z + (gz as f32) * cell_d;
                let z1 = z0 + cell_d;

                let is_even = (gx + gz) % 2 == 0;
                let tint = if is_even {
                    [1.0, 1.0, 1.0, 1.0]
                } else {
                    [0.74, 0.77, 0.84, 1.0]
                };

                let base = vertices.len() as u32;
                let normal = [0.0, 1.0, 0.0];
                // CCW when viewed from +Y: (x0, z1) -> (x1, z1) -> (x1, z0) -> (x0, z0)
                vertices.push(MeshVertex::with_color([x0, 0.0, z1], normal, [0.0, 1.0], tint));
                vertices.push(MeshVertex::with_color([x1, 0.0, z1], normal, [1.0, 1.0], tint));
                vertices.push(MeshVertex::with_color([x1, 0.0, z0], normal, [1.0, 0.0], tint));
                vertices.push(MeshVertex::with_color([x0, 0.0, z0], normal, [0.0, 0.0], tint));

                indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
        }

        Self { vertices, indices }
    }

    /// Generates a smooth UV sphere centered at the origin.
    #[must_use]
    pub fn uv_sphere(radius: f32, sectors: u32, stacks: u32) -> Self {
        let sectors = sectors.max(8);
        let stacks = stacks.max(6);
        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        for stack in 0..=stacks {
            let v = (stack as f32) / (stacks as f32);
            let phi = v * PI; // 0 (top pole +Y) -> PI (bottom pole -Y)
            let sin_phi = phi.sin();
            let cos_phi = phi.cos();

            for sector in 0..=sectors {
                let u = (sector as f32) / (sectors as f32);
                let theta = u * TAU;
                let nx = sin_phi * theta.sin();
                let ny = cos_phi;
                let nz = sin_phi * theta.cos();

                vertices.push(MeshVertex::new(
                    [nx * radius, ny * radius, nz * radius],
                    [nx, ny, nz],
                    [u, v],
                ));
            }
        }

        let stride = sectors + 1;
        for stack in 0..stacks {
            for sector in 0..sectors {
                let top_left = stack * stride + sector;
                let top_right = top_left + 1;
                let bottom_left = (stack + 1) * stride + sector;
                let bottom_right = bottom_left + 1;

                if stack != 0 {
                    indices.extend_from_slice(&[top_left, bottom_left, top_right]);
                }
                if stack != stacks - 1 {
                    indices.extend_from_slice(&[top_right, bottom_left, bottom_right]);
                }
            }
        }

        Self { vertices, indices }
    }

    /// Generates a capped vertical cylinder centered at the origin along the Y axis.
    #[must_use]
    pub fn cylinder(radius: f32, height: f32, segments: u32) -> Self {
        let segments = segments.max(8);
        let half_h = height * 0.5;
        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        // Side wall
        let side_base = vertices.len() as u32;
        for seg in 0..=segments {
            let u = (seg as f32) / (segments as f32);
            let angle = u * TAU;
            let nx = angle.sin();
            let nz = angle.cos();

            vertices.push(MeshVertex::new(
                [nx * radius, -half_h, nz * radius],
                [nx, 0.0, nz],
                [u, 1.0],
            ));
            vertices.push(MeshVertex::new(
                [nx * radius, half_h, nz * radius],
                [nx, 0.0, nz],
                [u, 0.0],
            ));
        }

        for seg in 0..segments {
            let b0 = side_base + seg * 2;
            let t0 = b0 + 1;
            let b1 = b0 + 2;
            let t1 = b0 + 3;
            indices.extend_from_slice(&[b0, b1, t1, b0, t1, t0]);
        }

        // Top cap (+Y)
        let top_center = vertices.len() as u32;
        vertices.push(MeshVertex::new([0.0, half_h, 0.0], [0.0, 1.0, 0.0], [0.5, 0.5]));
        for seg in 0..=segments {
            let angle = ((seg as f32) / (segments as f32)) * TAU;
            let sx = angle.sin();
            let cz = angle.cos();
            vertices.push(MeshVertex::new(
                [sx * radius, half_h, cz * radius],
                [0.0, 1.0, 0.0],
                [sx * 0.5 + 0.5, cz * 0.5 + 0.5],
            ));
        }
        for seg in 0..segments {
            indices.extend_from_slice(&[top_center, top_center + 1 + seg, top_center + 2 + seg]);
        }

        // Bottom cap (-Y)
        let bottom_center = vertices.len() as u32;
        vertices.push(MeshVertex::new([0.0, -half_h, 0.0], [0.0, -1.0, 0.0], [0.5, 0.5]));
        for seg in 0..=segments {
            let angle = ((seg as f32) / (segments as f32)) * TAU;
            let sx = angle.sin();
            let cz = angle.cos();
            vertices.push(MeshVertex::new(
                [sx * radius, -half_h, cz * radius],
                [0.0, -1.0, 0.0],
                [sx * 0.5 + 0.5, cz * 0.5 + 0.5],
            ));
        }
        for seg in 0..segments {
            indices.extend_from_slice(&[
                bottom_center,
                bottom_center + 2 + seg,
                bottom_center + 1 + seg,
            ]);
        }

        Self { vertices, indices }
    }

    /// Generates a smooth capsule centered at the origin along the Y axis.
    #[must_use]
    pub fn capsule(radius: f32, cylinder_height: f32, segments: u32, hemisphere_rings: u32) -> Self {
        let segments = segments.max(8);
        let rings = hemisphere_rings.max(4);
        let half_cyl = cylinder_height * 0.5;
        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        // Build latitude rows from top pole (+Y) down to bottom pole (-Y)
        let mut ring_specs: Vec<(f32, f32, f32, f32)> = Vec::new();
        // Top hemisphere: phi 0 -> PI/2
        for r in 0..=rings {
            let t = (r as f32) / (rings as f32);
            let phi = t * FRAC_PI_2;
            let y = half_cyl + radius * phi.cos();
            let ring_r = radius * phi.sin();
            ring_specs.push((y, ring_r, phi.sin(), phi.cos()));
        }
        // Bottom hemisphere: phi PI/2 -> PI
        for r in 0..=rings {
            let t = (r as f32) / (rings as f32);
            let phi = FRAC_PI_2 + t * FRAC_PI_2;
            let y = -half_cyl + radius * phi.cos();
            let ring_r = radius * phi.sin();
            ring_specs.push((y, ring_r, phi.sin(), phi.cos()));
        }

        let total_rows = ring_specs.len();
        for (row_idx, &(y, ring_r, n_horiz, ny)) in ring_specs.iter().enumerate() {
            let v = (row_idx as f32) / ((total_rows - 1) as f32);
            for seg in 0..=segments {
                let u = (seg as f32) / (segments as f32);
                let theta = u * TAU;
                let sin_t = theta.sin();
                let cos_t = theta.cos();
                let normal = Vec3::new(n_horiz * sin_t, ny, n_horiz * cos_t).normalize_or_zero();
                vertices.push(MeshVertex::new(
                    [ring_r * sin_t, y, ring_r * cos_t],
                    [normal.x, normal.y, normal.z],
                    [u, v],
                ));
            }
        }

        let stride = segments + 1;
        for row in 0..(total_rows - 1) {
            let r = row as u32;
            for seg in 0..segments {
                let tl = r * stride + seg;
                let tr = tl + 1;
                let bl = (r + 1) * stride + seg;
                let br = bl + 1;

                if row != 0 {
                    indices.extend_from_slice(&[tl, bl, tr]);
                }
                if row != total_rows - 2 {
                    indices.extend_from_slice(&[tr, bl, br]);
                }
            }
        }

        Self { vertices, indices }
    }
}

/// GPU-resident vertex and index buffers for an uploaded 3D mesh.
pub struct GpuMesh {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    vertex_count: u32,
    index_count: u32,
}

impl GpuMesh {
    /// Uploads `mesh` into immutable GPU vertex and index buffers.
    #[must_use]
    pub fn from_mesh_data(device: &wgpu::Device, mesh: &MeshData, label: Option<&str>) -> Self {
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label,
            contents: bytemuck::cast_slice(&mesh.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label,
            contents: bytemuck::cast_slice(&mesh.indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        Self {
            vertex_buffer,
            index_buffer,
            vertex_count: u32::try_from(mesh.vertices.len()).expect("mesh vertex count exceeded u32"),
            index_count: u32::try_from(mesh.indices.len()).expect("mesh index count exceeded u32"),
        }
    }

    /// Returns the GPU vertex buffer.
    #[must_use]
    pub fn vertex_buffer(&self) -> &wgpu::Buffer {
        &self.vertex_buffer
    }

    /// Returns the GPU index buffer.
    #[must_use]
    pub fn index_buffer(&self) -> &wgpu::Buffer {
        &self.index_buffer
    }

    /// Returns the total vertex count.
    #[must_use]
    pub const fn vertex_count(&self) -> u32 {
        self.vertex_count
    }

    /// Returns the total index count.
    #[must_use]
    pub const fn index_count(&self) -> u32 {
        self.index_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_outward_ccw_winding(name: &str, mesh: &MeshData) {
        assert!(!mesh.vertices.is_empty(), "{name}: empty vertices");
        assert!(!mesh.indices.is_empty(), "{name}: empty indices");
        assert_eq!(mesh.indices.len() % 3, 0, "{name}: non-triangle indices");

        for tri in mesh.indices.chunks_exact(3) {
            let v0 = mesh.vertices[tri[0] as usize];
            let v1 = mesh.vertices[tri[1] as usize];
            let v2 = mesh.vertices[tri[2] as usize];

            let p0 = Vec3::from_array(v0.position);
            let p1 = Vec3::from_array(v1.position);
            let p2 = Vec3::from_array(v2.position);

            let face_normal = (p1 - p0).cross(p2 - p0);
            if face_normal.length_squared() < 1e-10 {
                continue;
            }
            let avg_normal =
                (Vec3::from_array(v0.normal) + Vec3::from_array(v1.normal) + Vec3::from_array(v2.normal))
                    .normalize();
            assert!(
                face_normal.dot(avg_normal) > 0.0,
                "{name}: triangle {tri:?} has inward/CW winding"
            );
        }
    }

    #[test]
    fn procedural_primitives_have_valid_outward_ccw_winding() {
        assert_outward_ccw_winding("cube", &MeshData::cube(1.0));
        assert_outward_ccw_winding("plane", &MeshData::checkered_plane(8.0, 8.0, 8, 8));
        assert_outward_ccw_winding("uv_sphere", &MeshData::uv_sphere(0.6, 20, 14));
        assert_outward_ccw_winding("cylinder", &MeshData::cylinder(0.5, 1.4, 20));
        assert_outward_ccw_winding("capsule", &MeshData::capsule(0.4, 0.8, 18, 6));
    }
}
