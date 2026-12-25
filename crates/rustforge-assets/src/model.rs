//! glTF 2.0 and binary GLB 3D model, mesh, PBR material, and embedded texture importing.

use std::path::Path;

use rustforge_core::{Color, Vec3};

use crate::error::{AssetError, AssetResult};
use crate::texture::ImageData;

/// GPU-agnostic imported 3D vertex extracted from a glTF/GLB primitive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImportedVertex {
    /// Local-space vertex position `[x, y, z]`.
    pub position: [f32; 3],
    /// Outward surface normal `[nx, ny, nz]`.
    pub normal: [f32; 3],
    /// Texture coordinates `[u, v]`.
    pub uv: [f32; 2],
    /// Vertex color tint `[r, g, b, a]`.
    pub color: [f32; 4],
}

/// PBR metallic-roughness material imported from glTF/GLB.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedMaterial {
    /// Material display name.
    pub name: String,
    /// Base albedo color factor.
    pub base_color: Color,
    /// Metallic factor (`0.0..=1.0`).
    pub metallic: f32,
    /// Roughness factor (`0.04..=1.0`).
    pub roughness: f32,
    /// Optional index into [`ModelData::textures`] for the base color (albedo) texture.
    pub base_color_texture: Option<usize>,
}

impl Default for ImportedMaterial {
    fn default() -> Self {
        Self {
            name: "Default glTF Material".to_owned(),
            base_color: Color::WHITE,
            metallic: 0.0,
            roughness: 0.5,
            base_color_texture: None,
        }
    }
}

/// Single triangle mesh primitive extracted from a glTF/GLB asset.
#[derive(Debug, Clone)]
pub struct ImportedMesh {
    /// Mesh / primitive name.
    pub name: String,
    /// Interleaved vertices.
    pub vertices: Vec<ImportedVertex>,
    /// Counter-clockwise triangle indices.
    pub indices: Vec<u32>,
    /// Optional index into [`ModelData::materials`].
    pub material_index: Option<usize>,
}

/// Complete imported 3D model containing meshes, PBR materials, and decoded RGBA8 textures.
#[derive(Debug, Clone)]
pub struct ModelData {
    /// Model display name or file stem.
    pub name: String,
    /// Imported triangle meshes.
    pub meshes: Vec<ImportedMesh>,
    /// Imported PBR materials.
    pub materials: Vec<ImportedMaterial>,
    /// Decoded RGBA8 textures referenced by materials.
    pub textures: Vec<ImageData>,
}

impl ModelData {
    /// Imports a `.gltf` or `.glb` file from disk (including external buffers and textures).
    ///
    /// # Errors
    ///
    /// Returns [`AssetError::GltfImport`] or [`AssetError::EmptyModel`] on failure.
    pub fn load_from_file(path: impl AsRef<Path>) -> AssetResult<Self> {
        let path_ref = path.as_ref();
        let name = path_ref
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Imported Model")
            .to_owned();
        let (document, buffers, images) = gltf::import(path_ref)?;
        Self::from_gltf_parts(name, &document, &buffers, &images)
    }

    /// Imports a self-contained binary `.glb` (or data-URI `.gltf`) directly from memory bytes.
    ///
    /// # Errors
    ///
    /// Returns [`AssetError::GltfImport`] or [`AssetError::EmptyModel`] on failure.
    pub fn load_from_slice(name: impl Into<String>, bytes: &[u8]) -> AssetResult<Self> {
        let (document, buffers, images) = gltf::import_slice(bytes)?;
        Self::from_gltf_parts(name.into(), &document, &buffers, &images)
    }

