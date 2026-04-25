use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef};
use bevy::render::mesh::{Indices, Mesh};
use bevy::render::render_resource::PrimitiveTopology;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::pbr::{Material, MaterialPlugin};
use std::collections::{HashMap, HashSet};

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Shader material
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Fresnel iridescent bubble membrane shader.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct BubbleMaterial {
    #[uniform(0)]
    pub time: f32,
    #[uniform(0)]
    pub tint_strength: f32, // 0.0 = full rainbow, 1.0 = heavy tint (no iridescence)
    #[uniform(0)]
    pub ripple_pattern: f32,  // 0=none, 1=gentle, 2=field/pond, 3=rage, 4=pulse, 5=spiral, 6=heartbeat
    #[uniform(0)]
    pub ripple_strength: f32, // amplitude
    #[uniform(0)]
    pub base_color: LinearRgba,
    #[uniform(0)]
    pub edge_color: LinearRgba,
}

impl Material for BubbleMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/whisper_bubble.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Resources
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[derive(Resource)]
pub(crate) struct BubbleMeshHandle(pub Handle<Mesh>);

/// Smoothed HP values that lerp toward the real WhisperField.
/// The bubble mesh reads from this so it animates smoothly.
#[derive(Resource, Default)]
pub(crate) struct SmoothedField {
    pub cells: HashMap<(i32, i32), f32>,
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Plugin
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) struct BubbleMaterialPlugin;

impl Plugin for BubbleMaterialPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<BubbleMaterial>::default())
            .insert_resource(SmoothedField::default())
            .add_systems(Update, (
                update_bubble_time,
                smooth_field_lerp,
                rebuild_bubble_mesh.after(smooth_field_lerp),
            ));
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Systems
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Push elapsed time into ALL bubble material instances for animated effects.
fn update_bubble_time(
    time: Res<Time>,
    mut materials: ResMut<Assets<BubbleMaterial>>,
) {
    let t = time.elapsed_secs();
    for (_, mat) in materials.iter_mut() {
        mat.time = t;
    }
}

/// Lerp smoothed HP values toward the real WhisperField each frame.
/// Damage chases faster than growth to prevent flickering contours.
fn smooth_field_lerp(
    time: Res<Time>,
    whisper_field: Res<crate::types::WhisperField>,
    mut smoothed: ResMut<SmoothedField>,
) {
    let dt = time.delta_secs();
    let grow_speed = 3.0;  // growth: smooth ease-in
    let shrink_speed = 8.0; // damage: react fast to prevent contour splits

    // Existing cells chase target — shrink fast, grow slow
    smoothed.cells.retain(|k, hp| {
        let target = whisper_field.cells.get(k).copied().unwrap_or(0.0);
        let speed = if target < *hp { shrink_speed } else { grow_speed };
        let t = (speed * dt).min(1.0);
        *hp += (target - *hp) * t;
        *hp > 0.05
    });

    // New cells fade in from a small starting value
    for (&k, &target) in whisper_field.cells.iter() {
        smoothed.cells.entry(k).or_insert(target.min(0.5));
    }
}

