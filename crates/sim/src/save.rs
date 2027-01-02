use crate::forest::Forest;
use crate::ids::{CitizenId, HouseholdId};
use crate::mapdata::MapData;
use crate::roads::Roads;
use crate::sim::{CivRoute, Sim};
use crate::terrain::{Terrain, TerrainSaveData, TerrainSource};
use crate::tunables::Tunables;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::Path;

/// 24 stores terrain edits with fractional heights.
/// 25 adds the player's rivers: `rivers` in terrain/data.json and terrain edits
/// with the source `River`. Older saves have neither and load as they are.
/// 26 adds forest/data.json, the trees the player planted or felled.
const SAVE_VERSION: u32 = 26;
// Version: 0.05-26-Overhaul-Beta
const CITIZENS_PER_SHARD: usize = 10_000;
const MAP_FILE: &str = "terrain/map.bin";

#[derive(Serialize, Deserialize)]
struct Meta {
    version: u32,
    world_seed: u64,
    tick_count: u64,
    food: i64,
    population_cap: u32,
    tunables: Tunables,
    next_civ_id: u32,
    next_growth_tick: u64,
    next_death_tick: u64,
    total_deaths: u64,
    next_household_id: u32,
    next_couple_tick: u64,
    next_site_id: u32,
}

#[derive(Serialize, Deserialize)]
struct Shard {
    ids: Vec<CitizenId>,
    eq: Vec<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    base_eq: Vec<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    native_born: Vec<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    aptitude: Vec<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    female: Vec<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    death_tick: Vec<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    household_id: Vec<HouseholdId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    surname_from: Vec<CitizenId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pos: Vec<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    target: Vec<[f32; 2]>,
}
#[derive(Serialize, Deserialize)]
struct HouseholdShard {
    ids: Vec<HouseholdId>,
    member_starts: Vec<u32>,
    member_ids: Vec<CitizenId>,
}
/// Sites were removed; the file is still written, empty, so the save layout is unchanged.
#[derive(Serialize, Deserialize)]
struct SitesShard {
    ids: Vec<u32>,
    xs: Vec<f32>,
    ys: Vec<f32>,
    kinds: Vec<u8>,
}

struct ColumnarFormatter;
impl serde_json::ser::Formatter for ColumnarFormatter {
    fn begin_array<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        w.write_all(b"[")
    }
    fn end_array<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        w.write_all(b"]")
    }
    fn begin_array_value<W: ?Sized + std::io::Write>(
        &mut self,
        w: &mut W,
        first: bool,
    ) -> std::io::Result<()> {
        if !first {
            w.write_all(b",")?;
        }
        Ok(())
    }
    fn begin_object<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        w.write_all(b"{")
    }
    fn end_object<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        w.write_all(b"\n}")
    }
    fn begin_object_key<W: ?Sized + std::io::Write>(
        &mut self,
        w: &mut W,
        first: bool,
    ) -> std::io::Result<()> {
        if first {
            w.write_all(b"\n  ")?;
        } else {
            w.write_all(b",\n  ")?;
        }
        Ok(())
    }
    fn begin_object_value<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        w.write_all(b": ")
    }
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    let mut buf = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, ColumnarFormatter);
    value
        .serialize(&mut ser)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    let mut file = fs::File::create(path)?;
    file.write_all(&buf)?;
    // On disk before the swap: a power cut must not leave an empty file.
    file.sync_all()
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> std::io::Result<T> {
    let named = |kind, error: String| {
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        let folder = path.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy();
        std::io::Error::new(kind, format!("{folder}/{file}: {error}"))
    };
    let s = fs::read_to_string(path).map_err(|e| named(e.kind(), e.to_string()))?;
    serde_json::from_str(&s).map_err(|e| named(std::io::ErrorKind::InvalidData, e.to_string()))
}

/// Written last: without it a `.tmp` folder was cut off. The menu's recovery reads it.
const COMPLETE_FILE: &str = "complete";

/// The folder next to a save with `suffix` after its whole name, which may
/// itself contain dots.
fn beside(path: &Path, suffix: &str) -> std::path::PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

fn migrate_legacy_road_widths(roads: &mut Roads, save_version: u32) {
    if save_version == 18 {
        for profile in &mut roads.profiles {
            profile.width += profile.sidewalk_width * 2.0 + profile.shoulder_width * 2.0;
        }
    }
}

