-- Códigos de recuperación de contraseña (de un solo uso), para no depender de un administrador ni
-- de un servidor de correo. Solo se guarda el SHA-256 de cada código.
CREATE TABLE IF NOT EXISTS user_recovery_codes (
    code_hash TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    used_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_recovery_codes_user ON user_recovery_codes(user_id);
