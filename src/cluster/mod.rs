// SPDX-License-Identifier: AGPL-3.0-only
//! HDBSCAN over distances supplied by the caller.

mod hierarchy;
mod selection;

use anyhow::ensure;

use self::hierarchy::Hierarchy;

// ── Types ────────────────────────────────────────────────────────────────────
#[rustfmt::skip]
#[derive(Clone, Copy)]
pub(crate) struct Options {
    pub min_cluster_size: usize,
    pub min_samples:      usize,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl Default for Options {
    fn default() -> Self {
        Self {
            min_cluster_size: 5,
            min_samples: 5,
        }
    }
}

// ── Functions ────────────────────────────────────────────────────────────────
/// Find stable groups below the root; `None` marks noise. Distances must be finite,
/// nonnegative, symmetric, and zero between identical points.
pub(crate) fn labels(
    count: usize,
    options: Options,
    distance: impl Fn(usize, usize) -> f64,
) -> anyhow::Result<Vec<Option<usize>>> {
    ensure!(
        options.min_cluster_size >= 2,
        "minimum cluster size must be at least 2"
    );
    ensure!(options.min_samples > 0, "minimum samples must be positive");
    if count < options.min_cluster_size {
        return Ok(vec![None; count]);
    }
    ensure!(u32::try_from(count).is_ok(), "too many points to cluster");
    let min_size = u32::try_from(options.min_cluster_size)?;

    let core = core_distances(count, options.min_samples, &distance);
    let reachability = |a, b| distance(a, b).max(core[a]).max(core[b]);
    let tree = Hierarchy::build(count, reachability);
    Ok(selection::labels(&tree, count, min_size))
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn core_distances(
    count: usize,
    min_samples: usize,
    distance: &impl Fn(usize, usize) -> f64,
) -> Vec<f64> {
    let rank = min_samples.min(count - 1) - 1;
    let mut row = Vec::with_capacity(count - 1);
    let mut core = Vec::with_capacity(count);

    for point in 0..count {
        row.clear();
        row.extend(
            (0..count)
                .filter(|&other| other != point)
                .map(|other| distance(point, other)),
        );
        let (_, kth, _) = row.select_nth_unstable_by(rank, f64::total_cmp);
        core.push(*kth);
    }
    core
}

#[cfg(test)]
#[path = "../../tests/cluster/mod.rs"]
mod tests;