fn save_shards(
    dir: &Path,
    ids: &[CitizenId],
    eq: &[f32],
    base_eq: &[f32],
    native_born: &[bool],
    aptitude: &[f32],
    female: &[bool],
    household_id: &[HouseholdId],
    surname_from: &[CitizenId],
    pos: &[[f32; 2]],
    target: &[[f32; 2]],
    death_tick: Option<&[u64]>,
) -> std::io::Result<()> {
    let n = ids.len();
    let shard_count = ((n + CITIZENS_PER_SHARD - 1) / CITIZENS_PER_SHARD).max(1);
    for shard_idx in 0..shard_count {
        let start = shard_idx * CITIZENS_PER_SHARD;
        let end = (start + CITIZENS_PER_SHARD).min(n);
        let shard = Shard {
            ids: ids[start..end].to_vec(),
            eq: eq[start..end].to_vec(),
            base_eq: base_eq
                .get(start..end)
                .map(|s| s.to_vec())
                .unwrap_or_default(),
            native_born: native_born
                .get(start..end)
                .map(|s| s.to_vec())
                .unwrap_or_default(),
            aptitude: aptitude
                .get(start..end)
                .map(|s| s.to_vec())
                .unwrap_or_default(),
            female: female
                .get(start..end)
                .map(|s| s.to_vec())
                .unwrap_or_default(),
            death_tick: death_tick
                .map(|d| d[start..end].to_vec())
                .unwrap_or_default(),
            household_id: household_id
                .get(start..end)
                .map(|s| s.to_vec())
                .unwrap_or_default(),
            surname_from: surname_from
                .get(start..end)
                .map(|s| s.to_vec())
                .unwrap_or_default(),
            pos: pos.get(start..end).map(|s| s.to_vec()).unwrap_or_default(),
            target: target
                .get(start..end)
                .map(|s| s.to_vec())
                .unwrap_or_default(),
        };
        let shard_dir = dir.join(format!("{:03}", shard_idx));
        fs::create_dir_all(&shard_dir)?;
        write_json(&shard_dir.join("data.json"), &shard)?;
    }
    Ok(())
}

struct LoadedShards {
    ids: Vec<CitizenId>,
    eq: Vec<f32>,
    base_eq: Vec<f32>,
    native_born: Vec<bool>,
    aptitude: Vec<f32>,
    female: Vec<bool>,
    death_tick: Vec<u64>,
    household_id: Vec<HouseholdId>,
    surname_from: Vec<CitizenId>,
    pos: Vec<[f32; 2]>,
    target: Vec<[f32; 2]>,
}

fn load_shards(dir: &Path) -> std::io::Result<LoadedShards> {
    let mut out = LoadedShards {
        ids: Vec::new(),
        eq: Vec::new(),
        base_eq: Vec::new(),
        native_born: Vec::new(),
        aptitude: Vec::new(),
        female: Vec::new(),
        death_tick: Vec::new(),
        household_id: Vec::new(),
        surname_from: Vec::new(),
        pos: Vec::new(),
        target: Vec::new(),
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(out);
    };
    let mut shard_dirs: Vec<_> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    shard_dirs.sort();

    for shard in shard_dirs {
        let s: Shard = read_json(&shard.join("data.json"))?;
        out.ids.extend(s.ids);
        out.eq.extend(s.eq);
        out.base_eq.extend(s.base_eq);
        out.native_born.extend(s.native_born);
        out.aptitude.extend(s.aptitude);
        out.female.extend(s.female);
        out.death_tick.extend(s.death_tick);
        out.household_id.extend(s.household_id);
        out.surname_from.extend(s.surname_from);
        out.pos.extend(s.pos);
        out.target.extend(s.target);
    }
    Ok(out)
}

