CREATE TABLE profiles (
    id INTEGER PRIMARY KEY,
    data TEXT NOT NULL,              -- domain::Profile as JSON
    updated_at INTEGER NOT NULL
);

-- Items are kept as copied text and parsed again on load, so a better parser
-- also improves what is already stored.
CREATE TABLE equipment_slots (
    profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    slot TEXT NOT NULL,
    raw TEXT NOT NULL,
    PRIMARY KEY (profile_id, slot)
);

CREATE TABLE saved_items (
    id INTEGER PRIMARY KEY,
    item_key TEXT NOT NULL UNIQUE,
    raw TEXT NOT NULL,
    saved_at INTEGER NOT NULL
);

CREATE TABLE market_observations (
    id INTEGER PRIMARY KEY,
    item_key TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('asking', 'sold')),
    amount REAL NOT NULL CHECK (amount > 0),
    currency TEXT NOT NULL,
    league TEXT NOT NULL,
    observed_at INTEGER NOT NULL
);
CREATE INDEX market_observations_item ON market_observations (item_key);

CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL              -- JSON
);
