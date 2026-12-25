//! Anvil forging: the same rules the game checks and the shortest way to satisfy them.

use std::collections::VecDeque;
use std::str::FromStr;

use serde::Deserialize;

/// The work bar runs from 0 to this value; leaving it destroys the item.
pub const LIMIT: i32 = 150;

/// An anvil button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    HitLight,
    HitMedium,
    HitHard,
    Draw,
    Punch,
    Bend,
    Upset,
    Shrink,
}

impl Step {
    pub const ALL: [Self; 8] = [
        Self::HitLight,
        Self::HitMedium,
        Self::HitHard,
        Self::Draw,
        Self::Punch,
        Self::Bend,
        Self::Upset,
        Self::Shrink,
    ];

    /// How far the step moves the work bar.
    #[must_use]
    pub fn delta(self) -> i32 {
        match self {
            Self::HitLight => -3,
            Self::HitMedium => -6,
            Self::HitHard => -9,
            Self::Draw => -15,
            Self::Punch => 2,
            Self::Bend => 7,
            Self::Upset => 13,
            Self::Shrink => 16,
        }
    }

    fn kind(self) -> Kind {
        match self {
            Self::HitLight | Self::HitMedium | Self::HitHard => Kind::Hit,
            Self::Draw => Kind::Draw,
            Self::Punch => Kind::Punch,
            Self::Bend => Kind::Bend,
            Self::Upset => Kind::Upset,
            Self::Shrink => Kind::Shrink,
        }
    }
}

/// What a rule asks for. Any of the three hits counts as [`Kind::Hit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Hit,
    Draw,
    Punch,
    Bend,
    Upset,
    Shrink,
}

impl Kind {
    pub const ALL: [Self; 6] =
        [Self::Hit, Self::Draw, Self::Punch, Self::Bend, Self::Upset, Self::Shrink];
}

/// Which of the final three steps a rule looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Any,
    NotLast,
    Last,
    SecondLast,
    ThirdLast,
}

impl Order {
    pub const ALL: [Self; 5] =
        [Self::Last, Self::SecondLast, Self::ThirdLast, Self::NotLast, Self::Any];
}

/// A recipe rule such as `hit_second_last`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Rule {
    pub kind: Kind,
    pub order: Order,
}

/// The rule name is not one the game knows.
#[derive(Debug, thiserror::Error)]
#[error("unknown forging rule `{0}`")]
pub struct UnknownRule(String);

impl FromStr for Rule {
    type Err = UnknownRule;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        let unknown = || UnknownRule(name.to_owned());
        let (kind, order) = name.split_once('_').ok_or_else(unknown)?;
        let kind = match kind {
            "hit" => Kind::Hit,
            "draw" => Kind::Draw,
            "punch" => Kind::Punch,
            "bend" => Kind::Bend,
            "upset" => Kind::Upset,
            "shrink" => Kind::Shrink,
            _ => return Err(unknown()),
        };
        let order = match order {
            "any" => Order::Any,
            "not_last" => Order::NotLast,
            "last" => Order::Last,
            "second_last" => Order::SecondLast,
            "third_last" => Order::ThirdLast,
            _ => return Err(unknown()),
        };
        Ok(Self { kind, order })
    }
}

impl TryFrom<String> for Rule {
    type Error = UnknownRule;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        name.parse()
    }
}

/// An item on the anvil: the work bar and the last three steps, newest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Work {
    position: i32,
    last: [Option<Step>; 3],
}

impl Work {
    /// An item at `position` whose earlier steps are unknown.
    #[must_use]
    pub fn at(position: i32) -> Self {
        Self { position: position.clamp(0, LIMIT), last: [None; 3] }
    }

    #[must_use]
    pub fn position(&self) -> i32 {
        self.position
    }

    /// The item after `step`, or `None` if the step would leave the bar.
    #[must_use]
    pub fn apply(self, step: Step) -> Option<Self> {
        let position = self.position + step.delta();
        (0..=LIMIT)
            .contains(&position)
            .then_some(Self { position, last: [Some(step), self.last[0], self.last[1]] })
    }