impl Sim {
    pub fn save(&self, dir: &str) -> std::io::Result<()> {
        let final_path = Path::new(dir);
        let tmp_path = beside(final_path, ".tmp");

        // The marker goes first, so a half-removed folder never looks finished.
        let _ = fs::remove_file(tmp_path.join(COMPLETE_FILE));
        let _ = fs::remove_dir_all(&tmp_path);
        fs::create_dir_all(&tmp_path)?;

        let meta = Meta {
            version: SAVE_VERSION,
            world_seed: self.world_seed,
            tick_count: self.tick_count,
            food: self.food,
            population_cap: self.population_cap,
            tunables: self.tunables.clone(),
            next_civ_id: self.next_civ_id,
            next_growth_tick: self.next_growth_tick,
            next_death_tick: self.next_death_tick,
            total_deaths: self.total_deaths,
            next_household_id: self.next_household_id,
            next_couple_tick: self.next_couple_tick,
            next_site_id: 0,
        };
        write_json(&tmp_path.join("meta.json"), &meta)?;
        let sites_dir = tmp_path.join("sites");
        fs::create_dir_all(&sites_dir)?;
        let sites_shard = SitesShard {
            ids: Vec::new(),
            xs: Vec::new(),
            ys: Vec::new(),
            kinds: Vec::new(),
        };
        write_json(&sites_dir.join("data.json"), &sites_shard)?;
        let citizens_dir = tmp_path.join("citizens");
        let alive_dir = citizens_dir.join("alive");
        let dead_dir = citizens_dir.join("dead");
        fs::create_dir_all(&alive_dir)?;
        fs::create_dir_all(&dead_dir)?;
        let roads_dir = tmp_path.join("roads");
        fs::create_dir_all(&roads_dir)?;
        write_json(&roads_dir.join("data.json"), &self.roads)?;
        let terrain_dir = tmp_path.join("terrain");
        fs::create_dir_all(&terrain_dir)?;
        write_json(&terrain_dir.join("data.json"), &self.terrain.save_data())?;
        let forest_dir = tmp_path.join("forest");
        fs::create_dir_all(&forest_dir)?;
        write_json(&forest_dir.join("data.json"), &self.forest.save_data())?;
        if let Some(map) = self.terrain.map() {
            // The map never changes, so later saves link it instead of
            // rewriting what can be well over 100 MB.
            let (previous, next) = (final_path.join(MAP_FILE), tmp_path.join(MAP_FILE));
            let reusable = MapData::file_id(&previous).is_ok_and(|id| id == map.id);
            if !reusable || fs::hard_link(&previous, &next).is_err() {
                map.write(&next)?;
            }
        }
        save_shards(
            &alive_dir,
            &self.civ_ids,
            &self.civ_eq,
            &self.civ_base_eq,
            &self.civ_native_born,
            &self.civ_aptitude,
            &self.civ_female,
            &self.civ_household,
            &self.civ_surname_from,
            &self.civ_pos,    // new
            &self.civ_target, // new
            None,
        )?;
        save_shards(
            &dead_dir,
            &self.dead_civ_ids,
            &self.dead_civ_eq,
            &[],
            &[],
            &[],
            &[],
            &[], // household_id
            &[], // surname_from
            &[], // pos
            &[], // target
            Some(&self.dead_civ_death_tick),
        )?;
        let households_dir = tmp_path.join("households");
        fs::create_dir_all(&households_dir)?;
        let household_shard = HouseholdShard {
            ids: self.household_ids.clone(),
            member_starts: self.household_member_starts.clone(),
            member_ids: self.household_member_ids.clone(),
        };
        write_json(&households_dir.join("data.json"), &household_shard)?;
        fs::File::create(tmp_path.join(COMPLETE_FILE))?.sync_all()?;

        // The previous save stays as .bak until the next one replaces it.
        let bak_path = beside(final_path, ".bak");
        // A .bak held open by another program cannot be moved: it then stays, and the
        // previous save steps aside under the spare name instead.
        let spare_path = beside(final_path, ".bak.tmp");
        let mut previous = &bak_path;
        if final_path.exists() {
            let _ = fs::remove_dir_all(&spare_path);
            let moved = !bak_path.exists() || fs::rename(&bak_path, &spare_path).is_ok();
            // The spare itself may be the one held open.
            if !moved && !(spare_path.exists() && fs::remove_dir_all(&bak_path).is_ok()) {
                previous = &spare_path;
            }
            fs::rename(final_path, previous)?;
        }
        if let Err(e) = fs::rename(&tmp_path, final_path) {
            let _ = fs::rename(previous, final_path); // best-effort restore
            return Err(e);
        }
        let _ = fs::remove_dir_all(&spare_path);
        Ok(())
    }

