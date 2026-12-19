use crate::roads::Roads;

/// Route over the road graph between two RoadNode ids, both ends included.
/// Returns None if there is no route.
///
/// TODO: A*. Use integer costs (for example length in millimetres divided by
/// speed) and break ties by node id, so results are deterministic.
pub fn find_path(_roads: &Roads, from: u32, to: u32) -> Option<Vec<u32>> {
    if from == to {
        return Some(vec![from]);
    }
    None
}