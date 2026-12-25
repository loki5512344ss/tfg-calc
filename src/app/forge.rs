use std::cell::RefCell;
use std::rc::Rc;

use slint::ComponentHandle;
use tfg_calc::catalog::Catalog;
use tfg_calc::forge::{Kind, LIMIT, Order, Rule, Step, Work, solve};

use super::{index, int, model, refresh};
use crate::{ForgeState, MainWindow, PlanEntry, RuleEntry};

/// A row of the rule editor. No kind means the row is not used.
#[derive(Clone, Copy)]
struct Slot {
    kind: Option<Kind>,
    order: Order,
}

const EMPTY_SLOTS: [Slot; 3] = [
    Slot { kind: None, order: Order::Last },
    Slot { kind: None, order: Order::SecondLast },
    Slot { kind: None, order: Order::ThirdLast },
];

impl Slot {
    fn rule(self) -> Option<Rule> {
        Some(Rule { kind: self.kind?, order: self.order })
    }
}

struct Page {
    catalog: Rc<Catalog>,
    /// The recipe the slots were filled from, if they have not been edited since.
    item: Option<usize>,
    /// Items that match the search, as catalog indexes.
    found: Vec<usize>,
    /// The rules entered by hand, kept while an item is open.
    custom: [Slot; 3],
    slots: [Slot; 3],
    target: i32,
    start: Work,
    steps: Vec<Step>,
}

impl Page {
    fn work(&self) -> Work {
        self.steps.iter().fold(self.start, |work, &step| work.apply(step).unwrap_or(work))
    }

    fn restart(&mut self, position: i32) {
        self.start = Work::at(position);
        self.steps.clear();
    }

    fn search(&mut self, query: &str) {
        self.found = self.catalog.find_items(query);
    }

    fn choose_custom(&mut self) {
        if self.item.take().is_some() {
            self.slots = self.custom;
            self.restart(0);
        }
    }

    /// `row` is a row of the search result.
    fn choose_item(&mut self, row: usize) {
        let Some(&item) = self.found.get(row) else { return };
        let Some(recipe) = self.catalog.items.get(item) else { return };
        self.slots = EMPTY_SLOTS;
        for (slot, rule) in self.slots.iter_mut().zip(&recipe.rules) {
            *slot = Slot { kind: Some(rule.kind), order: rule.order };
        }
        self.item = Some(item);
        self.restart(0);
    }

    fn clear_rules(&mut self) {
        self.slots = EMPTY_SLOTS;
        self.custom = EMPTY_SLOTS;
        self.item = None;
    }

    fn set_rule(&mut self, slot: i32, kind: i32, order: i32) {
        if let (Some(slot), Some(&order)) =
            (self.slots.get_mut(index(slot)), Order::ALL.get(index(order)))
        {
            let kind = index(kind).checked_sub(1).and_then(|i| Kind::ALL.get(i)).copied();
            *slot = Slot { kind, order };
            self.custom = self.slots;
            self.item = None;
        }
    }

    fn press(&mut self, action: i32) {
        if let Some(&step) = Step::ALL.get(index(action))
            && self.work().apply(step).is_some()
        {
            self.steps.push(step);
        }
    }

    fn show(&self, state: &ForgeState) {
        let work = self.work();
        let rules: Vec<Rule> = self.slots.iter().filter_map(|slot| slot.rule()).collect();
        let plan = solve(work, self.target, &rules);

        let item = self.item.and_then(|item| self.catalog.items.get(item));
        let names = self.found.iter().map(|&i| self.catalog.items[i].name.as_str().into());
        state.set_items(refresh(state.get_items(), names.collect()));
        let row = self.item.and_then(|item| self.found.iter().position(|&i| i == item));
        state.set_item(row.map_or(-1, int));
        state.set_custom(self.item.is_none());
        state.set_title(item.map_or("Свой рецепт", |item| &item.name).into());
        state.set_input(
            item.map_or_else(String::new, |item| format!("Заготовка: {}", item.input)).into(),
        );
        state.set_rules(refresh(
            state.get_rules(),
            Vec::from(self.slots.map(|slot| {
                RuleEntry {
                    kind: slot
                        .kind
                        .and_then(|kind| Kind::ALL.iter().position(|&other| other == kind))
                        .map_or(0, |i| int(i + 1)),
                    order: Order::ALL.iter().position(|&order| order == slot.order).map_or(0, int),
                    met: slot.rule().is_some_and(|rule| work.satisfies(rule)),
                }
            })),
        ));
        state.set_target(self.target);
        state.set_position(work.position());
        state.set_can_undo(!self.steps.is_empty());
        state.set_allowed(model(Step::ALL.map(|step| work.apply(step).is_some())));
        state.set_failed(plan.is_none());
        state.set_status(self.status(plan.as_deref()).into());
        state.set_plan(model(
            plan.map_or_else(Vec::new, |plan| plan_entries(&plan, !rules.is_empty())),
        ));
    }

