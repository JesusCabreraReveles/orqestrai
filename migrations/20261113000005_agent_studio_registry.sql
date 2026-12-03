-- Migración 00005: OrqestrAI Agent Studio Registry Versionado & Concurrencia ETag
-- Cumple con la especificación técnica de Agent Studio v1.0 (Noviembre 2026)

-- 1. Enriquecer tabla agents existente con identidad persistente global y puntero de revisión activa
ALTER TABLE agents ADD COLUMN owner_id TEXT DEFAULT 'user-owner';
ALTER TABLE agents ADD COLUMN slug TEXT;
ALTER TABLE agents ADD COLUMN current_revision_id TEXT;

UPDATE agents SET slug = id WHERE slug IS NULL;

-- 2. Revisiones publicadas inmutables
CREATE TABLE IF NOT EXISTS agent_revisions (
    revision_id TEXT PRIMARY KEY,
    agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('DRAFT', 'VALIDATED', 'PENDING_APPROVAL', 'PUBLISHED', 'SUPERSEDED', 'REJECTED')),
    manifest_json TEXT NOT NULL,
    instructions_markdown TEXT NOT NULL DEFAULT '',
    instructions_sha256 TEXT NOT NULL,
    content_sha256 TEXT NOT NULL,
    created_by TEXT NOT NULL,
    published_at TIMESTAMP,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(agent_id, version)
);

CREATE INDEX IF NOT EXISTS idx_agent_revisions_agent_v ON agent_revisions(agent_id, version);

-- 3. Borradores de edición con concurrencia optimista (ETag)
CREATE TABLE IF NOT EXISTS agent_drafts (
    draft_id TEXT PRIMARY KEY,
    agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    base_revision_id TEXT REFERENCES agent_revisions(revision_id),
    content_json TEXT NOT NULL,
    etag INTEGER NOT NULL DEFAULT 1,
    updated_by TEXT NOT NULL,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_agent_drafts_agent ON agent_drafts(agent_id);

-- 4. Capacidades declaradas vs verificadas
CREATE TABLE IF NOT EXISTS agent_capabilities (
    revision_id TEXT NOT NULL REFERENCES agent_revisions(revision_id) ON DELETE CASCADE,
    capability_id TEXT NOT NULL,
    declared_level TEXT NOT NULL CHECK (declared_level IN ('basic', 'intermediate', 'advanced', 'expert')),
    evidence_required BOOLEAN NOT NULL DEFAULT 0,
    is_verified BOOLEAN NOT NULL DEFAULT 0,
    verification_score REAL,
    last_verified_at TIMESTAMP,
    PRIMARY KEY (revision_id, capability_id)
);

-- 5. Asignaciones autorizadas a proyectos o sesiones con políticas efectivas
CREATE TABLE IF NOT EXISTS agent_assignments (
    assignment_id TEXT PRIMARY KEY,
    agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    session_id TEXT,
    effective_policy_id TEXT NOT NULL DEFAULT 'default',
    status TEXT NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('PROPOSED', 'ACTIVE', 'REVOKED', 'EXPIRED')),
    assigned_by TEXT NOT NULL DEFAULT 'user-owner',
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    expires_at TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_agent_assignments_proj ON agent_assignments(project_id, agent_id);

-- 6. Evaluaciones de capacidad y seguridad en sandbox aislado
CREATE TABLE IF NOT EXISTS agent_evaluations (
    evaluation_id TEXT PRIMARY KEY,
    revision_id TEXT NOT NULL REFERENCES agent_revisions(revision_id) ON DELETE CASCADE,
    runtime_fingerprint TEXT NOT NULL,
    suite_id TEXT NOT NULL,
    suite_version TEXT NOT NULL DEFAULT '1.0',
    status TEXT NOT NULL CHECK (status IN ('NOT_RUN', 'QUEUED', 'RUNNING', 'PASSED', 'FAILED', 'INCONCLUSIVE', 'EXPIRED')),
    score REAL,
    evidence_uri TEXT,
    tokens_used INTEGER DEFAULT 0,
    cost_usd REAL DEFAULT 0.0,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    expires_at TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_agent_evals_rev ON agent_evaluations(revision_id, suite_id);

-- 7. Snapshots de ejecuciones aisladas (Stateless Runs)
CREATE TABLE IF NOT EXISTS agent_runs (
    run_id TEXT PRIMARY KEY,
    agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    revision_id TEXT NOT NULL REFERENCES agent_revisions(revision_id) ON DELETE CASCADE,
    runtime_fingerprint TEXT NOT NULL,
    effective_policy_id TEXT NOT NULL DEFAULT 'default',
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    story_id TEXT REFERENCES stories(id) ON DELETE SET NULL,
    context_manifest_sha256 TEXT NOT NULL,
    lease_generation INTEGER NOT NULL DEFAULT 1,
    status TEXT NOT NULL DEFAULT 'running' CHECK (status IN ('running', 'completed', 'failed', 'fenced_expired')),
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    completed_at TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_agent_runs_story ON agent_runs(story_id);

-- 8. Trazabilidad de auditoría de agentes
CREATE TABLE IF NOT EXISTS agent_audit_events (
    event_id TEXT PRIMARY KEY,
    actor_id TEXT NOT NULL,
    agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    revision_id TEXT,
    action TEXT NOT NULL,
    detail_json TEXT NOT NULL,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_agent_audit_agent ON agent_audit_events(agent_id);

-- 9. Migración y semillado de revisión v1 para agentes activos actuales
INSERT OR IGNORE INTO agent_revisions (
    revision_id,
    agent_id,
    version,
    status,
    manifest_json,
    instructions_markdown,
    instructions_sha256,
    content_sha256,
    created_by,
    published_at
)
SELECT 
    'rev-' || id || '-v1',
    id,
    1,
    'PUBLISHED',
    json_object('slug', id, 'name', name, 'role', role, 'provider', provider, 'model_name', model_name),
    COALESCE(system_prompt, 'Instrucciones operativas estándar para el rol ' || role),
    'sha256-legacy-seed',
    'sha256-legacy-seed',
    'system-migration',
    CURRENT_TIMESTAMP
FROM agents;

-- Actualizar current_revision_id en agents
UPDATE agents SET current_revision_id = 'rev-' || id || '-v1' WHERE current_revision_id IS NULL;

-- Asignar agentes migrados al proyecto por defecto
INSERT OR IGNORE INTO agent_assignments (
    assignment_id,
    agent_id,
    project_id,
    effective_policy_id,
    status,
    assigned_by
)
SELECT 
    'assign-' || id || '-proj-orqestrai',
    id,
    COALESCE(project_id, 'proj-orqestrai'),
    'default',
    'ACTIVE',
    'system-migration'
FROM agents;
