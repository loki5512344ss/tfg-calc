use std::cell::RefCell;
use std::rc::Rc;

use slint::{ComponentHandle, Model};
use tfg_calc::alloy::{CRUCIBLE, INGOT, Part, VESSEL, fit};
use tfg_calc::catalog::{Alloy, Catalog, Form, Metal, forms};

use super::{color, index, int, model, refresh};
use crate::{AlloyState, FormEntry, MainWindow, PartRow};

/// A small vessel takes this many different stacks at once.
const VESSEL_SLOTS: usize = 4;

/// What the player has to get one metal from.
struct Choice {
    /// 0 is the pure metal, the rest are its ores.
    source: usize,
    forms: Vec<Form>,
    enabled: Vec<bool>,
    counts: Vec<u32>,
    /// The share set by hand, in percent.
    share: Option<u32>,
}

impl Choice {
    fn new(metal: Option<&Metal>, source: usize, share: Option<u32>) -> Self {
        let ore = metal.and_then(|metal| metal.ores.get(source.checked_sub(1)?));
        let forms = forms(ore);
        Self {
            source,
            enabled: forms.iter().map(|form| form.common).collect(),
            counts: vec![0; forms.len()],
            forms,
            share,
        }
    }

    fn enabled_forms(&self) -> impl Iterator<Item = usize> {
        (0..self.forms.len()).filter(|&i| self.enabled[i])
    }

    fn amount(&self) -> u32 {
        self.forms.iter().zip(&self.counts).map(|(form, count)| form.amount * count).sum()
    }
}

struct Page {
    catalog: Rc<Catalog>,
    alloy: usize,
    need: u32,
    choices: Vec<Choice>,
    fitted: bool,
}

impl Page {
    fn new(catalog: Rc<Catalog>) -> Self {
        let mut page =
            Self { catalog, alloy: 0, need: CRUCIBLE, choices: Vec::new(), fitted: false };
        page.choose(0);
        page
    }

    fn alloy(&self) -> &Alloy {
        &self.catalog.alloys[self.alloy]
    }

    fn part_metal(&self, part: usize) -> Option<&Metal> {
        self.catalog.metal(&self.alloy().parts.get(part)?.metal)
    }

    fn choose(&mut self, alloy: usize) {
        self.alloy = alloy.min(self.catalog.alloys.len() - 1);
        self.choices = (0..self.alloy().parts.len())
            .map(|part| Choice::new(self.part_metal(part), 0, None))
            .collect();
        self.refit();
    }

    fn set_source(&mut self, part: usize, source: usize) {
        let share = self.choices.get(part).and_then(|choice| choice.share);
        let choice = Choice::new(self.part_metal(part), source, share);
        if let Some(slot) = self.choices.get_mut(part) {
            *slot = choice;
        }
        self.refit();
    }

    fn toggle_form(&mut self, part: usize, form: usize) {
        if let Some(enabled) =
            self.choices.get_mut(part).and_then(|choice| choice.enabled.get_mut(form))
        {
            *enabled = !*enabled;
        }
        self.refit();
    }

    /// A negative share hands the choice back to the program.
    fn set_share(&mut self, part: usize, share: i32) {
        let limits = self.alloy().parts.get(part).map(|part| (part.min, part.max));
        if let (Some((min, max)), Some(choice)) = (limits, self.choices.get_mut(part)) {
            choice.share = u32::try_from(share).ok().map(|share| share.clamp(min, max));
        }
        self.refit();
    }

    fn refit(&mut self) {
        let parts: Vec<Part> = self
            .alloy()
            .parts
            .iter()
            .zip(&self.choices)
            .map(|(part, choice)| match choice.share {
                // Whole pieces rarely give the exact percent.
                Some(share) => Part {
                    metal: part.metal.clone(),
                    min: part.min.max(share.saturating_sub(1)),
                    max: part.max.min(share + 1),
                },
                None => part.clone(),
            })
            .collect();
        let units: Vec<Vec<u32>> = self
            .choices
            .iter()
            .map(|choice| choice.enabled_forms().map(|i| choice.forms[i].amount).collect())
            .collect();
        let limit = if self.need <= VESSEL { VESSEL } else { CRUCIBLE };
        let found = fit(&parts, &units, self.need, limit);
        self.fitted = found.is_some();
        for (part, choice) in self.choices.iter_mut().enumerate() {
            choice.counts.fill(0);
            if let Some(counts) = found.as_ref().and_then(|found| found.get(part)) {
                let enabled: Vec<usize> = choice.enabled_forms().collect();
                for (form, &count) in enabled.into_iter().zip(counts) {
                    choice.counts[form] = count;
                }
            }
        }
    }

