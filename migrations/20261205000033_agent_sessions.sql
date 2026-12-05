-- Sesiones de CLI de agente por turno de tarea. Si el hub se detiene a mitad de un turno, la sesión
-- queda 'interrupted' y el siguiente turno de la misma tarea la reanuda (`claude --resume <id>`)
-- en vez de empezar de cero.
CREATE TABLE IF NOT EXISTS agent_sessions (
    id TEXT PRIMARY KEY,                  -- id de sesión del CLI (UUID)
    story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
    task_id TEXT NOT NULL,
    agent_id TEXT NOT NULL,
    cli TEXT NOT NULL,                    -- 'claude'
    working_dir TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'running', -- running | completed | failed | interrupted | resumed | abandoned
    owner_pid INTEGER NOT NULL,           -- proceso de OrqestrAI que lanzó el turno
    resume_count INTEGER NOT NULL DEFAULT 0,
    exit_code INTEGER,
    started_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    ended_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_agent_sessions_task ON agent_sessions(story_id, task_id, status);
