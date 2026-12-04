-- Token untuk REST API (header `Authorization: Bearer rutin_...`).
-- Token asli hanya ditampilkan sekali saat dibuat; yang disimpan hanya
-- hash SHA-256-nya, jadi kebocoran database tidak membocorkan token.
-- prefix: beberapa karakter awal token, untuk membantu pengguna mengenali token.
CREATE TABLE api_tokens (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id      INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name         TEXT    NOT NULL CHECK (length(name) BETWEEN 1 AND 50),
    token_hash   TEXT    NOT NULL UNIQUE,
    prefix       TEXT    NOT NULL,
    created_at   TEXT    NOT NULL,
    last_used_at TEXT
);

CREATE INDEX idx_api_tokens_user_id ON api_tokens (user_id);
