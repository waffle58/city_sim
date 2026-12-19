use serde::{Deserialize, Serialize};

/// A kind of road. Data, not code, so it can later come from content files.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoadType {
    pub name: String,
    pub width: f32,
    pub lanes: u8,
    pub speed: f32,
    pub texture: String, // texture id/path, resolved on the Godot side
}

/// An intersection or endpoint. Elevation is read from the terrain, never stored here.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct RoadNode {
    pub id: u32,
    pub pos: [f32; 2],
}

/// A straight road between two nodes.
/// TODO: optional curve control point later; reserve it before saves exist.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct RoadSegment {
    pub id: u32,
    pub a: u32,
    pub b: u32,
    pub road_type: u16, // index into Roads::types
    pub length: f32,    // cached at creation
}

/// The road graph. NOTE: ids equal vector indices because nothing can be
/// removed yet. When you add deletion, switch to stable ids + a lookup.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Roads {
    pub types: Vec<RoadType>,
    pub nodes: Vec<RoadNode>,
    pub segments: Vec<RoadSegment>,
    /// Bumped on every change so the renderer knows when to rebuild.
    #[serde(skip)]
    pub revision: u32,
    /// Per node index: indices of the segments touching it. Rebuilt, never saved.
    #[serde(skip)]
    adjacency: Vec<Vec<u32>>,
}

impl Default for Roads {
    fn default() -> Self {
        Roads {
            types: vec![RoadType {
                name: "street".to_string(),
                width: 6.0,
                lanes: 2,
                speed: 8.0,
                texture: String::new(),
            }],
            nodes: Vec::new(),
            segments: Vec::new(),
            revision: 0,
            adjacency: Vec::new(),
        }
    }
}

impl Roads {
    pub fn add_node(&mut self, pos: [f32; 2]) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push(RoadNode { id, pos });
        self.adjacency.push(Vec::new());
        self.revision += 1;
        id
    }

    pub fn add_segment(&mut self, a: u32, b: u32, road_type: u16) -> Result<u32, String> {
        if a == b {
            return Err("segment endpoints must differ".into());
        }
        if a as usize >= self.nodes.len() || b as usize >= self.nodes.len() {
            return Err(format!("unknown node in segment {}-{}", a, b));
        }
        if road_type as usize >= self.types.len() {
            return Err(format!("unknown road type {}", road_type));
        }
        if self.segment_between(a, b).is_some() {
            return Err(format!("segment {}-{} already exists", a, b));
        }
        let pa = self.nodes[a as usize].pos;
        let pb = self.nodes[b as usize].pos;
        let length = ((pb[0] - pa[0]).powi(2) + (pb[1] - pa[1]).powi(2)).sqrt();

        let id = self.segments.len() as u32;
        self.segments.push(RoadSegment { id, a, b, road_type, length });
        self.adjacency[a as usize].push(id);
        self.adjacency[b as usize].push(id);
        self.revision += 1;
        Ok(id)
    }

    pub fn segment_between(&self, a: u32, b: u32) -> Option<u32> {
        self.adjacency.get(a as usize)?.iter().copied().find(|&s| {
            let seg = &self.segments[s as usize];
            (seg.a == a && seg.b == b) || (seg.a == b && seg.b == a)
        })
    }

    /// (other node id, segment id) for every road touching `node`.
    /// This is the hook pathfinding builds on.
    pub fn neighbors(&self, node: u32) -> Vec<(u32, u32)> {
        let Some(list) = self.adjacency.get(node as usize) else {
            return Vec::new();
        };
        list.iter()
            .map(|&s| {
                let seg = &self.segments[s as usize];
                let other = if seg.a == node { seg.b } else { seg.a };
                (other, s)
            })
            .collect()
    }

    /// Call after loading a save (adjacency isn't serialized).
    pub fn rebuild_adjacency(&mut self) {
        self.adjacency = vec![Vec::new(); self.nodes.len()];
        for seg in &self.segments {
            self.adjacency[seg.a as usize].push(seg.id);
            self.adjacency[seg.b as usize].push(seg.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_connect_nodes() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([30.0, 40.0]);
        let s = r.add_segment(a, b, 0).unwrap();
        assert!((r.segments[s as usize].length - 50.0).abs() < 1e-3);
        assert_eq!(r.neighbors(a), vec![(b, s)]);
        assert_eq!(r.neighbors(b), vec![(a, s)]);
    }

    #[test]
    fn bad_segments_are_rejected() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([10.0, 0.0]);
        assert!(r.add_segment(a, a, 0).is_err()); // self loop
        assert!(r.add_segment(a, 99, 0).is_err()); // unknown node
        assert!(r.add_segment(a, b, 7).is_err()); // unknown type
        assert!(r.add_segment(a, b, 0).is_ok());
        assert!(r.add_segment(b, a, 0).is_err()); // duplicate, either direction
    }

    #[test]
    fn adjacency_rebuilds_from_segments() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([10.0, 0.0]);
        let s = r.add_segment(a, b, 0).unwrap();
        r.adjacency.clear();
        r.rebuild_adjacency();
        assert_eq!(r.neighbors(a), vec![(b, s)]);
    }
}