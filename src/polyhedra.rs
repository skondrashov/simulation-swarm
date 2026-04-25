use bevy::prelude::*;
use bevy::render::mesh::{Indices, Mesh};
use bevy::render::render_resource::PrimitiveTopology;
use bevy::render::render_asset::RenderAssetUsages;

/// A polyhedron definition: vertices, faces, and edges for rendering + wireframe.
pub(crate) struct PolyhedronDef {
    pub verts: Vec<Vec3>,
    pub faces: Vec<[usize; 3]>, // triangulated
    pub edges: Vec<(usize, usize)>,
}

impl PolyhedronDef {
    /// Build a Bevy Mesh with flat shading.
    pub fn to_mesh(&self, radius: f32) -> Mesh {
        let mut positions: Vec<[f32; 3]> = Vec::new();
        let mut normals: Vec<[f32; 3]> = Vec::new();
        let mut uvs: Vec<[f32; 2]> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();

        for face in &self.faces {
            let a = self.verts[face[0]] * radius;
            let (b, c, n) = {
                let b0 = self.verts[face[1]] * radius;
                let c0 = self.verts[face[2]] * radius;
                let n0 = (b0 - a).cross(c0 - a).normalize();
                let centroid = (a + b0 + c0) / 3.0;
                if n0.dot(centroid) < 0.0 {
                    (c0, b0, -n0) // flip winding for outward normal
                } else {
                    (b0, c0, n0)
                }
            };

            let idx = positions.len() as u32;
            positions.push(a.to_array());
            positions.push(b.to_array());
            positions.push(c.to_array());
            normals.extend_from_slice(&[n.to_array(); 3]);
            uvs.extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]]);
            indices.extend_from_slice(&[idx, idx + 1, idx + 2]);
        }

        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        mesh.insert_indices(Indices::U32(indices));
        mesh
    }

}

/// Octahedron (d8) — 6 vertices, 8 faces, 12 edges
pub fn octahedron() -> PolyhedronDef {
    let v = [
        Vec3::new(0.0, 1.0, 0.0),  Vec3::new(0.0, -1.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),  Vec3::new(-1.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 1.0),  Vec3::new(0.0, 0.0, -1.0),
    ];
    PolyhedronDef {
        verts: v.to_vec(),
        faces: vec![
            [0,2,4],[0,4,3],[0,3,5],[0,5,2],
            [1,4,2],[1,3,4],[1,5,3],[1,2,5],
        ],
        edges: vec![
            (0,2),(0,3),(0,4),(0,5),
            (1,2),(1,3),(1,4),(1,5),
            (2,4),(4,3),(3,5),(5,2),
        ],
    }
}

/// Tetrahedron (d4) — 4 vertices, 4 faces, 6 edges
pub fn tetrahedron() -> PolyhedronDef {
    let _a = 1.0 / 3.0_f32.sqrt();
    let v = [
        Vec3::new(1.0, 1.0, 1.0).normalize(),
        Vec3::new(1.0, -1.0, -1.0).normalize(),
        Vec3::new(-1.0, 1.0, -1.0).normalize(),
        Vec3::new(-1.0, -1.0, 1.0).normalize(),
    ];
    PolyhedronDef {
        verts: v.to_vec(),
        faces: vec![[0,1,2],[0,2,3],[0,3,1],[1,3,2]],
        edges: vec![(0,1),(0,2),(0,3),(1,2),(1,3),(2,3)],
    }
}

/// Cube (d6) — 8 vertices, 12 faces (triangulated), 12 edges
pub fn cube() -> PolyhedronDef {
    let s = 1.0 / 3.0_f32.sqrt(); // normalize to unit sphere
    let v = [
        Vec3::new(-s,-s,-s), Vec3::new( s,-s,-s),
        Vec3::new( s, s,-s), Vec3::new(-s, s,-s),
        Vec3::new(-s,-s, s), Vec3::new( s,-s, s),
        Vec3::new( s, s, s), Vec3::new(-s, s, s),
    ];
    PolyhedronDef {
        verts: v.to_vec(),
        faces: vec![
            [0,1,2],[0,2,3], // -Z
            [5,4,7],[5,7,6], // +Z
            [4,0,3],[4,3,7], // -X
            [1,5,6],[1,6,2], // +X
            [3,2,6],[3,6,7], // +Y
            [4,5,1],[4,1,0], // -Y
        ],
        edges: vec![
            (0,1),(1,2),(2,3),(3,0), // bottom
            (4,5),(5,6),(6,7),(7,4), // top
            (0,4),(1,5),(2,6),(3,7), // verticals
        ],
    }
}