    /// "Save as": saves only where there is no city and nothing a city could be
    /// recovered from, so another city can never be overwritten.
    pub fn save_new(&self, dir: &str) -> std::io::Result<()> {
        let path = Path::new(dir);
        let taken = path.exists()
            || beside(path, ".bak").exists()
            || beside(path, ".bak.tmp").exists()
            || beside(path, ".tmp").join(COMPLETE_FILE).exists();
        if taken {
            return Err(std::io::ErrorKind::AlreadyExists.into());
        }
        self.save(dir)
    }

    pub fn load(dir: &str) -> std::io::Result<Self> {
        let root = Path::new(dir);
        let meta: Meta = read_json(&root.join("meta.json"))?;

        if !(17..=SAVE_VERSION).contains(&meta.version) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                if meta.version > SAVE_VERSION {
                    format!(
                        "it was saved by a newer version of the game (format {}, this game reads up to {})",
                        meta.version, SAVE_VERSION
                    )
                } else {
                    format!("it is from a version of the game that is too old (format {})", meta.version)
                },
            ));
        }

        let citizens_dir = root.join("citizens");
        let alive = load_shards(&citizens_dir.join("alive"))?;
        let dead = load_shards(&citizens_dir.join("dead"))?;
        let household_shard: HouseholdShard = read_json(&root.join("households/data.json"))?;
        let sites_shard: SitesShard = read_json(&root.join("sites/data.json"))?;
        let mut roads: Roads = read_json(&root.join("roads/data.json"))?;
        let mut terrain = if meta.version >= 21 {
            let data: TerrainSaveData = read_json(&root.join("terrain/data.json"))?;
            let map = match data.source {
                TerrainSource::Map => {
                    Some(std::sync::Arc::new(MapData::read(&root.join(MAP_FILE))?))
                }
                TerrainSource::Flat { .. } => None,
            };
            Terrain::from_save_data(data, map)
                .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?
        } else {
            Terrain::default_world()
        };
        let forest = if meta.version >= 26 {
            Forest::from_save_data(read_json(&root.join("forest/data.json"))?)
                .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?
        } else {
            Forest::default()
        };
        // Legacy saves stored carriageway-only width; current saves store the
        // full cross-section budget.
        migrate_legacy_road_widths(&mut roads, meta.version);
        roads.normalize_profiles();
        roads.validate_ids().map_err(|e| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("invalid road graph: {}", e),
            )
        })?;
        roads.rebuild_adjacency();
        // A save taken mid-placement can contain nodes with no road.
        roads.prune_orphan_nodes();
        roads.revision = roads.revision.max(1);
        if sites_shard.ids.len() != sites_shard.xs.len()
            || sites_shard.ids.len() != sites_shard.ys.len()
            || sites_shard.ids.len() != sites_shard.kinds.len()
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "sites shard column lengths mismatched",
            ));
        }

        if household_shard.member_starts.len() != household_shard.ids.len() + 1 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "household member_starts length {} != ids length {} + 1",
                    household_shard.member_starts.len(),
                    household_shard.ids.len()
                ),
            ));
        }
        if household_shard.member_starts.last().copied().unwrap_or(0) as usize
            != household_shard.member_ids.len()
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "household member_starts.last != member_ids.len",
            ));
        }
        for i in 0..household_shard.ids.len() {
            if household_shard.member_starts[i + 1] < household_shard.member_starts[i] {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("household member_starts not monotonic at {}", i),
                ));
            }
            if household_shard.member_starts[i + 1] == household_shard.member_starts[i] {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("empty household {} in save", household_shard.ids[i]),
                ));
            }
        }

        let mut seen: std::collections::HashSet<CitizenId> = std::collections::HashSet::new();
        for &civ_id in &household_shard.member_ids {
            if !seen.insert(civ_id) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("civ {} appears in multiple households", civ_id),
                ));
            }
        }
        if seen.len() != alive.ids.len() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("{} civs but {} in households", alive.ids.len(), seen.len()),
            ));
        }
        let n = alive.ids.len();
        if alive.eq.len() != n
            || alive.base_eq.len() != n
            || alive.native_born.len() != n
            || alive.aptitude.len() != n
            || alive.female.len() != n
            || alive.surname_from.len() != n
            || alive.household_id.len() != n
            || alive.pos.len() != n
            || alive.target.len() != n
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "alive columns mismatched: ids={} eq={} base_eq={} native={} apt={} female={}",
                    n,
                    alive.eq.len(),
                    alive.base_eq.len(),
                    alive.native_born.len(),
                    alive.aptitude.len(),
                    alive.female.len()
                ),
            ));
        }
        let nd = dead.ids.len();
        if dead.eq.len() != nd || dead.death_tick.len() != nd {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "dead columns mismatched: ids={} eq={} tick={}",
                    nd,
                    dead.eq.len(),
                    dead.death_tick.len()
                ),
            ));
        }

        terrain.highways_built = roads.map_highways;
        if let Some(map) = terrain.map() {
            let half = crate::highways::half_extent(&terrain);
            crate::highways::exits::refresh(&mut roads, &map.roads, half);
        }
        let mut sim = Sim {
            world_seed: meta.world_seed,
            tick_count: meta.tick_count,
            food: meta.food,
            population_cap: meta.population_cap,
            tunables: meta.tunables,
            civ_ids: alive.ids,
            civ_eq: alive.eq,
            civ_base_eq: alive.base_eq,
            civ_native_born: alive.native_born,
            civ_aptitude: alive.aptitude,
            civ_female: alive.female,
            next_civ_id: meta.next_civ_id,
            next_growth_tick: meta.next_growth_tick,
            next_death_tick: meta.next_death_tick,
            dead_civ_ids: dead.ids,
            dead_civ_eq: dead.eq,
            dead_civ_death_tick: dead.death_tick,
            total_deaths: meta.total_deaths,
            civ_household: alive.household_id,
            household_ids: household_shard.ids,
            household_member_starts: household_shard.member_starts,
            household_member_ids: household_shard.member_ids,
            next_household_id: meta.next_household_id,
            next_couple_tick: meta.next_couple_tick,
            civ_surname_from: alive.surname_from,
            civ_pos: alive.pos,
            civ_target: alive.target,
            civ_route: vec![CivRoute::default(); n],
            civ_rows: Default::default(),
            dead_rows: Default::default(),
            household_rows: Default::default(),
            terrain,
            roads,
            forest,
            road_grader: Default::default(),
        };
        sim.rebuild_id_maps();
        sim.sync_roads_terrain();
        Ok(sim)
    }
}
#[cfg(test)]
mod road_width_migration_tests {
    use super::*;

