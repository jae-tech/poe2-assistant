use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What an item that nobody wears is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GoodsKind {
    Currency,
    Omen,
    /// Runes, soul cores and whatever else goes into a socket.
    Augment,
    SkillGem,
    SupportGem,
    UncutSkillGem,
    UncutSupportGem,
    UncutSpiritGem,
    Waystone,
    Tablet,
    MapFragment,
    PinnacleKey,
    VaultKey,
    Breachstone,
    Logbook,
    /// Opens a trial of ascendancy.
    TrialKey,
    /// Worn by the relic altar of the Trial of the Sekhemas.
    Relic,
    Quest,
    Wombgift,
    Incubator,
    DivinationCard,
    /// Becomes something else once there are enough of them.
    Piece,
    /// A class this version does not know.
    Unknown,
}

impl GoodsKind {
    pub fn is_gem(self) -> bool {
        matches!(
            self,
            Self::SkillGem
                | Self::SupportGem
                | Self::UncutSkillGem
                | Self::UncutSupportGem
                | Self::UncutSpiritGem
        )
    }
}

/// A `label: value` line that no other field holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Detail {
    pub label: String,
    pub value: String,
}