    fn from_gltf_parts(
        name: String,
        document: &gltf::Document,
        buffers: &[gltf::buffer::Data],
        images: &[gltf::image::Data],
    ) -> AssetResult<Self> {
        let mut textures = Vec::with_capacity(images.len());
        for img in images {
            textures.push(convert_gltf_image(img)?);
        }

        let mut materials = Vec::new();
        for (idx, mat) in document.materials().enumerate() {
            let pbr = mat.pbr_metallic_roughness();
            let factor = pbr.base_color_factor();
            let base_color_texture = pbr
                .base_color_texture()
                .map(|info| info.texture().source().index());
            materials.push(ImportedMaterial {
                name: mat
                    .name()
                    .map_or_else(|| format!("Material {idx}"), str::to_owned),
                base_color: Color::rgba(factor[0], factor[1], factor[2], factor[3]),
                metallic: pbr.metallic_factor().clamp(0.0, 1.0),
                roughness: pbr.roughness_factor().clamp(0.04, 1.0),
                base_color_texture,
            });
        }

        let mut meshes = Vec::new();
        for (mesh_idx, mesh) in document.meshes().enumerate() {
            let mesh_name = mesh
                .name()
                .map_or_else(|| format!("Mesh {mesh_idx}"), str::to_owned);

            for (prim_idx, primitive) in mesh.primitives().enumerate() {
                if primitive.mode() != gltf::mesh::Mode::Triangles {
                    continue;
                }

                let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
                let Some(positions_iter) = reader.read_positions() else {
                    continue;
                };
                let positions: Vec<[f32; 3]> = positions_iter.collect();
                if positions.is_empty() {
                    continue;
                }

                let normals: Option<Vec<[f32; 3]>> =
                    reader.read_normals().map(Iterator::collect);
                let uvs: Vec<[f32; 2]> = reader
                    .read_tex_coords(0)
                    .map(|tc| tc.into_f32().collect())
                    .unwrap_or_else(|| vec![[0.0, 0.0]; positions.len()]);
                let colors: Vec<[f32; 4]> = reader
                    .read_colors(0)
                    .map(|c| c.into_rgba_f32().collect())
                    .unwrap_or_else(|| vec![[1.0, 1.0, 1.0, 1.0]; positions.len()]);

                let indices: Vec<u32> = reader
                    .read_indices()
                    .map(|idx_reader| idx_reader.into_u32().collect())
                    .unwrap_or_else(|| (0..positions.len() as u32).collect());

                let resolved_normals = match normals {
                    Some(n) if n.len() == positions.len() => n,
                    _ => compute_smooth_normals(&positions, &indices),
                };

                let mut vertices = Vec::with_capacity(positions.len());
                for i in 0..positions.len() {
                    vertices.push(ImportedVertex {
                        position: positions[i],
                        normal: resolved_normals[i],
                        uv: uvs.get(i).copied().unwrap_or([0.0, 0.0]),
                        color: colors.get(i).copied().unwrap_or([1.0, 1.0, 1.0, 1.0]),
                    });
                }

                let prim_name = if prim_idx == 0 {
                    mesh_name.clone()
                } else {
                    format!("{mesh_name}_{prim_idx}")
                };

                meshes.push(ImportedMesh {
                    name: prim_name,
                    vertices,
                    indices,
                    material_index: primitive.material().index(),
                });
            }
        }

        if meshes.is_empty() {
            return Err(AssetError::EmptyModel(name));
        }

        Ok(Self {
            name,
            meshes,
            materials,
            textures,
        })
    }

