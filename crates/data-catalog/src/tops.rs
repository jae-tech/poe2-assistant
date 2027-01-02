//! How the numbers printed on a weapon or an armour compare with what its kind
//! can reach. They already contain the base, its quality and the local
//! modifiers, so they say more than any of these alone.

use domain::{Item, ItemClass};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

/// What a good base with the best common modifiers shows. Zero where the kind
/// has no such bases.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Top {
    physical_dps: f64,
    elemental_dps: f64,
    armour: f64,
    evasion: f64,
    energy_shield: f64,
}

/// Made by `data/make-tops.mjs`.
#[derive(Deserialize)]
struct File {
    kinds: HashMap<ItemClass, Top>,
}

/// A number on the item and its share of what the kind can reach.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Printed {
    pub value: f64,
    pub share: f64,
}

fn printed(value: f64, top: f64) -> Option<Printed> {
    (value > 0.0 && top > 0.0).then(|| Printed {
        value,
        share: value / top,
    })
}

fn top(class: ItemClass) -> Option<&'static Top> {
    static TOPS: OnceLock<File> = OnceLock::new();
    let file = TOPS.get_or_init(|| {
        serde_json::from_str(include_str!("../data/tops.json")).expect("embedded tops are valid")
    });
    file.kinds.get(&class)
}

/// `None` for what does not show its damage, and for casters' weapons.
pub fn physical_dps(item: &Item) -> Option<Printed> {
    let top = top(item.class)?;
    printed(item.properties.physical_dps()?, top.physical_dps)
}

pub fn elemental_dps(item: &Item) -> Option<Printed> {
    let top = top(item.class)?;
    printed(item.properties.elemental_dps()?, top.elemental_dps)
}

/// Armour, evasion and energy shield, in this order, as far as they are shown.
/// A base for two attributes has about half of each, so the shares add up.
pub fn defences(item: &Item) -> Vec<(&'static str, Printed)> {
    let Some(top) = top(item.class) else {
        return Vec::new();
    };
    let p = &item.properties;
    [
        ("방어도", p.armour, top.armour),
        ("회피", p.evasion, top.evasion),
        ("에너지 보호막", p.energy_shield, top.energy_shield),
    ]
    .into_iter()
    .filter_map(|(name, value, top)| Some((name, printed(value?, top)?)))
    .collect()
}

/// How good the item's own numbers are, from 0 to 1. `None` where it has none,
/// such as jewellery.
pub fn performance(item: &Item) -> Option<f64> {
    let damage = [physical_dps(item), elemental_dps(item)];
    let shares = damage.into_iter().flatten().map(|p| p.share);
    let shares = shares.chain(defences(item).into_iter().map(|(_, p)| p.share));
    shares.reduce(|a, b| a + b).map(|sum| sum.min(1.0))
}