/// Regenerate the bubble perimeter mesh from the smoothed HP grid.
/// Uses chain-based contour tracing for smooth curves, but each cell's position
/// depends only on its own HP (no neighbor averaging) for stability.
fn rebuild_bubble_mesh(
    mesh_handle: Option<Res<BubbleMeshHandle>>,
    mut meshes: ResMut<Assets<Mesh>>,
    smoothed: Res<SmoothedField>,
    whisper_field: Res<crate::types::WhisperField>,
) {
    let Some(mesh_handle) = mesh_handle else { return };

    let hp_threshold = 0.8_f32;
    let hp_max = 30.0_f32;
    let cell = 4.0_f32;
    let vertical_slices = 4u32;

    let fog: HashMap<(i32, i32), f32> = smoothed.cells.iter()
        .filter(|(_, &hp)| hp >= hp_threshold)
        .map(|(&k, &hp)| (k, hp))
        .collect();

    let Some(mesh) = meshes.get_mut(&mesh_handle.0) else { return };

    if fog.is_empty() {
        set_empty_mesh(mesh);
        return;
    }

    let occupied: HashSet<(i32, i32)> = fog.keys().copied().collect();

    let mut sorted_keys: Vec<(i32, i32)> = fog.keys().copied().collect();
    sorted_keys.sort();

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    // Walk boundary edges into smooth closed contours.

    // Find boundary cells and outward normals
    let mut outward_dir: HashMap<(i32, i32), Vec2> = HashMap::new();
    for &(cx, cz) in &sorted_keys {
        let mut out = Vec2::ZERO;
        let mut is_boundary = false;
        for &(dx, dz) in &[(-1i32,0),(1,0),(0,-1),(0,1),(-1,-1),(-1,1),(1,-1),(1,1)] {
            if !occupied.contains(&(cx + dx, cz + dz)) {
                out += Vec2::new(dx as f32, dz as f32);
                is_boundary = true;
            }
        }
        if is_boundary {
            outward_dir.insert((cx, cz), if out.length_squared() > 0.001 { out.normalize() } else { Vec2::X });
        }
    }

    // Collect ALL directed boundary edges
    let mut all_edges: Vec<((i32,i32),(i32,i32))> = Vec::new();
    for &(cx, cz) in &sorted_keys {
        if !occupied.contains(&(cx + 1, cz)) { all_edges.push(((cx+1, cz), (cx+1, cz+1))); }
        if !occupied.contains(&(cx - 1, cz)) { all_edges.push(((cx, cz+1), (cx, cz))); }
        if !occupied.contains(&(cx, cz + 1)) { all_edges.push(((cx+1, cz+1), (cx, cz+1))); }
        if !occupied.contains(&(cx, cz - 1)) { all_edges.push(((cx, cz), (cx+1, cz))); }
    }

    // Build adjacency and walk contours
    let mut from_vertex: HashMap<(i32,i32), Vec<usize>> = HashMap::new();
    for (i, &(start, _)) in all_edges.iter().enumerate() {
        from_vertex.entry(start).or_default().push(i);
    }

    let mut used = vec![false; all_edges.len()];
    let mut contours: Vec<Vec<(i32, i32)>> = Vec::new();

    for start_idx in 0..all_edges.len() {
        if used[start_idx] { continue; }
        used[start_idx] = true;
        let mut loop_verts = vec![all_edges[start_idx].0, all_edges[start_idx].1];
        let loop_start = all_edges[start_idx].0;
        let mut current_end = all_edges[start_idx].1;

        for _ in 0..50000 {
            if current_end == loop_start { break; }
            let found = from_vertex.get(&current_end).and_then(|candidates| {
                let incoming = (
                    current_end.0 - loop_verts[loop_verts.len().saturating_sub(2)].0,
                    current_end.1 - loop_verts[loop_verts.len().saturating_sub(2)].1,
                );
                candidates.iter()
                    .filter(|&&ci| !used[ci])
                    .max_by_key(|&&ci| {
                        let (_, to) = all_edges[ci];
                        let outgoing = (to.0 - current_end.0, to.1 - current_end.1);
                        -(incoming.0 * outgoing.1 - incoming.1 * outgoing.0)
                    })
                    .copied()
            });
            if let Some(next_idx) = found {
                used[next_idx] = true;
                current_end = all_edges[next_idx].1;
                if current_end != loop_start { loop_verts.push(current_end); }
            } else {
                break;
            }
        }
        if loop_verts.len() >= 3 {
            contours.push(loop_verts);
        }
    }

    // Helper: compute smooth point data for a grid corner
    let corner_point = |pt: (i32, i32)| -> (Vec2, Vec2, f32) {
        let mut out_sum = Vec2::ZERO;
        let mut hp_sum = 0.0_f32;
        let mut hp_count = 0;
        for &(dx, dz) in &[(0i32,0),(-1,0),(0,-1),(-1,-1)] {
            let ck = (pt.0 + dx, pt.1 + dz);
            if let Some(&dir) = outward_dir.get(&ck) { out_sum += dir; }
            if let Some(&hp) = fog.get(&ck) { hp_sum += hp; hp_count += 1; }
        }
        let out = if out_sum.length_squared() > 0.001 { out_sum.normalize() } else { Vec2::X };
        let hp = if hp_count > 0 { hp_sum / hp_count as f32 } else { 1.0 };
        let wall_h = hp.sqrt().min(5.0) * 1.5 + 1.5;
        let reach = ((hp - hp_threshold) / (hp_max * 0.3)).clamp(0.0, 1.0);
        let (wx, wz) = whisper_field.corner_to_world(pt.0, pt.1);
        let pos = Vec2::new(wx, wz) + out * (cell * 0.3 * reach);
        (pos, out, wall_h)
    };

    // Helper: generate a wall strip from smooth_points into the mesh buffers
    let max_wall_h_global = sorted_keys.iter()
        .map(|k| fog.get(k).copied().unwrap_or(0.0).sqrt().min(5.0) * 1.5 + 1.5)
        .fold(1.0_f32, f32::max);

    let generate_wall_strip = |smooth_points: &[(Vec2, Vec2, f32)],
        positions: &mut Vec<[f32;3]>, normals: &mut Vec<[f32;3]>,
        uvs: &mut Vec<[f32;2]>, indices: &mut Vec<u32>|
    {
        if smooth_points.len() < 2 { return; }
        let strip_start = positions.len() as u32;
        let mwh = max_wall_h_global;

        for &(pos, outward, wall_h) in smooth_points {
            let strength = (wall_h / mwh).clamp(0.0, 1.0);
            for vi in 0..=vertical_slices {
                let v = vi as f32 / vertical_slices as f32;
                let inward_lean = v * v * wall_h * 1.2;
                let x = pos.x - outward.x * inward_lean;
                let z = pos.y - outward.y * inward_lean;
                let y = v * wall_h;
                let phase = pos.x * 1.7 + pos.y * 2.3 + v * 3.0;
                let wobble = 0.1 * phase.sin() * (1.0 - v * 0.5);
                positions.push([x + outward.x * wobble, y, z + outward.y * wobble]);
                let tilt = v * 0.8;
                let n = Vec3::new(outward.x * (1.0 - tilt), tilt, outward.y * (1.0 - tilt)).normalize();
                normals.push([n.x, n.y, n.z]);
                uvs.push([strength, v]);
            }
        }
        // Upper dome triangles
        let vpc = vertical_slices + 1;
        for si in 0..(smooth_points.len() as u32 - 1) {
            let a0 = strip_start + si * vpc;
            let b0 = strip_start + (si + 1) * vpc;
            for vi in 0..vertical_slices {
                let (a, b, c, d) = (a0 + vi, a0 + vi + 1, b0 + vi, b0 + vi + 1);
                indices.extend_from_slice(&[a, b, c, c, b, d]);
                indices.extend_from_slice(&[a, c, b, c, d, b]);
            }
        }
        // Lower dome (mirrored)
        let mirror_start = positions.len() as u32;
        for &(pos, outward, wall_h) in smooth_points {
            let strength = (wall_h / mwh).clamp(0.0, 1.0);
            for vi in 0..=vertical_slices {
                let v = vi as f32 / vertical_slices as f32;
                let inward_lean = v * v * wall_h * 1.2;
                let x = pos.x - outward.x * inward_lean;
                let z = pos.y - outward.y * inward_lean;
                let y = -(v * wall_h);
                let phase = pos.x * 1.7 + pos.y * 2.3 + v * 3.0;
                let wobble = 0.1 * phase.sin() * (1.0 - v * 0.5);
                positions.push([x + outward.x * wobble, y, z + outward.y * wobble]);
                let tilt = v * 0.8;
                let n = Vec3::new(outward.x * (1.0 - tilt), -tilt, outward.y * (1.0 - tilt)).normalize();
                normals.push([n.x, n.y, n.z]);
                uvs.push([strength, v]);
            }
        }
        for si in 0..(smooth_points.len() as u32 - 1) {
            let a0 = mirror_start + si * vpc;
            let b0 = mirror_start + (si + 1) * vpc;
            for vi in 0..vertical_slices {
                let (a, b, c, d) = (a0 + vi, a0 + vi + 1, b0 + vi, b0 + vi + 1);
                indices.extend_from_slice(&[a, c, b, c, d, b]);
                indices.extend_from_slice(&[a, b, c, c, b, d]);
            }
        }
    };

    // Generate wall strips from contours (smooth)
    for contour in &contours {
        if contour.len() < 3 { continue; }

        let mut smooth_points: Vec<(Vec2, Vec2, f32)> = contour.iter().map(|&pt| corner_point(pt)).collect();

        // Smoothing passes (closed loop with modular indexing — no duplicates)
        for _ in 0..3 {
            let prev = smooth_points.clone();
            let n = prev.len();
            for j in 0..n {
                let (p0, o0, h0) = prev[(j + n - 1) % n];
                let (p1, o1, h1) = prev[j];
                let (p2, o2, h2) = prev[(j + 1) % n];
                let bp = (p0 + p1 * 2.0 + p2) * 0.25;
                let bo = (o0 + o1 * 2.0 + o2).normalize_or_zero();
                smooth_points[j] = (bp, if bo.length_squared() > 0.001 { bo } else { o1 }, (h0 + h1 * 2.0 + h2) * 0.25);
            }
        }

        // Re-add the first point at the end so the strip closes seamlessly
        smooth_points.push(smooth_points[0]);

        generate_wall_strip(&smooth_points, &mut positions, &mut normals, &mut uvs, &mut indices);
    }

    // Interior fog: smooth gradient — each vertex blends HP from surrounding cells
    // UV.x = 2.0 flags these as interior fog in the shader
    // Include occupied cells PLUS one ring of empty neighbors for smooth edge fade
    let mut fog_cells: Vec<(i32, i32)> = sorted_keys.clone();
    {
        let mut fringe: HashSet<(i32, i32)> = HashSet::new();
        for &(cx, cz) in &sorted_keys {
            for &(dx, dz) in &[(-1i32,0),(1,0),(0,-1),(0,1),(-1,-1),(-1,1),(1,-1),(1,1)] {
                let nb = (cx + dx, cz + dz);
                if !occupied.contains(&nb) {
                    fringe.insert(nb);
                }
            }
        }
        fog_cells.extend(fringe);
    }
    for &(cx, cz) in &fog_cells {
        let (wcx, wcz) = whisper_field.cell_to_world(cx, cz);
        let half = cell * 0.5;
        let y = 0.05;

        // Each corner averages HP from the 4 cells sharing it
        let corner_hp = |dx: i32, dz: i32| -> f32 {
            let mut sum = 0.0_f32;
            let mut count = 0;
            for &(ddx, ddz) in &[(0i32,0),(-1,0),(0,-1),(-1,-1)] {
                let key = (cx + dx + ddx, cz + dz + ddz);
                if let Some(&hp) = fog.get(&key) {
                    sum += hp;
                    count += 1;
                }
            }
            if count > 0 { (sum / count as f32 / hp_max).min(1.0) } else { 0.0 }
        };

        let o00 = corner_hp(0, 0);
        let o10 = corner_hp(1, 0);
        let o01 = corner_hp(0, 1);
        let o11 = corner_hp(1, 1);

        let vi = positions.len() as u32;
        positions.extend_from_slice(&[
            [wcx - half, y, wcz - half],
            [wcx + half, y, wcz - half],
            [wcx - half, y, wcz + half],
            [wcx + half, y, wcz + half],
        ]);
        normals.extend_from_slice(&[[0.0, 1.0, 0.0]; 4]);
        uvs.extend_from_slice(&[
            [2.0, o00], [2.0, o10],
            [2.0, o01], [2.0, o11],
        ]);
        indices.extend_from_slice(&[vi, vi+2, vi+1, vi+1, vi+2, vi+3]);
    }

    if positions.is_empty() {
        set_empty_mesh(mesh);
        return;
    }

    let mut new_mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    new_mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    new_mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    new_mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    new_mesh.insert_indices(Indices::U32(indices));
    *mesh = new_mesh;
}


/// Degenerate mesh that renders nothing but keeps the allocator happy.
fn set_empty_mesh(mesh: &mut Mesh) {
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, -200.0, 0.0]; 3]);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 3]);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; 3]);
    m.insert_indices(Indices::U32(vec![0, 1, 2]));
    *mesh = m;
}
