-- The shop (phase 6 step 3). What's for sale is in shop.json, not in the
-- database: only what you own is yours to keep and sync.
CREATE TABLE owned_item (
    id          TEXT PRIMARY KEY,            -- stable_id("owned", item_id)
    item_id     TEXT NOT NULL,               -- the id in shop.json, e.g. 'space'
    bought_at   TEXT NOT NULL,               -- or unlocked at; RFC 3339 in UTC
    active      INTEGER NOT NULL DEFAULT 0,  -- in use now: one per kind (one theme)
    updated_at  TEXT NOT NULL,
    deleted     INTEGER NOT NULL DEFAULT 0
);
