//! Connects the calculations to the window.

mod alloy;
mod forge;

use std::rc::Rc;

use anyhow::Context;
use slint::{Color, Model, ModelRc, VecModel};
use tfg_calc::catalog::{Catalog, Metal};

use crate::MainWindow;

pub fn start(window: &MainWindow) -> anyhow::Result<()> {
    let catalog = Rc::new(Catalog::load().context("built-in data is broken")?);
    alloy::start(window, Rc::clone(&catalog));
    forge::start(window, catalog);
    Ok(())
}

fn model<T: Clone + 'static>(items: impl IntoIterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from_iter(items))
}

/// Changes the shown rows in place. A new model would recreate the controls, and they would
/// lose focus and the drag in progress.
fn refresh<T: Clone + 'static>(shown: ModelRc<T>, items: Vec<T>) -> ModelRc<T> {
    if shown.row_count() != items.len() {
        return model(items);
    }
    for (row, item) in items.into_iter().enumerate() {
        shown.set_row_data(row, item);
    }
    shown
}

fn color(metal: Option<&Metal>) -> Color {
    metal
        .and_then(|metal| u32::from_str_radix(metal.color.trim_start_matches('#'), 16).ok())
        .map_or(Color::default(), |rgb| Color::from_argb_encoded(0xff00_0000 | rgb))
}

fn index(value: i32) -> usize {
    usize::try_from(value).unwrap_or_default()
}

fn int(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}
