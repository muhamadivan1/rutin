-- Habit milik pengguna.
-- schedule_days: bitmask hari (Sen=1, Sel=2, Rab=4, Kam=8, Jum=16, Sab=32, Min=64).
-- Setiap hari = 127. Lihat src/domain/schedule.rs.
CREATE TABLE habits (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id       INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name          TEXT    NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
    description   TEXT             CHECK (description IS NULL OR length(description) <= 500),
    icon          TEXT    NOT NULL,
    color         TEXT    NOT NULL,
    schedule_days INTEGER NOT NULL CHECK (schedule_days BETWEEN 1 AND 127),
    created_at    TEXT    NOT NULL,
    updated_at    TEXT    NOT NULL
);

CREATE INDEX idx_habits_user_id ON habits (user_id);