/// Icosahedron (d20) — 12 vertices, 20 faces, 30 edges
pub fn icosahedron() -> PolyhedronDef {
    let phi = (1.0 + 5.0_f32.sqrt()) / 2.0;
    let raw = [
        Vec3::new(-1.0, phi, 0.0), Vec3::new(1.0, phi, 0.0),
        Vec3::new(-1.0,-phi, 0.0), Vec3::new(1.0,-phi, 0.0),
        Vec3::new(0.0,-1.0, phi), Vec3::new(0.0, 1.0, phi),
        Vec3::new(0.0,-1.0,-phi), Vec3::new(0.0, 1.0,-phi),
        Vec3::new(phi, 0.0,-1.0), Vec3::new(phi, 0.0, 1.0),
        Vec3::new(-phi,0.0,-1.0), Vec3::new(-phi,0.0, 1.0),
    ];
    let v: Vec<Vec3> = raw.iter().map(|v| v.normalize()).collect();
    PolyhedronDef {
        verts: v,
        faces: vec![
            [0,11,5],[0,5,1],[0,1,7],[0,7,10],[0,10,11],
            [1,5,9],[5,11,4],[11,10,2],[10,7,6],[7,1,8],
            [3,9,4],[3,4,2],[3,2,6],[3,6,8],[3,8,9],
            [4,9,5],[2,4,11],[6,2,10],[8,6,7],[9,8,1],
        ],
        edges: vec![
            (0,1),(0,5),(0,7),(0,10),(0,11),
            (1,5),(1,7),(1,8),(1,9),
            (2,3),(2,4),(2,6),(2,10),(2,11),
            (3,4),(3,6),(3,8),(3,9),
            (4,5),(4,9),(4,11),
            (5,9),(5,11),
            (6,7),(6,8),(6,10),
            (7,8),(7,10),
            (8,9),
            (10,11),
        ],
    }
}

/// Dodecahedron (d12) — 20 vertices, 36 faces (triangulated from 12 pentagons), 30 edges
pub fn dodecahedron() -> PolyhedronDef {
    let phi = (1.0 + 5.0_f32.sqrt()) / 2.0;
    let ip = 1.0 / phi;
    let raw = [
        // cube vertices
        Vec3::new( 1.0, 1.0, 1.0), Vec3::new( 1.0, 1.0,-1.0),
        Vec3::new( 1.0,-1.0, 1.0), Vec3::new( 1.0,-1.0,-1.0),
        Vec3::new(-1.0, 1.0, 1.0), Vec3::new(-1.0, 1.0,-1.0),
        Vec3::new(-1.0,-1.0, 1.0), Vec3::new(-1.0,-1.0,-1.0),
        // rectangle vertices
        Vec3::new(0.0, ip, phi), Vec3::new(0.0, ip,-phi),
        Vec3::new(0.0,-ip, phi), Vec3::new(0.0,-ip,-phi),
        Vec3::new( ip, phi, 0.0), Vec3::new( ip,-phi, 0.0),
        Vec3::new(-ip, phi, 0.0), Vec3::new(-ip,-phi, 0.0),
        Vec3::new( phi, 0.0, ip), Vec3::new( phi, 0.0,-ip),
        Vec3::new(-phi, 0.0, ip), Vec3::new(-phi, 0.0,-ip),
    ];
    let v: Vec<Vec3> = raw.iter().map(|v| v.normalize()).collect();

    // Pentagonal faces triangulated (fan from first vertex)
    let pentagons: [[usize; 5]; 12] = [
        [0,8,10,2,16], [0,16,17,1,12], [0,12,14,4,8],
        [1,17,3,11,9], [1,9,5,14,12], [2,10,6,15,13],
        [2,13,3,17,16], [3,13,15,7,11], [4,14,5,19,18],
        [4,18,6,10,8], [5,9,11,7,19], [6,18,19,7,15],
    ];

    let mut faces = Vec::new();
    let mut edge_set = std::collections::HashSet::new();
    for p in &pentagons {
        for i in 1..4 {
            faces.push([p[0], p[i], p[i+1]]);
        }
        for i in 0..5 {
            let (a, b) = (p[i].min(p[(i+1)%5]), p[i].max(p[(i+1)%5]));
            edge_set.insert((a, b));
        }
    }
    let edges: Vec<(usize, usize)> = edge_set.into_iter().collect();

    PolyhedronDef { verts: v, faces, edges }
}

