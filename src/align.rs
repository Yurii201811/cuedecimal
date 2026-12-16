//! Bounded order-preserving sequence alignment. Match the numeric values,
//! never compare the cue IDs or the timecode digits themselves.
use crate::{Comparison, Finding, Mention};

const GAP: u16 = 3;

fn cost(a: &Mention, b: &Mention) -> u16 {
    if a.unit != b.unit {
        if a.millionths == b.millionths { 3 } else { 4 }
    } else if a.millionths != b.millionths {
        3
    } else {
        0
    }
}

fn reason(a: &Mention, b: &Mention) -> (Finding, String) {
    if a.unit != b.unit {
        let name = |m: &Mention| if m.unit.is_empty() { "no unit" } else { m.unit };
        return (
            Finding::UnitChanged,
            format!("Check the unit ({} → {}).", name(a), name(b)),
        );
    }
    let (before, after) = (a.millionths, b.millionths);
    if before == after {
        return (Finding::Match, "Same value and unit.".into());
    }
    let detail = if before != 0 && after != 0 && before.signum() != after.signum() {
        "The sign changed.".into()
    } else if before != 0 && after != 0 && after % before == 0 {
        format!("The caption value is {}× the script value.", after / before)
    } else if before != 0 && after != 0 && before % after == 0 {
        format!(
            "The caption value is 1/{} of the script value.",
            before / after
        )
    } else {
        format!("The value changed from {} to {}.", a.value, b.value)
    };
    (Finding::Changed, detail)
}

pub(super) fn compare(left: Vec<Mention>, right: Vec<Mention>) -> Vec<Comparison> {
    let (n, m) = (left.len(), right.len());
    // At most (2,001)^2 u16 entries. The cost is bounded by 12,000.
    let mut distance = vec![0u16; (n + 1) * (m + 1)];
    let index = |i: usize, j: usize| i * (m + 1) + j;
    for i in 0..=n {
        distance[index(i, m)] = (n - i) as u16 * GAP;
    }
    for j in 0..=m {
        distance[index(n, j)] = (m - j) as u16 * GAP;
    }
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            let paired = cost(&left[i], &right[j]) + distance[index(i + 1, j + 1)];
            let skip = GAP + distance[index(i + 1, j)].min(distance[index(i, j + 1)]);
            distance[index(i, j)] = paired.min(skip);
        }
    }
    let mut items = Vec::with_capacity(n.max(m));
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        let here = distance[index(i, j)];
        // Break ties toward the earlier pair. This makes repeated values stable.
        if i < n && j < m && here == cost(&left[i], &right[j]) + distance[index(i + 1, j + 1)] {
            let (status, detail) = reason(&left[i], &right[j]);
            items.push(Comparison {
                status,
                script: Some(left[i].clone()),
                caption: Some(right[j].clone()),
                detail,
            });
            i += 1;
            j += 1;
        } else if i < n && here == GAP + distance[index(i + 1, j)] {
            items.push(Comparison {
                status: Finding::Missing,
                script: Some(left[i].clone()),
                caption: None,
                detail: "No corresponding value in the captions. Check the surrounding cues."
                    .into(),
            });
            i += 1;
        } else {
            items.push(Comparison {
                status: Finding::Extra,
                script: None,
                caption: Some(right[j].clone()),
                detail: "No corresponding value in the script.".into(),
            });
            j += 1;
        }
    }
    items
}
