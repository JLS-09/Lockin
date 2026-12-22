-- Points for studying (phase 6 step 1): 1 point per minute, but only for
-- minutes in which the daemon was really awake.

-- How long the daemon on this computer has watched each session. Without it, a
-- suspended laptop or a killed daemon would earn points for the time it missed.
-- Kept on this computer only and not synced, like `setting`.
CREATE TABLE session_watch (
    session_id      TEXT PRIMARY KEY,
    watched_seconds INTEGER NOT NULL DEFAULT 0,  -- study time that earns points
    worked_seconds  INTEGER NOT NULL,            -- the session's study time at the last look
    seen_at         TEXT NOT NULL                -- when that look was, RFC 3339 in UTC
);

-- The lines of the ledger that count. A session can have more than one 'study'
-- line, because every computer that ran it writes its own: only the highest
-- counts. A session stopped with the emergency button earns nothing.
CREATE VIEW points_counted AS
SELECT line.rowid AS line_order, line.id, line.at, line.points, line.reason, line.session_id
FROM points_ledger line
WHERE line.deleted = 0
  AND NOT (line.reason = 'study' AND EXISTS (
        SELECT 1 FROM points_ledger other
        WHERE other.session_id = line.session_id
          AND other.deleted = 0
          AND other.id != line.id
          AND (other.reason = 'emergency'
               OR (other.reason = 'study'
                   AND (other.points > line.points
                        OR (other.points = line.points AND other.id < line.id))))
      ));
