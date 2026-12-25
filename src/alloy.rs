//! Alloy mixing in whole millibuckets.

use serde::Deserialize;

/// Millibuckets in one ingot.
pub const INGOT: u32 = 144;
/// Tank capacity of a small vessel in the modpack config.
pub const VESSEL: u32 = 3024;
/// Tank capacity of a crucible in the modpack config.
pub const CRUCIBLE: u32 = 4608;

/// One metal of an alloy with its allowed share in percent, ends included.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub metal: String,
    pub min: u32,
    pub max: u32,
}

impl Part {
    /// Whether `amount` out of `total` is an allowed share.
    #[must_use]
    pub fn accepts(&self, amount: u32, total: u32) -> bool {
        let share = u64::from(amount) * 100;
        let total = u64::from(total);
        total > 0 && share >= total * u64::from(self.min) && share <= total * u64::from(self.max)
    }

    fn amounts(&self, total: u32) -> std::ops::RangeInclusive<u32> {
        (total * self.min).div_ceil(100)..=total * self.max / 100
    }
}

/// The fewest pieces that make up every amount from 0 to some limit.
struct Change {
    /// Number of pieces and the last piece used, `None` when out of reach.
    steps: Vec<Option<(u32, usize)>>,
}

impl Change {
    fn new(units: &[u32], limit: u32) -> Self {
        let mut steps = vec![None; limit as usize + 1];
        steps[0] = Some((0, 0));
        for amount in 1..steps.len() {
            steps[amount] = units
                .iter()
                .enumerate()
                .filter_map(|(i, &unit)| {
                    let (pieces, _) = steps[amount.checked_sub(unit as usize)?]?;
                    Some((pieces + 1, i))
                })
                .min();
        }
        Self { steps }
    }

    fn pieces(&self, amount: u32) -> Option<u32> {
        self.steps[amount as usize].map(|(pieces, _)| pieces)
    }

    fn counts(&self, units: &[u32], mut amount: u32) -> Vec<u32> {
        let mut counts = vec![0; units.len()];
        while let Some((1.., i)) = self.steps[amount as usize] {
            counts[i] += 1;
            amount -= units[i];
        }
        counts
    }
}

/// Finds how many pieces of each size to melt for a valid alloy.
///
/// `units[i]` lists the mB of the piece sizes at hand for `parts[i]`; the
/// answer has the same shape. The total is `need`, or the nearest larger one
/// up to `limit`, or the nearest smaller one. Among mixes with that total the
/// one with the fewest pieces wins.
#[must_use]
pub fn fit(parts: &[Part], units: &[Vec<u32>], need: u32, limit: u32) -> Option<Vec<Vec<u32>>> {
    if parts.is_empty() || parts.len() != units.len() || units.iter().flatten().any(|&u| u == 0) {
        return None;
    }
    let step = units.iter().flatten().copied().reduce(gcd)?;
    let changes: Vec<Change> = units.iter().map(|units| Change::new(units, limit)).collect();
    (need..=limit)
        .chain((1..need.min(limit + 1)).rev())
        .filter(|total| total.is_multiple_of(step))
        .find_map(|total| split(parts, &changes, total))
        .map(|amounts| {
            let counts = changes.iter().zip(units).zip(amounts);
            counts.map(|((change, units), amount)| change.counts(units, amount)).collect()
        })
}

/// Divides `total` between the parts using the fewest pieces overall.
fn split(parts: &[Part], changes: &[Change], total: u32) -> Option<Vec<u32>> {
    let size = total as usize + 1;
    // For every sum reached so far: pieces spent and the amount of the latest part.
    let mut layers: Vec<Vec<Option<(u32, u32)>>> = Vec::with_capacity(parts.len());
    let mut reached = vec![(0, 0)];
    for (part, change) in parts.iter().zip(changes) {
        let options: Vec<(u32, u32)> = part
            .amounts(total)
            .filter_map(|amount| Some((amount, change.pieces(amount)?)))
            .collect();
        let mut layer = vec![None; size];
        for &(sum, spent) in &reached {
            for &(amount, pieces) in &options {
                let Some(slot) = layer.get_mut((sum + amount) as usize) else { break };
                let candidate = (spent + pieces, amount);
                if slot.is_none_or(|best| candidate < best) {
                    *slot = Some(candidate);
                }
            }
        }
        reached = (0..=total)
            .filter_map(|sum| layer[sum as usize].map(|(pieces, _)| (sum, pieces)))
            .collect();
        layers.push(layer);
    }
    let mut left = total;
    let mut amounts = Vec::with_capacity(parts.len());
    for layer in layers.iter().rev() {
        let (_, amount) = layer[left as usize]?;
        amounts.push(amount);
        left -= amount;
    }
    amounts.reverse();
    Some(amounts)
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}