    fn status(&self, plan: Option<&[Step]>) -> String {
        match plan {
            None => "С такими последними ударами до этой цифры не дойти.".into(),
            Some([]) => format!("Готово. Нажатий: {}.", self.steps.len()),
            Some(plan) => format!("Осталось нажатий: {}. Короче пути нет.", plan.len()),
        }
    }
}

/// Joins equal steps. The final three stay apart when the recipe checks them.
fn plan_entries(plan: &[Step], split: bool) -> Vec<PlanEntry> {
    let free = plan.len().saturating_sub(3);
    let mut entries: Vec<PlanEntry> = Vec::new();
    for (i, &step) in plan.iter().enumerate() {
        let action = step as i32;
        let last = split && i >= free;
        match entries.last_mut() {
            Some(entry) if entry.action == action && entry.r#final == last => entry.count += 1,
            _ => entries.push(PlanEntry { action, count: 1, r#final: last }),
        }
    }
    entries
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Hit => "Удар",
        Kind::Draw => "Вытянуть",
        Kind::Punch => "Пробить",
        Kind::Bend => "Согнуть",
        Kind::Upset => "Осадить",
        Kind::Shrink => "Сжать",
    }
}

fn order_name(order: Order) -> &'static str {
    match order {
        Order::Any => "любой из трёх",
        Order::NotLast => "не последний",
        Order::Last => "последний",
        Order::SecondLast => "предпоследний",
        Order::ThirdLast => "третий с конца",
    }
}

pub fn start(window: &MainWindow, catalog: Rc<Catalog>) {
    let state = window.global::<ForgeState>();
    let kinds = Kind::ALL.map(|kind| kind_name(kind).into());
    state.set_kinds(model(std::iter::once("Не важно".into()).chain(kinds)));
    state.set_orders(model(Order::ALL.map(|order| order_name(order).into())));
    let page = Page {
        found: catalog.find_items(""),
        catalog,
        item: None,
        custom: EMPTY_SLOTS,
        slots: EMPTY_SLOTS,
        target: 75,
        start: Work::at(0),
        steps: Vec::new(),
    };
    page.show(&state);

    let page = Rc::new(RefCell::new(page));
    let weak = window.as_weak();
    let update = Rc::new(move |change: &dyn Fn(&mut Page)| {
        change(&mut page.borrow_mut());
        if let Some(window) = weak.upgrade() {
            page.borrow().show(&window.global::<ForgeState>());
        }
    });

    let on = Rc::clone(&update);
    state.on_search(move |query| on(&|page| page.search(&query)));
    let on = Rc::clone(&update);
    state.on_choose_custom(move || on(&|page| page.choose_custom()));
    let on = Rc::clone(&update);
    state.on_choose_item(move |item| on(&|page| page.choose_item(index(item))));
    let on = Rc::clone(&update);
    state.on_set_rule(move |slot, kind, order| on(&|page| page.set_rule(slot, kind, order)));
    let on = Rc::clone(&update);
    state.on_clear_rules(move || on(&|page| page.clear_rules()));
    let on = Rc::clone(&update);
    state.on_set_target(move |target| on(&|page| page.target = target.clamp(0, LIMIT)));
    let on = Rc::clone(&update);
    state.on_set_position(move |position| on(&|page| page.restart(position)));
    let on = Rc::clone(&update);
    state.on_press(move |action| on(&|page| page.press(action)));
    let on = Rc::clone(&update);
    state.on_undo(move || {
        on(&|page| {
            page.steps.pop();
        });
    });
    state.on_reset(move || update(&|page| page.restart(0)));
}