/// Irregular polyhedron — icosahedron with randomly displaced vertices
pub fn irregular() -> PolyhedronDef {
    let mut poly = icosahedron();
    // Displace each vertex by a deterministic amount for a wonky look
    for (i, v) in poly.verts.iter_mut().enumerate() {
        let hash = ((i * 73 + 137) % 256) as f32 / 256.0;
        let scale = 0.7 + hash * 0.6; // 0.7-1.3x displacement
        *v *= scale;
    }
    // Re-normalize to keep roughly unit scale
    let avg_len: f32 = poly.verts.iter().map(|v| v.length()).sum::<f32>() / poly.verts.len() as f32;
    for v in &mut poly.verts {
        *v /= avg_len;
    }
    poly
}

/// Cuboctahedron — 12 vertices, 14 faces (8 triangles + 6 squares), 24 edges
/// Looks like a cube with cut corners — industrial, mechanical
pub fn cuboctahedron() -> PolyhedronDef {
    let v: Vec<Vec3> = [
        Vec3::new(1.0, 1.0, 0.0), Vec3::new(1.0,-1.0, 0.0),
        Vec3::new(-1.0,1.0, 0.0), Vec3::new(-1.0,-1.0,0.0),
        Vec3::new(1.0, 0.0, 1.0), Vec3::new(1.0, 0.0,-1.0),
        Vec3::new(-1.0,0.0, 1.0), Vec3::new(-1.0,0.0,-1.0),
        Vec3::new(0.0, 1.0, 1.0), Vec3::new(0.0, 1.0,-1.0),
        Vec3::new(0.0,-1.0, 1.0), Vec3::new(0.0,-1.0,-1.0),
    ].iter().map(|v| v.normalize()).collect();

    // Triangulate the 6 square faces (2 tris each) + 8 triangle faces
    let faces = vec![
        // 8 triangular faces
        [0,4,8],[0,9,5],[2,8,6],[2,7,9],
        [1,10,4],[1,5,11],[3,6,10],[3,11,7],
        // 6 square faces (triangulated)
        [0,8,2],[0,2,9],   // top
        [1,3,10],[1,11,3], // bottom
        [4,10,6],[4,6,8],  // +Z
        [5,9,7],[5,7,11],  // -Z
        [0,4,1],[0,1,5],   // +X
        [2,6,3],[2,3,7],   // -X
    ];

    let edges = vec![
        (0,4),(0,5),(0,8),(0,9),
        (1,4),(1,5),(1,10),(1,11),
        (2,6),(2,7),(2,8),(2,9),
        (3,6),(3,7),(3,10),(3,11),
        (4,8),(4,10),(5,9),(5,11),
        (6,8),(6,10),(7,9),(7,11),
    ];

    PolyhedronDef { verts: v, faces, edges }
}

/// Get the polyhedron for a given network flag.
pub fn shape_for_flag(flag: u8) -> PolyhedronDef {
    use crate::constants::*;
    match flag {
        NET_BUILD => octahedron(),
        NET_RESEARCH => irregular(),        // wonky icosahedron
        NET_SWARM => tetrahedron(),
        NET_MINING => cube(),
        NET_DEFENSE => icosahedron(),       // many-faceted, shield coverage
        NET_FACTORY => cuboctahedron(),     // cut-corner cube, mechanical
        NET_MILITARY => dodecahedron(),     // pentagonal faces, sensory/watchful
        _ => octahedron(),
    }
}
