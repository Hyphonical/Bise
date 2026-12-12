// SPDX-License-Identifier: AGPL-3.0-only

use super::*;

#[test]
fn default_options_find_separated_groups_and_noise() -> anyhow::Result<()> {
    let points = [
        0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 10.0, 10.1, 10.2, 10.3, 10.4, 10.5, 90.0,
    ];
    let groups = line_labels(&points, Options::default())?;

    assert_group(&groups[..6]);
    assert_group(&groups[6..12]);
    assert_ne!(groups[0], groups[6]);
    assert_eq!(groups[12], None);
    Ok(())
}

#[test]
fn excess_of_mass_can_keep_a_parent_or_select_its_children() -> anyhow::Result<()> {
    let options = Options {
        min_cluster_size: 2,
        min_samples: 1,
    };
    for (gap, same_group) in [(1.5, true), (2.0, false)] {
        let groups = line_labels(&[0.0, 1.0, 1.0 + gap, 2.0 + gap, 14.0, 15.0], options)?;
        assert_group(&groups[..2]);
        assert_group(&groups[2..4]);
        assert_group(&groups[4..]);
        assert_eq!(groups[0] == groups[2], same_group, "gap: {gap}");
        assert_ne!(groups[0], groups[4]);
    }
    Ok(())
}

#[test]
fn equal_weight_edges_do_not_create_arbitrary_clusters() -> anyhow::Result<()> {
    let options = Options {
        min_cluster_size: 2,
        min_samples: 1,
    };
    let labels = line_labels(&[0.0, 1.0, 2.0, 3.0, 4.0, 5.0], options)?;
    assert_eq!(labels, vec![None; 6]);
    Ok(())
}

#[test]
fn clusters_duplicate_packed_codes_without_expanding_vectors() -> anyhow::Result<()> {
    let mut codes = vec![[0x44; 512]; 6];
    codes.extend([[0xBB; 512]; 6]);
    codes.push([0x0F; 512]);
    let groups = crate::store::cluster_codes(&codes, Options::default())?;

    assert_group(&groups[..6]);
    assert_group(&groups[6..12]);
    assert_ne!(groups[0], groups[6]);
    assert_eq!(groups[12], None);
    Ok(())
}

#[test]
fn returns_noise_without_comparing_points_when_input_is_too_small() -> anyhow::Result<()> {
    for count in [0, 1, 4] {
        let groups = labels(count, Options::default(), |_, _| {
            panic!("unexpected distance call")
        })?;
        assert_eq!(groups, vec![None; count]);
    }
    Ok(())
}

#[test]
fn rejects_invalid_options() {
    for (min_cluster_size, min_samples) in [(1, 1), (2, 0)] {
        let options = Options {
            min_cluster_size,
            min_samples,
        };
        assert!(line_labels(&[0.0, 1.0], options).is_err());
    }
}

fn assert_group(group: &[Option<usize>]) {
    assert!(group[0].is_some());
    assert!(group.iter().all(|&label| label == group[0]));
}

fn line_labels(points: &[f64], options: Options) -> anyhow::Result<Vec<Option<usize>>> {
    labels(points.len(), options, |a, b| (points[a] - points[b]).abs())
}
