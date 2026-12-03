-- OAI-S1531: Contexto maestro importado desde agentes externos hacia un agente/rol
CREATE TABLE IF NOT EXISTS agent_context_imports (
    id TEXT PRIMARY KEY,
    project_id TEXT,
    agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    source_label TEXT,
    content_md TEXT NOT NULL,
    char_count INTEGER NOT NULL DEFAULT 0,
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_agent_context_imports_agent ON agent_context_imports(agent_id, is_active);
