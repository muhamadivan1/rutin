-- Satu baris = satu habit diselesaikan pada satu tanggal.
-- checked_on: tanggal lokal Asia/Jakarta dalam format YYYY-MM-DD.
-- Membatalkan check-in = menghapus barisnya.
-- UNIQUE mencegah check-in ganda dan sekaligus menjadi index untuk habit_id.
CREATE TABLE checkins (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    habit_id   INTEGER NOT NULL REFERENCES habits (id) ON DELETE CASCADE,
    checked_on TEXT    NOT NULL,
    created_at TEXT    NOT NULL,
    UNIQUE (habit_id, checked_on)
);