    /// Generates a self-contained, spec-compliant glTF 2.0 binary (`.glb`) containing a
    /// faceted golden 4-sided pyramid mesh with outward normals, UVs, and PBR material.
    ///
    /// Useful for end-to-end GLB asset pipeline tests and built-in sample assets.
    #[must_use]
    pub fn build_sample_pyramid_glb() -> Vec<u8> {
        let apex = Vec3::new(0.0, 1.2, 0.0);
        let bl = Vec3::new(-0.65, 0.0, 0.65);
        let br = Vec3::new(0.65, 0.0, 0.65);
        let tr = Vec3::new(0.65, 0.0, -0.65);
        let tl = Vec3::new(-0.65, 0.0, -0.65);

        // 4 side triangles + 2 bottom triangles = 6 triangles (18 flat-shaded vertices)
        let tris: [(Vec3, Vec3, Vec3); 6] = [
            (bl, br, apex), // front (+Z)
            (br, tr, apex), // right (+X)
            (tr, tl, apex), // back (-Z)
            (tl, bl, apex), // left (-X)
            (bl, tl, tr),   // bottom 1 (-Y)
            (bl, tr, br),   // bottom 2 (-Y)
        ];

        let mut positions: Vec<[f32; 3]> = Vec::with_capacity(18);
        let mut normals: Vec<[f32; 3]> = Vec::with_capacity(18);
        let mut indices: Vec<u16> = Vec::with_capacity(18);

        for (a, b, c) in tris {
            let n = (b - a).cross(c - a).normalize();
            let base = positions.len() as u16;
            positions.push(a.to_array());
            positions.push(b.to_array());
            positions.push(c.to_array());
            normals.push(n.to_array());
            normals.push(n.to_array());
            normals.push(n.to_array());
            indices.extend_from_slice(&[base, base + 1, base + 2]);
        }

        let mut bin_data: Vec<u8> = Vec::new();
        let pos_offset = bin_data.len();
        for p in &positions {
            for f in p {
                bin_data.extend_from_slice(&f.to_le_bytes());
            }
        }
        let pos_len = bin_data.len() - pos_offset;

        let norm_offset = bin_data.len();
        for n in &normals {
            for f in n {
                bin_data.extend_from_slice(&f.to_le_bytes());
            }
        }
        let norm_len = bin_data.len() - norm_offset;

        let idx_offset = bin_data.len();
        for i in &indices {
            bin_data.extend_from_slice(&i.to_le_bytes());
        }
        let idx_len = bin_data.len() - idx_offset;

        while bin_data.len() % 4 != 0 {
            bin_data.push(0);
        }

        let json_str = format!(
            r#"{{"asset":{{"version":"2.0","generator":"RustForge Engine"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"name":"GoldenPyramid","mesh":0}}],"materials":[{{"name":"GoldPBR","pbrMetallicRoughness":{{"baseColorFactor":[0.96,0.78,0.28,1.0],"metallicFactor":0.85,"roughnessFactor":0.24}}}}],"meshes":[{{"name":"PyramidMesh","primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1}},"indices":2,"material":0}}]}}],"buffers":[{{"byteLength":{}}}],"bufferViews":[{{"buffer":0,"byteOffset":{},"byteLength":{},"target":34962}},{{"buffer":0,"byteOffset":{},"byteLength":{},"target":34962}},{{"buffer":0,"byteOffset":{},"byteLength":{},"target":34963}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":18,"type":"VEC3","min":[-0.65,0.0,-0.65],"max":[0.65,1.2,0.65]}},{{"bufferView":1,"componentType":5126,"count":18,"type":"VEC3"}},{{"bufferView":2,"componentType":5123,"count":18,"type":"SCALAR"}}]}}"#,
            bin_data.len(),
            pos_offset,
            pos_len,
            norm_offset,
            norm_len,
            idx_offset,
            idx_len
        );

        let mut json_bytes = json_str.into_bytes();
        while json_bytes.len() % 4 != 0 {
            json_bytes.push(b' ');
        }

        let total_len = 12 + 8 + json_bytes.len() + 8 + bin_data.len();
        let mut glb = Vec::with_capacity(total_len);
        // GLB Header: magic "glTF", version 2, total byte length
        glb.extend_from_slice(&0x4654_6C67u32.to_le_bytes());
        glb.extend_from_slice(&2u32.to_le_bytes());
        glb.extend_from_slice(&(total_len as u32).to_le_bytes());
        // JSON Chunk
        glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
        glb.extend_from_slice(&json_bytes);
        // BIN Chunk
        glb.extend_from_slice(&(bin_data.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x004E_4942u32.to_le_bytes());
        glb.extend_from_slice(&bin_data);
        glb
    }
}

fn compute_smooth_normals(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut accum = vec![Vec3::ZERO; positions.len()];
    for tri in indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= positions.len() || i1 >= positions.len() || i2 >= positions.len() {
            continue;
        }
        let p0 = Vec3::from_array(positions[i0]);
        let p1 = Vec3::from_array(positions[i1]);
        let p2 = Vec3::from_array(positions[i2]);
        let face_n = (p1 - p0).cross(p2 - p0);
        accum[i0] += face_n;
        accum[i1] += face_n;
        accum[i2] += face_n;
    }

