// SPDX-License-Identifier: AGPL-3.0-only
//! Build the single-linkage hierarchy from mutual-reachability distances.

// ── Types ────────────────────────────────────────────────────────────────────
#[rustfmt::skip]
pub(super) struct Node {
    pub children: Vec<usize>,
    pub size:     u32,
    pub distance: f64,
}

pub(super) struct Hierarchy(Vec<Node>);

#[rustfmt::skip]
struct Edge {
    from:     usize,
    to:       usize,
    distance: f64,
}

#[rustfmt::skip]
struct Components {
    parent: Vec<usize>,
    size:   Vec<usize>,
    node:   Vec<usize>,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl Hierarchy {
    pub(super) fn build(count: usize, distance: impl Fn(usize, usize) -> f64) -> Self {
        let mut edges = spanning_tree(count, distance);
        edges.sort_unstable_by(|a, b| a.distance.total_cmp(&b.distance));

        #[rustfmt::skip]
        let leaves = (0..count).map(|_| Node {
            children: Vec::new(),
            size:     1,
            distance: 0.0,
        });
        let mut nodes: Vec<_> = leaves.collect();
        let mut components = Components::new(count);
        let mut touched = Vec::new();

        // All edges at one distance form a single level, even when codes coincide.
        for level in edges.chunk_by(|a, b| a.distance.total_cmp(&b.distance).is_eq()) {
            join_level(level, &mut components, &mut nodes, &mut touched);
        }
        Self(nodes)
    }

    pub(super) fn root(&self) -> usize {
        self.0.len() - 1
    }

    pub(super) fn node(&self, index: usize) -> &Node {
        &self.0[index]
    }
}

impl Components {
    #[rustfmt::skip]
    fn new(count: usize) -> Self {
        Self {
            parent: (0..count).collect(),
            size:   vec![1; count],
            node:   (0..count).collect(),
        }
    }

    fn root(&mut self, mut point: usize) -> usize {
        while self.parent[point] != point {
            self.parent[point] = self.parent[self.parent[point]];
            point = self.parent[point];
        }
        point
    }

    fn union(&mut self, a: usize, b: usize) {
        let mut a = self.root(a);
        let mut b = self.root(b);
        if a == b {
            return;
        }
        if self.size[a] < self.size[b] {
            std::mem::swap(&mut a, &mut b);
        }
        self.parent[b] = a;
        self.size[a] += self.size[b];
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn spanning_tree(count: usize, distance: impl Fn(usize, usize) -> f64) -> Vec<Edge> {
    let mut edges = Vec::with_capacity(count - 1);
    let mut pending: Vec<_> = (1..count).collect();
    let mut incoming = vec![(f64::INFINITY, 0); count];
    let mut current = 0;

    while !pending.is_empty() {
        let mut nearest = 0;
        for (index, &point) in pending.iter().enumerate() {
            let weight = distance(current, point);
            if weight < incoming[point].0 {
                incoming[point] = (weight, current);
            }
            if incoming[point].0 < incoming[pending[nearest]].0 {
                nearest = index;
            }
        }

        let next = pending.swap_remove(nearest);
        let (distance, from) = incoming[next];
        edges.push(Edge {
            from,
            to: next,
            distance,
        });
        current = next;
    }
    edges
}

fn join_level(
    level: &[Edge],
    components: &mut Components,
    nodes: &mut Vec<Node>,
    touched: &mut Vec<(usize, usize)>,
) {
    touched.clear();
    for edge in level {
        for point in [edge.from, edge.to] {
            let root = components.root(point);
            touched.push((root, components.node[root]));
        }
    }
    for edge in level {
        components.union(edge.from, edge.to);
    }
    for (root, _) in &mut *touched {
        *root = components.root(*root);
    }
    touched.sort_unstable();
    touched.dedup();

    for group in touched.chunk_by(|a, b| a.0 == b.0) {
        let children: Vec<_> = group.iter().map(|&(_, node)| node).collect();
        let size = children.iter().map(|&node| nodes[node].size).sum();
        components.node[group[0].0] = nodes.len();
        nodes.push(Node {
            children,
            size,
            distance: level[0].distance,
        });
    }
}
