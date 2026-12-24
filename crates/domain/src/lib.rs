//! Shared types. No parsing, scoring, storage or network code lives here.

mod goods;
mod item;
mod profile;

pub use goods::*;
pub use item::*;
pub use profile::*;

/// A line of text read from the screen, and where it was in pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenLine {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// One physical weapon hit range times attacks per second.
///
/// The printed weapon numbers already contain its local modifiers, so they
/// must never be added again on top of this.
pub fn dps(min: f64, max: f64, attacks_per_second: f64) -> f64 {
    (min + max) / 2.0 * attacks_per_second
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dps_is_the_average_hit_times_attack_rate() {
        assert_eq!(dps(23.0, 80.0, 2.0), 103.0);
    }

    #[test]
    fn weapon_dps_adds_every_damage_type() {
        let p = Properties {
            physical: Some(DamageRange {
                min: 10.0,
                max: 20.0,
            }),
            elemental: vec![DamageRange { min: 1.0, max: 9.0 }],
            attacks_per_second: Some(2.0),
            ..Default::default()
        };
        assert_eq!(p.weapon_dps(), Some(40.0));
    }

    #[test]
    fn weapon_dps_needs_an_attack_rate() {
        let p = Properties {
            physical: Some(DamageRange {
                min: 10.0,
                max: 20.0,
            }),
            ..Default::default()
        };
        assert_eq!(p.weapon_dps(), None);
    }

    #[test]
    fn a_two_handed_weapon_goes_in_the_main_hand_only() {
        assert_eq!(ItemClass::TwoHandMace.slots(), &[EquipSlot::MainHand]);
        assert!(ItemClass::TwoHandMace.is_two_handed());
        assert!(!ItemClass::OneHandMace.is_two_handed());
    }

    #[test]
    fn only_a_bow_leaves_the_off_hand_free_among_two_handed_weapons() {
        assert!(ItemClass::TwoHandMace.fills_off_hand());
        assert!(!ItemClass::Bow.fills_off_hand());
        assert!(!ItemClass::OneHandMace.fills_off_hand());
    }

    #[test]
    fn a_ring_fits_both_ring_slots() {
        assert_eq!(
            ItemClass::Ring.slots(),
            &[EquipSlot::RingLeft, EquipSlot::RingRight]
        );
    }
}
