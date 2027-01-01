//! Plain vertex data built on worker threads, and its conversion for Godot.

use godot::classes::mesh::ArrayType;
use godot::prelude::*;

/// An indexed mesh around `origin`. Tangents and colours may be empty.
#[derive(Default, Debug)]
pub struct MeshData {
    pub origin: [f32; 3],
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub tangents: Vec<[f32; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<i32>,
}

impl MeshData {
    pub fn at(origin: [f32; 3]) -> Self {
        MeshData {
            origin,
            ..Default::default()
        }
    }

    /// Adds a world position, stored relative to the origin.
    pub fn push_position(&mut self, p: [f32; 3]) -> i32 {
        let o = self.origin;
        self.positions.push([p[0] - o[0], p[1] - o[1], p[2] - o[2]]);
        self.positions.len() as i32 - 1
    }

    /// Two triangles whose front is the side from which a-b-d-c runs clockwise.
    pub fn quad(&mut self, [a, b, c, d]: [i32; 4]) {
        self.indices.extend([a, b, c, b, d, c]);
    }

    /// Connects the last two rows of `columns` vertices, facing up when the
    /// columns run to the right (+z when heading +x).
    pub fn join_rows(&mut self, columns: usize) {
        let end = self.positions.len() as i32;
        let columns = columns as i32;
        let (from, to) = (end - 2 * columns, end - columns);
        for i in 0..columns - 1 {
            self.quad([from + i, to + i, from + i + 1, to + i + 1]);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for p in &self.positions {
            for axis in 0..3 {
                low[axis] = low[axis].min(p[axis]);
                high[axis] = high[axis].max(p[axis]);
            }
        }
        (low, high)
    }

    /// Arrays for `ArrayMesh.add_surface_from_arrays`; empty for an empty mesh.
    pub fn to_arrays(&self) -> VarArray {
        if self.is_empty() {
            return VarArray::new();
        }
        let vector3 = |v: &[[f32; 3]]| -> PackedVector3Array {
            v.iter().map(|p| Vector3::new(p[0], p[1], p[2])).collect()
        };
        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        let mut set = |slot: ArrayType, value: Variant| arrays.set(slot.ord() as usize, &value);
        set(ArrayType::VERTEX, vector3(&self.positions).to_variant());
        set(ArrayType::NORMAL, vector3(&self.normals).to_variant());
        let uvs: PackedVector2Array = self.uvs.iter().map(|p| Vector2::new(p[0], p[1])).collect();
        set(ArrayType::TEX_UV, uvs.to_variant());
        set(
            ArrayType::INDEX,
            PackedInt32Array::from(self.indices.as_slice()).to_variant(),
        );
        if !self.tangents.is_empty() {
            let tangents = PackedFloat32Array::from(self.tangents.as_flattened());
            set(ArrayType::TANGENT, tangents.to_variant());
        }
        if !self.colors.is_empty() {
            let colors: PackedColorArray = self
                .colors
                .iter()
                .map(|c| Color::from_rgba(c[0], c[1], c[2], c[3]))
                .collect();
            set(ArrayType::COLOR, colors.to_variant());
        }
        arrays
    }

    /// `{origin, aabb, arrays}` with the box relative to the origin.
    pub fn to_dictionary(&self) -> VarDictionary {
        let (low, high) = self.bounds();
        let vector = |v: [f32; 3]| Vector3::new(v[0], v[1], v[2]);
        let mut out = VarDictionary::new();
        out.set("origin", vector(self.origin));
        out.set("aabb", Aabb::new(vector(low), vector(high) - vector(low)));
        out.set("arrays", &self.to_arrays());
        out
    }
}