    accum
        .into_iter()
        .map(|n| {
            let norm = n.normalize_or_zero();
            if norm.length_squared() < 1e-6 {
                [0.0, 1.0, 0.0]
            } else {
                norm.to_array()
            }
        })
        .collect()
}

fn convert_gltf_image(img: &gltf::image::Data) -> AssetResult<ImageData> {
    let pixel_count = (img.width as usize) * (img.height as usize);
    let mut rgba = Vec::with_capacity(pixel_count * 4);

    match img.format {
        gltf::image::Format::R8G8B8A8 => rgba.extend_from_slice(&img.pixels),
        gltf::image::Format::R8G8B8 => {
            for chunk in img.pixels.chunks_exact(3) {
                rgba.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
        }
        gltf::image::Format::R8G8 => {
            for chunk in img.pixels.chunks_exact(2) {
                rgba.extend_from_slice(&[chunk[0], chunk[1], 0, 255]);
            }
        }
        gltf::image::Format::R8 => {
            for &g in &img.pixels {
                rgba.extend_from_slice(&[g, g, g, 255]);
            }
        }
        gltf::image::Format::R16G16B16A16 => {
            for chunk in img.pixels.chunks_exact(8) {
                rgba.push(chunk[1]);
                rgba.push(chunk[3]);
                rgba.push(chunk[5]);
                rgba.push(chunk[7]);
            }
        }
        gltf::image::Format::R16G16B16 => {
            for chunk in img.pixels.chunks_exact(6) {
                rgba.push(chunk[1]);
                rgba.push(chunk[3]);
                rgba.push(chunk[5]);
                rgba.push(255);
            }
        }
        gltf::image::Format::R16G16 => {
            for chunk in img.pixels.chunks_exact(4) {
                rgba.push(chunk[1]);
                rgba.push(chunk[3]);
                rgba.push(0);
                rgba.push(255);
            }
        }
        gltf::image::Format::R16 => {
            for chunk in img.pixels.chunks_exact(2) {
                rgba.extend_from_slice(&[chunk[1], chunk[1], chunk[1], 255]);
            }
        }
        gltf::image::Format::R32G32B32FLOAT => {
            for chunk in img.pixels.chunks_exact(12) {
                let r = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                let g = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
                let b = f32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]);
                rgba.extend_from_slice(&[
                    (r.clamp(0.0, 1.0) * 255.0) as u8,
                    (g.clamp(0.0, 1.0) * 255.0) as u8,
                    (b.clamp(0.0, 1.0) * 255.0) as u8,
                    255,
                ]);
            }
        }
        gltf::image::Format::R32G32B32A32FLOAT => {
            for chunk in img.pixels.chunks_exact(16) {
                let r = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                let g = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
                let b = f32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]);
                let a = f32::from_le_bytes([chunk[12], chunk[13], chunk[14], chunk[15]]);
                rgba.extend_from_slice(&[
                    (r.clamp(0.0, 1.0) * 255.0) as u8,
                    (g.clamp(0.0, 1.0) * 255.0) as u8,
                    (b.clamp(0.0, 1.0) * 255.0) as u8,
                    (a.clamp(0.0, 1.0) * 255.0) as u8,
                ]);
            }
        }
    }

    ImageData::from_rgba8(img.width, img.height, rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_valid_binary_glb_with_mesh_normals_and_pbr_material() {
        let glb = ModelData::build_sample_pyramid_glb();
        let model = ModelData::load_from_slice("Pyramid", &glb).expect("valid glb import");

        assert_eq!(model.name, "Pyramid");
        assert_eq!(model.meshes.len(), 1);
        assert_eq!(model.meshes[0].name, "PyramidMesh");
        assert_eq!(model.meshes[0].vertices.len(), 18);
        assert_eq!(model.meshes[0].indices.len(), 18);
        assert_eq!(model.materials.len(), 1);
        assert_eq!(model.materials[0].name, "GoldPBR");
        assert!((model.materials[0].metallic - 0.85).abs() < 1e-4);
        assert!((model.materials[0].roughness - 0.24).abs() < 1e-4);
    }
}
