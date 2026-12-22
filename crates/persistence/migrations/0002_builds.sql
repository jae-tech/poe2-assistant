-- The build file a character follows. Kept as imported, and read again on load.
CREATE TABLE builds (
    profile_id INTEGER PRIMARY KEY REFERENCES profiles(id) ON DELETE CASCADE,
    data TEXT NOT NULL,              -- the .build file
    guides TEXT NOT NULL             -- Vec<build_file::SlotGuide> as JSON, with the player's corrections
);
