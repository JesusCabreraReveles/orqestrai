-- ==============================================================================
-- Migración 20261113000004: FinOps Multidimensional, Git Broker & Idempotencia
-- ==============================================================================

-- 1. Tabla de credenciales de repositorio cifradas en reposo
CREATE TABLE IF NOT EXISTS repo_credentials (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    provider TEXT NOT NULL DEFAULT 'github', -- 'github' (git local no requiere credencial)
    instance_url TEXT NOT NULL DEFAULT 'https://api.github.com',
    encrypted_token BLOB NOT NULL,
    nonce BLOB NOT NULL,
    repo_owner TEXT NOT NULL,
    repo_name TEXT NOT NULL,
    default_base_branch TEXT NOT NULL DEFAULT 'main',
    is_active BOOLEAN NOT NULL DEFAULT 1,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_repo_credentials_project ON repo_credentials(project_id);

-- 2. Tabla de intenciones de PR remoto con log de idempotencia durable
CREATE TABLE IF NOT EXISTS remote_pr_intents (
    id TEXT PRIMARY KEY,
    idempotency_key TEXT NOT NULL UNIQUE,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
    provider TEXT NOT NULL DEFAULT 'github',
    repo_owner TEXT NOT NULL,
    repo_name TEXT NOT NULL,
    head_branch TEXT NOT NULL,
    base_branch TEXT NOT NULL DEFAULT 'main',
    head_sha TEXT NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    is_draft BOOLEAN NOT NULL DEFAULT 1,
    status TEXT NOT NULL DEFAULT 'planned', -- 'planned' | 'executing' | 'succeeded' | 'failed' | 'rejected_secret'
    pr_number INTEGER,
    html_url TEXT,
    checks_status TEXT DEFAULT 'pending', -- 'pending' | 'success' | 'failure' | 'neutral'
    checks_summary TEXT,
    retry_count INTEGER DEFAULT 0,
    last_error TEXT,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_remote_pr_story ON remote_pr_intents(story_id);
CREATE INDEX IF NOT EXISTS idx_remote_pr_status ON remote_pr_intents(status);

-- 3. Tabla de experimentos / benchmark A/B de Memoria Arquitectónica
CREATE TABLE IF NOT EXISTS memory_benchmark_runs (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    story_title TEXT NOT NULL,
    mode TEXT NOT NULL, -- 'with_memory' | 'without_memory'
    duration_ms INTEGER NOT NULL,
    prompt_tokens INTEGER NOT NULL,
    completion_tokens INTEGER NOT NULL,
    total_tokens INTEGER NOT NULL,
    cost_usd REAL NOT NULL,
    pass_rate REAL NOT NULL,
    adr_violations INTEGER NOT NULL DEFAULT 0,
    egm_score INTEGER NOT NULL,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_benchmark_project ON memory_benchmark_runs(project_id);

-- 4. Ampliación de columnas en token_metrics para FinOps multidimensional
ALTER TABLE token_metrics ADD COLUMN attempt INTEGER DEFAULT 1;
ALTER TABLE token_metrics ADD COLUMN outcome TEXT DEFAULT 'accepted';
ALTER TABLE token_metrics ADD COLUMN provider TEXT DEFAULT 'anthropic';
ALTER TABLE token_metrics ADD COLUMN model TEXT DEFAULT 'claude-3-5-sonnet';
