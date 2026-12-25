use tfg_calc::catalog::Catalog;
use tfg_calc::forge::{LIMIT, Rule, Step, Work, solve};

fn rules(names: &str) -> Vec<Rule> {
    names.split_whitespace().map(|name| name.parse().unwrap()).collect()
}

fn replay(start: Work, plan: &[Step]) -> Work {
    plan.iter().fold(start, |work, &step| work.apply(step).expect("plan leaves the bar"))
}

#[test]
fn steps_cannot_leave_the_bar() {
    assert!(Work::at(0).apply(Step::HitLight).is_none());
    assert!(Work::at(LIMIT).apply(Step::Punch).is_none());
    assert_eq!(Work::at(3).apply(Step::HitLight).unwrap().position(), 0);
}

#[test]
fn rules_look_at_the_final_three_steps() {
    let work = replay(Work::at(50), &[Step::Upset, Step::Bend, Step::Punch, Step::HitHard]);
    let holds = |name: &str| work.satisfies(name.parse().unwrap());
    assert!(holds("hit_last") && holds("hit_any") && !holds("hit_not_last"));
    assert!(holds("punch_second_last") && holds("punch_not_last") && !holds("punch_last"));
    assert!(holds("bend_third_last") && holds("bend_any"));
    assert!(!holds("upset_any"));
}

#[test]
fn unknown_rules_are_rejected() {
    for name in ["hit_first", "weld_last", "hit"] {
        assert!(name.parse::<Rule>().is_err(), "{name}");
    }
}

#[test]
fn every_recipe_is_solvable_for_every_target_the_game_can_roll() {
    let start = Work::at(0);
    let mut seen: Vec<Vec<Rule>> = Vec::new();
    for item in Catalog::load().unwrap().items {
        if seen.contains(&item.rules) {
            continue;
        }
        for target in 40..114 {
            let plan = solve(start, target, &item.rules)
                .unwrap_or_else(|| panic!("{} at {target}", item.name));
            assert!(replay(start, &plan).is_complete(target, &item.rules));
        }
        seen.push(item.rules);
    }
}

#[test]
fn plan_is_the_shortest() {
    fn reachable(work: Work, target: i32, rules: &[Rule], depth: usize) -> bool {
        work.is_complete(target, rules)
            || depth > 0
                && Step::ALL.iter().any(|&step| {
                    work.apply(step).is_some_and(|next| reachable(next, target, rules, depth - 1))
                })
    }
    let rules = rules("punch_last bend_not_last draw_not_last");
    for target in [40, 57, 71] {
        let plan = solve(Work::at(0), target, &rules).unwrap();
        assert!(!reachable(Work::at(0), target, &rules, plan.len() - 1), "{target}: {plan:?}");
    }
}

#[test]
fn equal_steps_go_in_a_row_before_the_final_three() {
    let rules = rules("hit_last hit_second_last hit_third_last");
    for target in 40..114 {
        let plan = solve(Work::at(0), target, &rules).unwrap();
        let mut free = plan[..plan.len() - 3].to_vec();
        let length = free.len();
        free.dedup();
        let mut kinds = free.clone();
        kinds.sort_by_key(|step| step.delta());
        kinds.dedup();
        assert_eq!(free.len(), kinds.len(), "{target}: {length} steps, {plan:?}");
    }
}

#[test]
fn contradicting_rules_and_bad_targets_have_no_plan() {
    assert!(solve(Work::at(0), 60, &rules("hit_last punch_last")).is_none());
    assert!(solve(Work::at(0), LIMIT + 1, &[]).is_none());
}

#[test]
fn finished_work_needs_no_steps() {
    let rules = rules("draw_last");
    let plan = solve(Work::at(0), 60, &rules).unwrap();
    let done = replay(Work::at(0), &plan);
    assert_eq!(solve(done, 60, &rules), Some(Vec::new()));
}

#[test]
fn without_rules_all_equal_steps_go_in_a_row() {
    let mut plan = solve(Work::at(0), LIMIT, &[]).unwrap();
    assert_eq!(replay(Work::at(0), &plan).position(), LIMIT);
    plan.dedup();
    let mut kinds = plan.clone();
    kinds.sort_by_key(|step| step.delta());
    kinds.dedup();
    assert_eq!(plan.len(), kinds.len(), "{plan:?}");
}
