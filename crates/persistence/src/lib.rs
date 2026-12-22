//! Everything the app remembers, in one SQLite file on this PC.

use domain::{EquipSlot, Profile};
use market::{PriceKind, PriceObservation};
use serde::{Serialize, de::DeserializeOwned};
use sqlx::Row;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("저장소 오류: {0}")]
    Database(#[from] sqlx::Error),
    #[error("저장소를 준비하지 못했습니다: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("저장된 값을 읽지 못했습니다: {0}")]
    Json(#[from] serde_json::Error),
}

type Result<T> = std::result::Result<T, StoreError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedItem {
    pub id: i64,
    pub raw: String,
    pub saved_at: i64,
}

#[derive(Clone)]
pub struct Store {
    pool: SqlitePool,
}

const ACTIVE_PROFILE: &str = "activeProfile";

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

impl Store {
    pub async fn open(path: &Path) -> Result<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true);
        Self::connect(SqlitePoolOptions::new().max_connections(4), options).await
    }

    /// For tests. One connection, because each one is its own database.
    pub async fn in_memory() -> Result<Self> {
        let options = SqliteConnectOptions::new()
            .in_memory(true)
            .foreign_keys(true);
        Self::connect(SqlitePoolOptions::new().max_connections(1), options).await
    }

    async fn connect(pool: SqlitePoolOptions, options: SqliteConnectOptions) -> Result<Self> {
        let pool = pool.connect_with(options).await?;
        sqlx::migrate!().run(&pool).await?;
        Ok(Self { pool })
    }

    /// Stores a new profile when its id is 0. Returns it with its id.
    pub async fn save_profile(&self, mut profile: Profile) -> Result<Profile> {
        if profile.id == 0 {
            profile.id = sqlx::query("INSERT INTO profiles (data, updated_at) VALUES ('', 0)")
                .execute(&self.pool)
                .await?
                .last_insert_rowid();
        }
        sqlx::query("UPDATE profiles SET data = ?, updated_at = ? WHERE id = ?")
            .bind(serde_json::to_string(&profile)?)
            .bind(now())
            .bind(profile.id)
            .execute(&self.pool)
            .await?;
        Ok(profile)
    }

    pub async fn profiles(&self) -> Result<Vec<Profile>> {
        let rows = sqlx::query("SELECT id, data FROM profiles ORDER BY id")
            .fetch_all(&self.pool)
            .await?;
        rows.iter()
            .map(|r| {
                let mut p: Profile = serde_json::from_str(r.get("data"))?;
                p.id = r.get("id");
                Ok(p)
            })
            .collect()
    }

    pub async fn delete_profile(&self, id: i64) -> Result<()> {
        sqlx::query("DELETE FROM profiles WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn set_active_profile(&self, id: i64) -> Result<()> {
        self.set_setting(ACTIVE_PROFILE, &id).await
    }

    /// The chosen profile, or the first one when the choice is gone.
    pub async fn active_profile(&self) -> Result<Option<Profile>> {
        let chosen: Option<i64> = self.setting(ACTIVE_PROFILE).await?;
        let all = self.profiles().await?;
        let index = all.iter().position(|p| Some(p.id) == chosen).unwrap_or(0);
        Ok(all.into_iter().nth(index))
    }

    /// Puts an item into a slot, or empties it with `None`. Returns the text
    /// that was there, so that the change can be undone.
    pub async fn set_equipment(
        &self,
        profile: i64,
        slot: EquipSlot,
        raw: Option<&str>,
    ) -> Result<Option<String>> {
        let mut tx = self.pool.begin().await?;
        let previous = sqlx::query_scalar(
            "DELETE FROM equipment_slots WHERE profile_id = ? AND slot = ? RETURNING raw",
        )
        .bind(profile)
        .bind(slot.key())
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(raw) = raw {
            sqlx::query("INSERT INTO equipment_slots (profile_id, slot, raw) VALUES (?, ?, ?)")
                .bind(profile)
                .bind(slot.key())
                .bind(raw)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(previous)
    }

    pub async fn equipment(&self, profile: i64) -> Result<Vec<(EquipSlot, String)>> {
        let rows = sqlx::query("SELECT slot, raw FROM equipment_slots WHERE profile_id = ?")
            .bind(profile)
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .iter()
            .filter_map(|r| Some((EquipSlot::from_key(r.get("slot"))?, r.get("raw"))))
            .collect())
    }

    /// The build file of a profile and its slot guides.
    pub async fn build<T: DeserializeOwned>(&self, profile: i64) -> Result<Option<(String, T)>> {
        let row = sqlx::query("SELECT data, guides FROM builds WHERE profile_id = ?")
            .bind(profile)
            .fetch_optional(&self.pool)
            .await?;
        row.map(|r| Ok((r.get("data"), serde_json::from_str(r.get("guides"))?)))
            .transpose()
    }

    pub async fn set_build<T: Serialize>(
        &self,
        profile: i64,
        data: &str,
        guides: &T,
    ) -> Result<()> {
        sqlx::query("INSERT OR REPLACE INTO builds (profile_id, data, guides) VALUES (?, ?, ?)")
            .bind(profile)
            .bind(data)
            .bind(serde_json::to_string(guides)?)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn delete_build(&self, profile: i64) -> Result<()> {
        sqlx::query("DELETE FROM builds WHERE profile_id = ?")
            .bind(profile)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Saving the same item again only refreshes its time.
    pub async fn save_item(&self, key: &str, raw: &str) -> Result<()> {
        sqlx::query(
            "INSERT INTO saved_items (item_key, raw, saved_at) VALUES (?, ?, ?)
             ON CONFLICT (item_key) DO UPDATE SET raw = excluded.raw, saved_at = excluded.saved_at",
        )
        .bind(key)
        .bind(raw)
        .bind(now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn saved_items(&self) -> Result<Vec<SavedItem>> {
        let rows = sqlx::query(
            "SELECT id, raw, saved_at FROM saved_items ORDER BY saved_at DESC, id DESC",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .iter()
            .map(|r| SavedItem {
                id: r.get("id"),
                raw: r.get("raw"),
                saved_at: r.get("saved_at"),
            })
            .collect())
    }

    pub async fn delete_item(&self, id: i64) -> Result<()> {
        sqlx::query("DELETE FROM saved_items WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// The observation's own id and time are ignored; the store sets both.
    pub async fn add_price(&self, o: &PriceObservation) -> Result<()> {
        sqlx::query(
            "INSERT INTO market_observations (item_key, kind, amount, currency, league, observed_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(&o.item_key)
        .bind(match o.kind {
            PriceKind::Asking => "asking",
            PriceKind::Sold => "sold",
        })
        .bind(o.amount)
        .bind(&o.currency)
        .bind(&o.league)
        .bind(now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn prices(&self, item_key: &str) -> Result<Vec<PriceObservation>> {
        let rows = sqlx::query("SELECT * FROM market_observations WHERE item_key = ? ORDER BY observed_at DESC, id DESC")
            .bind(item_key)
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .iter()
            .map(|r| PriceObservation {
                id: r.get("id"),
                item_key: r.get("item_key"),
                kind: if r.get::<&str, _>("kind") == "sold" {
                    PriceKind::Sold
                } else {
                    PriceKind::Asking
                },
                amount: r.get("amount"),
                currency: r.get("currency"),
                league: r.get("league"),
                observed_at: r.get("observed_at"),
            })
            .collect())
    }

    pub async fn delete_price(&self, id: i64) -> Result<()> {
        sqlx::query("DELETE FROM market_observations WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn setting<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        row.map(|r| Ok(serde_json::from_str(r.get("value"))?))
            .transpose()
    }

    pub async fn set_setting<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        sqlx::query("INSERT OR REPLACE INTO settings (key, value) VALUES (?, ?)")
            .bind(key)
            .bind(serde_json::to_string(value)?)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Characters, equipment, saved items and prices. Settings stay.
    pub async fn delete_records(&self) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        for table in ["profiles", "saved_items", "market_observations"] {
            sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {table}")))
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}
