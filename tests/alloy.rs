use tfg_calc::alloy::{CRUCIBLE, INGOT, Part, VESSEL, fit};
use tfg_calc::catalog::{Catalog, forms};

const DUSTS: [u32; 3] = [144, 36, 16];

fn part(min: u32, max: u32) -> Part {
    Part { metal: String::new(), min, max }
}

fn bronze() -> [Part; 2] {
    [part(70, 80), part(20, 30)]
}

/// Checks every share and returns the total and the number of pieces.
fn check(parts: &[Part], units: &[Vec<u32>], counts: &[Vec<u32>]) -> (u32, u32) {
    let amounts: Vec<u32> = counts
        .iter()
        .zip(units)
        .map(|(counts, units)| counts.iter().zip(units).map(|(count, unit)| count * unit).sum())
        .collect();
    let total = amounts.iter().sum();
    for (part, &amount) in parts.iter().zip(&amounts) {
        assert!(part.accepts(amount, total), "{amounts:?}");
    }
    (total, counts.iter().flatten().sum())
}

#[test]
fn share_limits_are_inclusive() {
    let copper = part(70, 80);
    assert!(copper.accepts(70, 100));
    assert!(copper.accepts(80, 100));
    assert!(!copper.accepts(69, 100));
    assert!(!copper.accepts(81, 100));
    assert!(!copper.accepts(0, 0));
}

#[test]
fn full_crucible_of_bronze_needs_only_whole_dusts() {
    let units = vec![DUSTS.to_vec(); 2];
    let counts = fit(&bronze(), &units, CRUCIBLE, CRUCIBLE).unwrap();
    assert_eq!(check(&bronze(), &units, &counts), (CRUCIBLE, 32));
}

#[test]
fn one_ingot_uses_the_fewest_pieces() {
    let units = vec![DUSTS.to_vec(); 2];
    let counts = fit(&bronze(), &units, INGOT, VESSEL).unwrap();
    // 108 of copper and 36 of tin.
    assert_eq!(counts, [vec![0, 3, 0], vec![0, 1, 0]]);
}

#[test]
fn result_matches_brute_force() {
    let sizes = [42, 31];
    let units = vec![sizes.to_vec(); 2];
    let parts = bronze();
    for need in [100, INGOT, 200, 288] {
        let counts = fit(&parts, &units, need, 600).unwrap();
        let found = check(&parts, &units, &counts);
        let range = || 0..=14_u32;
        let best = range()
            .flat_map(|a| range().map(move |b| (a, b)))
            .flat_map(|(a, b)| range().flat_map(move |c| range().map(move |d| [a, b, c, d])))
            .filter_map(|[a, b, c, d]| {
                let (copper, tin) = (a * 42 + b * 31, c * 42 + d * 31);
                let total = copper + tin;
                let valid = parts[0].accepts(copper, total) && parts[1].accepts(tin, total);
                (valid && (need..=600).contains(&total)).then_some((total, a + b + c + d))
            })
            .min();
        assert_eq!(Some(found), best, "{need}");
    }
}

#[test]
fn total_goes_down_when_the_limit_is_in_the_way() {
    let units = vec![vec![100]; 2];
    let counts = fit(&bronze(), &units, 1050, 1099).unwrap();
    assert_eq!(check(&bronze(), &units, &counts).0, 1000);
}

#[test]
fn unusable_input_gives_none() {
    let fits = |units: &[Vec<u32>]| fit(&bronze(), units, INGOT, VESSEL).is_some();
    assert!(!fits(&[vec![16]]));
    assert!(!fits(&[vec![16], vec![0]]));
    assert!(!fits(&[vec![16], vec![]]));
    assert!(!fits(&[vec![], vec![]]));
    assert!(fit(&[part(10, 20), part(10, 20)], &[vec![16], vec![16]], INGOT, VESSEL).is_none());
}

#[test]
fn every_alloy_fills_a_crucible_from_common_forms() {
    let catalog = Catalog::load().unwrap();
    for alloy in &catalog.alloys {
        for ore in [false, true] {
            let units: Vec<Vec<u32>> = alloy
                .parts
                .iter()
                .map(|part| {
                    let metal = catalog.metal(&part.metal).unwrap();
                    let forms = forms(metal.ores.first().filter(|_| ore));
                    forms.iter().filter(|form| form.common).map(|form| form.amount).collect()
                })
                .collect();
            for need in [INGOT, CRUCIBLE] {
                let counts = fit(&alloy.parts, &units, need, CRUCIBLE)
                    .unwrap_or_else(|| panic!("{} from {units:?}", alloy.metal));
                let (total, _) = check(&alloy.parts, &units, &counts);
                assert!(total.abs_diff(need) < INGOT, "{}: {total}", alloy.metal);
            }
        }
    }
}
