-- Migración 00006: Refinement Studio & Colaboración Multi-Agente
-- Especificación Técnica Agent Studio v1.0 (Sección 8: Refinement Studio)

-- 1. Sesiones de Refinamiento Colaborativo
CREATE TABLE IF NOT EXISTS refinement_sessions (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    goal TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL CHECK (status IN ('active', 'paused', 'completed')) DEFAULT 'active',
    cost_budget_usd REAL NOT NULL DEFAULT 0.50,
    consumed_cost_usd REAL NOT NULL DEFAULT 0.0,
    max_agent_turns_per_round INTEGER NOT NULL DEFAULT 3,
    invitation_policy TEXT NOT NULL CHECK (invitation_policy IN ('po_approval', 'open')) DEFAULT 'po_approval',
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_refinement_sessions_project ON refinement_sessions(project_id);
CREATE INDEX IF NOT EXISTS idx_refinement_sessions_status ON refinement_sessions(status);

-- 2. Participantes de la Sesión (Agentes registrados con versión congelada)
CREATE TABLE IF NOT EXISTS refinement_participants (
    session_id TEXT NOT NULL REFERENCES refinement_sessions(id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    revision_id TEXT REFERENCES agent_revisions(revision_id),
    role_alias TEXT NOT NULL, -- 'Scrum Master', 'Architect', 'Tech Lead', 'Specialist'
    joined_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (session_id, agent_id)
);

CREATE INDEX IF NOT EXISTS idx_refinement_participants_session ON refinement_participants(session_id);

-- 3. Mensajes e Intervenciones en la Sesión (Trazabilidad y FinOps)
CREATE TABLE IF NOT EXISTS refinement_messages (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES refinement_sessions(id) ON DELETE CASCADE,
    sender_id TEXT NOT NULL, -- agent_id, user_id, or 'coordinator'
    sender_type TEXT NOT NULL CHECK (sender_type IN ('human', 'agent', 'coordinator')),
    content TEXT NOT NULL,
    mentions_json TEXT NOT NULL DEFAULT '[]',
    token_count INTEGER NOT NULL DEFAULT 0,
    cost_usd REAL NOT NULL DEFAULT 0.0,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_refinement_messages_session_time ON refinement_messages(session_id, created_at);

-- 4. Borradores de Historias de Usuario (Story Drafts con Gate PO)
CREATE TABLE IF NOT EXISTS refinement_story_drafts (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES refinement_sessions(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    acceptance_criteria TEXT NOT NULL DEFAULT '',
    suggested_story_points INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL CHECK (status IN ('draft', 'approved', 'rejected')) DEFAULT 'draft',
    created_by_agent_id TEXT REFERENCES agents(id) ON DELETE SET NULL,
    approved_story_id TEXT REFERENCES stories(id) ON DELETE SET NULL,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_refinement_drafts_session_status ON refinement_story_drafts(session_id, status);
