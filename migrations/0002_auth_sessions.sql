-- Migration number: 0002
-- Authentication: server-side sessions, login throttling, account disabling.

-- Sessions are opaque random tokens kept in an HttpOnly cookie.
-- Only the SHA-256 hash of the token is stored, so a leaked database
-- cannot be used to impersonate anyone.
CREATE TABLE sessions (
    token_hash TEXT    PRIMARY KEY,                -- hex SHA-256 of the cookie value
    user_id    INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created_at TEXT    NOT NULL DEFAULT (datetime('now')),
    expires_at TEXT    NOT NULL
) WITHOUT ROWID;

CREATE INDEX idx_sessions_user    ON sessions (user_id);   -- revoke all sessions of a user
CREATE INDEX idx_sessions_expires ON sessions (expires_at); -- purge expired sessions

-- Failed sign-ins, used to lock a username out for a while after repeated
-- failures. Rows older than the lockout window are purged opportunistically.
CREATE TABLE login_failures (
    id         INTEGER PRIMARY KEY,
    username   TEXT NOT NULL COLLATE NOCASE,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX idx_login_failures_user ON login_failures (username, created_at);

-- Administrators can disable an account without deleting it (orders keep
-- pointing at the user). Disabled users cannot sign in and lose their sessions.
ALTER TABLE users ADD COLUMN is_active INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1));