    #[test]
    fn only_version_18_gets_legacy_road_width_migration() {
        let mut v17_roads = Roads::default();
        let v17_width = v17_roads.profiles[0].width;
        migrate_legacy_road_widths(&mut v17_roads, 17);
        assert!((v17_roads.profiles[0].width - v17_width).abs() < 1e-6);

        let mut roads = Roads::default();
        let profile = &mut roads.profiles[0];
        profile.width = 6.0;
        assert_eq!(profile.sidewalk_width, 1.5);
        assert_eq!(profile.shoulder_width, 0.25);

        migrate_legacy_road_widths(&mut roads, 18);
        assert!((roads.profiles[0].width - 9.5).abs() < 1e-6);

        let current_width = roads.profiles[0].width;
        migrate_legacy_road_widths(&mut roads, SAVE_VERSION);
        assert!((roads.profiles[0].width - current_width).abs() < 1e-6);

        migrate_legacy_road_widths(&mut roads, 19);
        assert!((roads.profiles[0].width - current_width).abs() < 1e-6);
    }

    #[test]
    fn saving_leaves_the_backup_of_a_similarly_named_city_alone() {
        let root = std::env::temp_dir().join(format!("city_sim_save_names_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let other = root.join("St.bak");
        fs::create_dir_all(&other).unwrap();
        let path = root.join("St. Helens");
        for _ in 0..2 {
            Sim::new(7).save(path.to_str().unwrap()).unwrap();
        }
        assert!(other.exists() && path.join("meta.json").exists());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 3);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_previous_save_is_kept_until_the_next_one_is_in_place() {
        let root = std::env::temp_dir().join(format!("city_sim_save_bak_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (path, bak) = (root.join("city"), root.join("city.bak"));
        let mut sim = Sim::new(7);
        sim.save(path.to_str().unwrap()).unwrap();
        sim.food += 1;
        sim.save(path.to_str().unwrap()).unwrap();
        let food = |dir: &Path| Sim::load(dir.to_str().unwrap()).unwrap().food;
        assert_eq!(food(&bak), food(&path) - 1);

        // A swap that failed twice leaves no city folder: the backup is then the only copy.
        fs::remove_dir_all(&path).unwrap();
        sim.save(path.to_str().unwrap()).unwrap();
        assert!(bak.join("meta.json").exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_locked_file_in_the_backup_does_not_stop_saving() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = std::env::temp_dir().join(format!("city_sim_save_lock_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (path, bak) = (root.join("city"), root.join("city.bak"));
        let mut sim = Sim::new(7);
        for _ in 0..2 {
            sim.food += 1;
            sim.save(path.to_str().unwrap()).unwrap();
        }
        let food = |dir: &Path| Sim::load(dir.to_str().unwrap()).unwrap().food;
        let kept = food(&bak);
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(bak.join("meta.json")).unwrap();
        for _ in 0..2 {
            sim.food += 1;
            sim.save(path.to_str().unwrap()).unwrap();
            assert_eq!(food(&path), sim.food);
        }
        drop(lock);
        assert_eq!(food(&bak), kept, "the locked backup is left whole");
        sim.food += 1;
        sim.save(path.to_str().unwrap()).unwrap();
        assert_eq!(food(&bak), sim.food - 1);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn save_as_never_overwrites_a_city_or_what_is_left_of_one() {
        let root = std::env::temp_dir().join(format!("city_sim_save_as_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let sim = Sim::new(7);
        let save_new = |name: &str| sim.save_new(root.join(name).to_str().unwrap());
        save_new("Town").unwrap();
        for left in ["Bak.bak", "Spare.bak.tmp", "Whole.tmp"] {
            fs::create_dir_all(root.join(left)).unwrap();
        }
        fs::write(root.join("Whole.tmp").join(COMPLETE_FILE), "").unwrap();
        fs::write(root.join("File"), "x").unwrap();
        let mut names = vec!["Town", "Bak", "Spare", "Whole", "File"];
        if cfg!(windows) {
            names.push("tOWN");
        }
        for name in names {
            let error = save_new(name).unwrap_err();
            assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists, "{name}");
        }
        assert_eq!(fs::read_to_string(root.join("File")).unwrap(), "x");
        assert!(!root.join("Town.bak").exists(), "the city was not saved over");
        // An unfinished first save is no city.
        fs::create_dir_all(root.join("Cut.tmp")).unwrap();
        save_new("Cut").unwrap();
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_finished_save_is_marked_complete() {
        let path = std::env::temp_dir().join(format!("city_sim_save_mark_{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Sim::new(7).save(path.to_str().unwrap()).unwrap();
        assert!(path.join("complete").exists());
        fs::remove_dir_all(&path).unwrap();
    }

    #[test]
    fn rivers_round_trip_and_saves_without_them_still_load() {
        let path = std::env::temp_dir().join(format!("city_sim_save_rivers_{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        let path_string = path.to_str().unwrap();
        let mut sim = Sim::new(7);
        let bed = |sim: &Sim| sim.terrain.height_at_world(0.0, 300.0);
        let dry = bed(&sim);
        let plan = (sim.terrain).plan_river(&[[-200.0, 300.0], [200.0, 300.0]], 10.0, 2.0);
        let id = sim.terrain.create_river(plan.unwrap(), None);
        let dug = bed(&sim);
        assert!(dug < dry - 1.5);
        sim.save(path_string).unwrap();

        let mut loaded = Sim::load(path_string).unwrap();
        assert!((bed(&loaded) - dug).abs() < 1e-3);
        assert!(loaded.terrain.water_flow(0.0, 300.0).is_some());
        assert!(loaded.terrain.remove_river(id).is_some());
        assert!((bed(&loaded) - dry).abs() < 1e-3);

        // What an older game wrote: no rivers, and an older number.
        loaded.save(path_string).unwrap();
        let data_path = path.join("terrain/data.json");
        let mut data: serde_json::Value = read_json(&data_path).unwrap();
        data.as_object_mut().unwrap().remove("rivers").unwrap();
        write_json(&data_path, &data).unwrap();
        let meta_path = path.join("meta.json");
        let mut meta: serde_json::Value = read_json(&meta_path).unwrap();
        for version in 21..=24 {
            meta["version"] = serde_json::Value::from(version);
            write_json(&meta_path, &meta).unwrap();
            let old = Sim::load(path_string).expect("older saves load");
            assert!(old.terrain.rivers.list.is_empty());
        }
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn planted_and_felled_trees_round_trip_and_older_saves_have_none() {
        let path = std::env::temp_dir().join(format!("city_sim_save_trees_{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        let path_string = path.to_str().unwrap();
        let mut sim = Sim::new(7);
        let Sim { forest, terrain, roads, .. } = &mut sim;
        let brush = crate::forest::Sweep { from: [0.0, 100.0], to: [50.0, 100.0], radius: 30.0 };
        assert!(forest.plant(terrain, roads, brush, 0.7, &[1.0; 6]));
        assert!(forest.plant_one(terrain, roads, [0.0, 250.0], &[1.0; 6]).is_ok());
        assert!(forest.fell_natural([-2, 3], 7800));
        sim.save(path_string).unwrap();

        let mut loaded = Sim::load(path_string).unwrap();
        let text = |sim: &Sim| serde_json::to_string(&sim.forest.save_data()).unwrap();
        assert_eq!(text(&loaded), text(&sim));
        assert!(loaded.forest.edits.is_felled([-2, 3], 7800));
        // Trees brushed before saving are still known to stand there.
        let Sim { forest, terrain, roads, .. } = &mut loaded;
        assert!(!forest.plant(terrain, roads, brush, 0.7, &[1.0; 6]));

        fs::remove_dir_all(path.join("forest")).unwrap();
        assert!(Sim::load(path_string).is_err());
        let meta_path = path.join("meta.json");
        let mut meta: serde_json::Value = read_json(&meta_path).unwrap();
        meta["version"] = serde_json::Value::from(25);
        write_json(&meta_path, &meta).unwrap();
        let old = Sim::load(path_string).expect("version 25 saves load");
        assert_eq!(old.forest.edits.planted_count(), 0);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn version_19_save_load_preserves_full_road_width() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "city_sim_save_v19_{}_{}",
            std::process::id(),
            unique
        ));
        let path_string = path.to_str().unwrap();
        let sim = Sim::new(7);
        let expected_width = sim.roads.profiles[0].width;
        sim.save(path_string).unwrap();

        let meta_path = path.join("meta.json");
        let mut meta: serde_json::Value = read_json(&meta_path).unwrap();
        meta["version"] = serde_json::Value::from(19);
        write_json(&meta_path, &meta).unwrap();

        let loaded = Sim::load(path_string).expect("version 19 saves remain loadable");
        assert!((loaded.roads.profiles[0].width - expected_width).abs() < 1e-6);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn version_18_save_load_migrates_legacy_road_width() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "city_sim_save_v18_{}_{}",
            std::process::id(),
            unique
        ));
        let path_string = path.to_str().unwrap();
        let sim = Sim::new(7);
        let expected_width = sim.roads.profiles[0].width;
        sim.save(path_string).unwrap();

        let meta_path = path.join("meta.json");
        let mut meta: serde_json::Value = read_json(&meta_path).unwrap();
        meta["version"] = serde_json::Value::from(18);
        write_json(&meta_path, &meta).unwrap();

        let roads_path = path.join("roads").join("data.json");
        let mut road_data: serde_json::Value = read_json(&roads_path).unwrap();
        let profile = &mut road_data["profiles"][0];
        let legacy_width = profile["width"].as_f64().unwrap()
            - profile["sidewalk_width"].as_f64().unwrap() * 2.0
            - profile["shoulder_width"].as_f64().unwrap() * 2.0;
        profile["width"] = serde_json::Value::from(legacy_width);
        write_json(&roads_path, &road_data).unwrap();

        let loaded = Sim::load(path_string).expect("version 18 saves migrate their road width");
        assert!((loaded.roads.profiles[0].width - expected_width).abs() < 1e-6);
        fs::remove_dir_all(path).unwrap();
    }
}