    /// Whether the last three steps satisfy `rule`.
    #[must_use]
    pub fn satisfies(&self, rule: Rule) -> bool {
        let matches = |i: usize| self.last[i].is_some_and(|step| step.kind() == rule.kind);
        match rule.order {
            Order::Any => matches(0) || matches(1) || matches(2),
            Order::NotLast => matches(1) || matches(2),
            Order::Last => matches(0),
            Order::SecondLast => matches(1),
            Order::ThirdLast => matches(2),
        }
    }

    /// Whether the game would finish the recipe now.
    #[must_use]
    pub fn is_complete(&self, target: i32, rules: &[Rule]) -> bool {
        self.position == target && rules.iter().all(|&rule| self.satisfies(rule))
    }

    fn index(&self) -> usize {
        let code = |step: Option<Step>| step.map_or(0, |step| step as usize + 1);
        let steps = self.last.iter().fold(0, |acc, &step| acc * STEP_CODES + code(step));
        steps * POSITIONS + self.position.unsigned_abs() as usize
    }
}

const STEP_CODES: usize = Step::ALL.len() + 1;
const POSITIONS: usize = LIMIT as usize + 1;

/// The shortest list of steps that finishes the recipe, or `None` if the rules
/// contradict each other or the target is off the bar.
///
/// Equal steps go in a row, except among the final three when there are rules.
#[must_use]
pub fn solve(start: Work, target: i32, rules: &[Rule]) -> Option<Vec<Step>> {
    let mut came_from: Vec<Option<(Work, Step)>> = vec![None; POSITIONS * STEP_CODES.pow(3)];
    let mut queue = VecDeque::from([start]);
    while let Some(work) = queue.pop_front() {
        if work.is_complete(target, rules) {
            let fixed = if rules.is_empty() { 0 } else { 3 };
            return Some(group(start, trace(&came_from, start, work), fixed));
        }
        for step in Step::ALL {
            let Some(next) = work.apply(step) else {
                continue;
            };
            let slot = &mut came_from[next.index()];
            if slot.is_none() && next != start {
                *slot = Some((work, step));
                queue.push_back(next);
            }
        }
    }
    None
}

fn trace(came_from: &[Option<(Work, Step)>], start: Work, end: Work) -> Vec<Step> {
    let mut steps = Vec::new();
    let mut work = end;
    while work != start {
        let Some((previous, step)) = came_from[work.index()] else {
            break;
        };
        steps.push(step);
        work = previous;
    }
    steps.reverse();
    steps
}

/// Puts equal steps in a row, leaving the last `fixed` ones as they are.
fn group(start: Work, mut plan: Vec<Step>, fixed: usize) -> Vec<Step> {
    let free = plan.len().saturating_sub(fixed);
    let mut groups: Vec<(Step, i32)> = Vec::new();
    for &step in &plan[..free] {
        match groups.iter_mut().find(|(other, _)| *other == step) {
            Some((_, count)) => *count += 1,
            None => groups.push((step, 1)),
        }
    }
    groups.sort_by_key(|(step, _)| std::cmp::Reverse(step.delta()));
    let mut ordered = Vec::with_capacity(free);
    if arrange(start.position, &mut groups, &mut ordered) {
        plan.splice(..free, ordered);
    }
    plan
}

/// Orders whole groups so that the bar never leaves its limits.
fn arrange(position: i32, groups: &mut Vec<(Step, i32)>, out: &mut Vec<Step>) -> bool {
    if groups.is_empty() {
        return true;
    }
    for i in 0..groups.len() {
        let (step, count) = groups[i];
        let next = position + step.delta() * count;
        if !(0..=LIMIT).contains(&next) {
            continue;
        }
        groups.remove(i);
        let length = out.len();
        out.extend((0..count).map(|_| step));
        if arrange(next, groups, out) {
            return true;
        }
        out.truncate(length);
        groups.insert(i, (step, count));
    }
    false
}