    fn show(&self, state: &AlloyState) {
        let alloy = self.alloy();
        let total: u32 = self.choices.iter().map(Choice::amount).sum();
        let shown = state.get_parts();
        let rows = alloy.parts.iter().zip(&self.choices).enumerate().map(|(i, (part, choice))| {
            let metal = self.part_metal(i);
            let amount = choice.amount();
            let share = if total == 0 { 0.0 } else { amount as f32 * 100.0 / total as f32 };
            let entries = (0..choice.forms.len()).map(|i| FormEntry {
                name: choice.forms[i].name.into(),
                amount: choice.forms[i].amount.cast_signed(),
                enabled: choice.enabled[i],
                count: choice.counts[i].cast_signed(),
            });
            let old = shown.row_data(i).unwrap_or_default();
            PartRow {
                name: name(metal).into(),
                color: color(metal),
                sources: refresh(old.sources, sources(metal)),
                source: int(choice.source),
                forms: refresh(old.forms, entries.collect()),
                amount: amount.cast_signed(),
                share,
                min: part.min.cast_signed(),
                max: part.max.cast_signed(),
                pinned: choice.share.map_or(-1, u32::cast_signed),
            }
        });
        let rows = rows.collect();
        state.set_current(int(self.alloy));
        state.set_title(name(self.catalog.metal(&alloy.metal)).into());
        state.set_need(self.need.cast_signed());
        state.set_parts(refresh(shown, rows));
        state.set_total(self.total_text(total).into());
        state.set_verdict(self.verdict(total).into());
        state.set_valid(self.fitted);
    }

    fn total_text(&self, total: u32) -> String {
        if !self.fitted {
            return "Не собрать".into();
        }
        let ingots = total / INGOT;
        match total % INGOT {
            0 => format!("{total} мБ = {ingots} сл."),
            rest => format!("{total} мБ = {ingots} сл. + {rest} мБ"),
        }
    }

    fn verdict(&self, total: u32) -> String {
        if !self.fitted {
            return "Из этих кусков нужные доли не выходят. Включи другие куски или верни \
                    процент на авто."
                .into();
        }
        let pieces: u32 = self.choices.iter().flat_map(|choice| &choice.counts).sum();
        let stacks = self
            .choices
            .iter()
            .flat_map(|choice| &choice.counts)
            .filter(|&&count| count > 0)
            .count();
        let place = if total > VESSEL {
            format!("Нужен тигель, в малый сосуд влезает {VESSEL} мБ.")
        } else if stacks > VESSEL_SLOTS {
            format!("Нужен тигель: видов кусков {stacks}, а слотов в сосуде {VESSEL_SLOTS}.")
        } else {
            "По объёму влезает и в малый сосуд.".into()
        };
        format!("Кусков: {pieces}, меньше не выйдет. {place}")
    }
}

fn name(metal: Option<&Metal>) -> &str {
    metal.map_or("", |metal| &metal.name)
}

fn sources(metal: Option<&Metal>) -> Vec<slint::SharedString> {
    let ores = metal.map_or(&[][..], |metal| &metal.ores);
    std::iter::once("Чистый металл".into())
        .chain(ores.iter().map(|ore| ore.name.as_str().into()))
        .collect()
}

pub fn start(window: &MainWindow, catalog: Rc<Catalog>) {
    let state = window.global::<AlloyState>();
    let metals = || catalog.alloys.iter().map(|alloy| catalog.metal(&alloy.metal));
    state.set_alloys(model(metals().map(|metal| name(metal).into())));
    state.set_alloy_colors(model(metals().map(color)));
    let page = Rc::new(RefCell::new(Page::new(catalog)));
    page.borrow().show(&state);

    let weak = window.as_weak();
    let update = Rc::new(move |change: &dyn Fn(&mut Page)| {
        change(&mut page.borrow_mut());
        if let Some(window) = weak.upgrade() {
            page.borrow().show(&window.global::<AlloyState>());
        }
    });

    let on = Rc::clone(&update);
    state.on_choose(move |alloy| on(&|page| page.choose(index(alloy))));
    let on = Rc::clone(&update);
    state.on_set_need(move |need| {
        on(&|page| {
            page.need = need.unsigned_abs().clamp(1, CRUCIBLE);
            page.refit();
        });
    });
    let on = Rc::clone(&update);
    state.on_set_source(move |part, source| {
        on(&|page| page.set_source(index(part), index(source)));
    });
    let on = Rc::clone(&update);
    state.on_toggle_form(move |part, form| {
        on(&|page| page.toggle_form(index(part), index(form)));
    });
    state.on_set_share(move |part, share| update(&|page| page.set_share(index(part), share)));
}
