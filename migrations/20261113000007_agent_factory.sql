-- Migración 00007: Agent Studio — Agent Factory Conversacional
-- Especificación Técnica Agent Studio v1.0 (Sección 4: Agent Factory)

-- 1. Sesiones de Asistente Conversacional para Creación de Especialistas
CREATE TABLE IF NOT EXISTS agent_factory_sessions (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    initial_prompt TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('in_dialogue', 'synthesized', 'materialized', 'abandoned')) DEFAULT 'in_dialogue',
    inferred_data_json TEXT NOT NULL DEFAULT '{}',
    materialized_agent_id TEXT REFERENCES agents(id) ON DELETE SET NULL,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_agent_factory_sessions_proj ON agent_factory_sessions(project_id);
CREATE INDEX IF NOT EXISTS idx_agent_factory_sessions_status ON agent_factory_sessions(status);

-- 2. Mensajes del Diálogo Guiado (Intervenciones del usuario y preguntas relevantes de la Factory)
CREATE TABLE IF NOT EXISTS agent_factory_messages (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES agent_factory_sessions(id) ON DELETE CASCADE,
    sender_type TEXT NOT NULL CHECK (sender_type IN ('user', 'assistant')),
    content TEXT NOT NULL,
    questions_json TEXT NOT NULL DEFAULT '[]',
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_agent_factory_messages_session ON agent_factory_messages(session_id, created_at);
