// SPDX-License-Identifier: AGPL-3.0-only
//! Condense the hierarchy and select clusters by excess of mass.

use super::hierarchy::Hierarchy;

// ── Types ────────────────────────────────────────────────────────────────────
#[rustfmt::skip]
struct Cluster {
    root:      usize,
    birth:     f64,
    stability: f64,
    children:  Vec<usize>,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl Cluster {
    fn new(root: usize, birth: f64) -> Self {
        Self {
            root,
            birth,
            stability: 0.0,
            children: Vec::new(),
        }
    }

    fn record_departures(&mut self, count: u32, level: f64) {
        // Equal levels contribute nothing, including infinity for duplicate points.
        if count > 0 && level > self.birth {
            self.stability += f64::from(count) * (level - self.birth);
        }
    }
}

// ── Functions ────────────────────────────────────────────────────────────────
pub(super) fn labels(tree: &Hierarchy, count: usize, min_size: u32) -> Vec<Option<usize>> {
    let clusters = condense(tree, min_size);
    let selected = select(&clusters);
    let mut labels = vec![None; count];
    let mut pending = vec![0];
    let mut next_label = 0;

    while let Some(cluster) = pending.pop() {
        if selected[cluster] {
            mark_samples(tree, clusters[cluster].root, next_label, &mut labels);
            next_label += 1;
        } else {
            pending.extend(clusters[cluster].children.iter().rev());
        }
    }
    labels
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn condense(tree: &Hierarchy, min_size: u32) -> Vec<Cluster> {
    let mut clusters = vec![Cluster::new(tree.root(), 0.0)];
    let mut pending = vec![(tree.root(), 0)];
    let mut large = Vec::new();

    while let Some((index, cluster)) = pending.pop() {
        let node = tree.node(index);
        let level = node.distance.recip();
        large.clear();
        large.extend(
            node.children
                .iter()
                .copied()
                .filter(|&child| tree.node(child).size >= min_size),
        );

        if let [child] = large.as_slice() {
            let departed = node.size - tree.node(*child).size;
            clusters[cluster].record_departures(departed, level);
            pending.push((*child, cluster));
            continue;
        }

        clusters[cluster].record_departures(node.size, level);
        for &child in &large {
            let child_cluster = clusters.len();
            clusters.push(Cluster::new(child, level));
            clusters[cluster].children.push(child_cluster);
            pending.push((child, child_cluster));
        }
    }
    clusters
}

fn select(clusters: &[Cluster]) -> Vec<bool> {
    let mut selected = vec![false; clusters.len()];
    let mut subtree_mass = vec![0.0; clusters.len()];

    // Children have later IDs. On equal stability choose the parent, except the root.
    for (index, cluster) in clusters.iter().enumerate().skip(1).rev() {
        let children_mass: f64 = cluster
            .children
            .iter()
            .map(|&child| subtree_mass[child])
            .sum();
        selected[index] = cluster.stability >= children_mass;
        subtree_mass[index] = cluster.stability.max(children_mass);
    }
    selected
}

fn mark_samples(tree: &Hierarchy, root: usize, label: usize, labels: &mut [Option<usize>]) {
    let mut pending = vec![root];
    while let Some(index) = pending.pop() {
        if index < labels.len() {
            labels[index] = Some(label);
        } else {
            pending.extend(&tree.node(index).children);
        }
    }
}
