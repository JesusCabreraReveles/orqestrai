-- Migration: 20261112000001_initial_schema.sql
-- Description: Schema inicial de OrqestrAI (Proyectos, Sprints, Agentes, Historias, Tareas, Decisiones, FinOps)

-- 1. Proyectos
CREATE TABLE IF NOT EXISTS projects (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    slug TEXT UNIQUE NOT NULL,
    description TEXT,
    methodology TEXT DEFAULT 'scrum',
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- 2. Sprints
CREATE TABLE IF NOT EXISTS sprints (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'planned', -- 'planned' | 'active' | 'completed' | 'cancelled'
    goal TEXT,
    capacity_sp INTEGER DEFAULT 0,
    committed_sp INTEGER DEFAULT 0,
    velocity_sp INTEGER DEFAULT 0,
    estimated_tokens INTEGER DEFAULT 0,
    max_tokens_budget INTEGER DEFAULT 0,
    estimated_cost_usd REAL DEFAULT 0.0,
    start_date DATE,
    end_date DATE,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- 3. Agentes
CREATE TABLE IF NOT EXISTS agents (
    id TEXT PRIMARY KEY,
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    name TEXT NOT NULL,
    role TEXT NOT NULL,                -- 'scrum_master' | 'architect' | 'tech_lead' | 'developer' | 'qa' | 'po_proxy'
    provider TEXT NOT NULL,            -- 'anthropic' | 'openai' | 'google' | 'local'
    model_name TEXT NOT NULL,          -- e.g. 'claude-3.5-sonnet', 'gpt-4o', 'gemini-1.5-pro'
    status TEXT NOT NULL DEFAULT 'active', -- 'active' | 'working' | 'paused' | 'offline' | 'blocked'
    current_task_id TEXT,
    system_prompt TEXT,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- 4. Historias de Usuario (Backlog & Sprint Items)
CREATE TABLE IF NOT EXISTS stories (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    sprint_id TEXT REFERENCES sprints(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    description TEXT,
    acceptance_criteria TEXT,
    status TEXT NOT NULL DEFAULT 'backlog', -- 'backlog' | 'ready' | 'in_progress' | 'review' | 'qa' | 'done'
    story_points INTEGER DEFAULT 0,
    estimated_tokens INTEGER DEFAULT 0,
    consumed_tokens INTEGER DEFAULT 0,
    estimated_cost_usd REAL DEFAULT 0.0,
    consumed_cost_usd REAL DEFAULT 0.0,
    assigned_agent_id TEXT REFERENCES agents(id) ON DELETE SET NULL,
    tags TEXT,
    is_blocked BOOLEAN DEFAULT 0,
    block_reason TEXT,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- 5. Tareas Técnicas
CREATE TABLE IF NOT EXISTS tasks (
    id TEXT PRIMARY KEY,
    story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'todo', -- 'todo' | 'doing' | 'done'
    assigned_agent_id TEXT REFERENCES agents(id) ON DELETE SET NULL,
    consumed_tokens INTEGER DEFAULT 0,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- 6. Gobernanza de Decisiones & ADRs
CREATE TABLE IF NOT EXISTS decisions (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    story_id TEXT REFERENCES stories(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    category TEXT NOT NULL,            -- 'adr' | 'ux_decision' | 'local_trace' | 'po_feedback'
    status TEXT NOT NULL DEFAULT 'accepted',
    context TEXT NOT NULL,
    decision TEXT NOT NULL,
    consequences TEXT,
    author_type TEXT NOT NULL,         -- 'agent' | 'human_po'
    author_id TEXT NOT NULL,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- 7. Registro de Tokens (FinOps)
CREATE TABLE IF NOT EXISTS token_metrics (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    sprint_id TEXT REFERENCES sprints(id) ON DELETE SET NULL,
    story_id TEXT REFERENCES stories(id) ON DELETE SET NULL,
    agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    prompt_tokens INTEGER NOT NULL,
    completion_tokens INTEGER NOT NULL,
    cached_tokens INTEGER DEFAULT 0,
    total_tokens INTEGER NOT NULL,
    cost_usd REAL NOT NULL,
    phase TEXT NOT NULL,
    timestamp TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- 8. Tarifas de Modelos
CREATE TABLE IF NOT EXISTS model_pricing (
    id TEXT PRIMARY KEY,
    provider TEXT NOT NULL,
    model_name TEXT NOT NULL,
    prompt_cost_per_1m REAL NOT NULL,
    completion_cost_per_1m REAL NOT NULL,
    cached_cost_per_1m REAL DEFAULT 0.0,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(provider, model_name)
);

-- Índices de Rendimiento
CREATE INDEX IF NOT EXISTS idx_stories_sprint_status ON stories(sprint_id, status);
CREATE INDEX IF NOT EXISTS idx_stories_project ON stories(project_id);
CREATE INDEX IF NOT EXISTS idx_sprints_project ON sprints(project_id);
CREATE INDEX IF NOT EXISTS idx_tasks_story ON tasks(story_id);
CREATE INDEX IF NOT EXISTS idx_token_metrics_sprint_agent ON token_metrics(sprint_id, agent_id);
CREATE INDEX IF NOT EXISTS idx_decisions_project ON decisions(project_id, category);
