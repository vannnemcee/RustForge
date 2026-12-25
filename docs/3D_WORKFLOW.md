# RustForge Engine — 3D Workflow

> **Status:** Milestones 5 & 8 Implemented (Cook-Torrance PBR, Texture Mapping, Skybox, Multi-Light, glTF/GLB Importer, Rapier3D Physics & 3D Skeletal Animation Foundation); Visual 3D Editor Tools Planned (Milestones 9 & 10)
> **Last Updated:** 2026-12-25

---

## 1. Implemented 3D Capabilities (Milestones 5 & 8)

- **3D Rendering (`rustforge-renderer-3d`):**
  - Procedural 3D primitives (`cube`, `checkered_plane`, `uv_sphere`, `cylinder`, `capsule`) + `MeshData::from_imported_mesh()` for glTF/GLB models.
  - Cook-Torrance microfacet PBR (`assets/shaders/mesh_3d.wgsl`) with GGX/Smith/Schlick BRDF, hemisphere environment fill, `Texture3D` albedo texture mapping, and simultaneous Directional + Point + Spot lights.
  - Procedural atmospheric studio skybox (`assets/shaders/skybox.wgsl`, toggleable via `B`) with directional sun disc/halo.
  - `Depth32Float` depth testing, `Face::Back` culling, dynamic-offset per-object uniforms, and `Camera3D` (`Perspective` & `Orthographic` orbit/pan/zoom).
- **glTF / GLB Asset Pipeline (`rustforge-assets`):**
  - `ModelData::load_from_file()` & `load_from_slice()` importing `.glb`/`.gltf` meshes, normals (auto-computed when absent), PBR metallic-roughness materials, and embedded/external RGBA8 textures (sample asset: `assets/models/pyramid.glb`).
- **3D Physics & Collisions (`rustforge-physics-3d` via Rapier3D):**
  - `RigidBody3D` (`Static`, `Dynamic`, `Kinematic`), `Collider3D` (`Box`, `Sphere`, `Capsule`), gravity, impulses, velocity control, `CollisionEvent3D`, `RaycastHit3D`, and ECS `Transform` sync.
- **3D Skeletal Animation Foundation (`rustforge-animation`):**
  - `Joint`, `Skeleton` (`compute_global_matrices`, `compute_skinning_matrices`), `Keyframe<T>`, `TransformChannel` (`Vec3::lerp`, `Quat::slerp`), `AnimationClip3D`, and `SkeletalAnimator`.
- **Live 3D Workspace (`cargo run -p rustforge-editor`):**
  - Renders Skybox (`B`), textured PBR Forge Cube, imported `pyramid.glb` Golden Pyramid, orbiting Cyan Sphere + child Satellite Moon, Cylinder, Capsule, sweeping Spot Light, and bouncing Rapier3D `Physics 3D Sphere` (`Space` to bounce, `R` to reset).

---

## 2. Planned 3D Extensions (Upcoming Milestones)

- **Milestones 9 & 10 (Visual Editor):** Offscreen 3D viewport inside `egui`, XYZ axis indicator, 3D raycast picking, Move/Rotate/Scale gizmos, and live material/light inspector editing.
- **Milestone 12 (Animation Controls):** GPU skinning vertex shader pass and visual animation timeline/playback controls.
