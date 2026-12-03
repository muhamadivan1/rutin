-- Pengguna aplikasi.
-- COLLATE NOCASE: "Ivan@Mail.com" dan "ivan@mail.com" dianggap email yang sama.
CREATE TABLE users (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    email         TEXT    NOT NULL UNIQUE COLLATE NOCASE,
    display_name  TEXT    NOT NULL,
    password_hash TEXT    NOT NULL,
    created_at    TEXT    NOT NULL
);
