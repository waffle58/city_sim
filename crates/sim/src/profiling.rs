use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

#[derive(Clone, Debug)]
pub struct ProfileSample {
    pub name: &'static str,
    pub calls: u64,
    pub total_ns: u128,
    pub max_ns: u64,
}

#[derive(Default)]
struct ScopeStats {
    calls: u64,
    total_ns: u128,
    max_ns: u64,
}

/// Shared by all threads, so work done on workers shows up as well.
static SCOPES: Mutex<Option<HashMap<&'static str, ScopeStats>>> = Mutex::new(None);

pub struct ProfileScope {
    name: &'static str,
    started: Instant,
}

impl ProfileScope {
    #[inline]
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            started: Instant::now(),
        }
    }
}

impl Drop for ProfileScope {
    #[inline]
    fn drop(&mut self) {
        let elapsed = self.started.elapsed().as_nanos();
        let elapsed_ns = elapsed.min(u64::MAX as u128) as u64;
        let mut scopes = SCOPES.lock().unwrap_or_else(PoisonError::into_inner);
        let stats = scopes.get_or_insert_default().entry(self.name).or_default();
        stats.calls += 1;
        stats.total_ns += elapsed;
        stats.max_ns = stats.max_ns.max(elapsed_ns);
    }
}

pub fn drain_profile_samples() -> Vec<ProfileSample> {
    let scopes = SCOPES.lock().unwrap_or_else(PoisonError::into_inner).take();
    scopes
        .unwrap_or_default()
        .into_iter()
        .map(|(name, stats)| ProfileSample {
            name,
            calls: stats.calls,
            total_ns: stats.total_ns,
            max_ns: stats.max_ns,
        })
        .collect()
}

#[macro_export]
macro_rules! profile_scope {
    ($name:literal) => {
        let _city_sim_profile_scope = $crate::ProfileScope::new($name);
    };
}
