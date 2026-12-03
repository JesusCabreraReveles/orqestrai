-- Migration: 20261113000003_memory_and_scheduler.sql
-- Description: Soporte de Memoria Arquitectónica L0/L1/L2 (FTS5), Dependencias DAG por Contratos y Leases de Orquestación

-- 1. (Sin datos de ejemplo: las épicas las crea cada proyecto)

-- 2. Memoria Arquitectónica & Base de Conocimiento (Pilar III)
CREATE TABLE IF NOT EXISTS memory_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    family_id TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    story_id TEXT REFERENCES stories(id) ON DELETE SET NULL,
    category TEXT NOT NULL CHECK(category IN ('normative', 'episodic', 'semantic')),
    status TEXT NOT NULL DEFAULT 'approved' CHECK(status IN ('proposed', 'approved', 'rejected', 'superseded', 'revoked', 'expired')),
    rule_key TEXT,
    title TEXT NOT NULL,
    summary_l0 TEXT NOT NULL,
    content_l1 TEXT NOT NULL,
    evidence_l2 TEXT,
    source_reference TEXT,
    classification TEXT NOT NULL DEFAULT 'project',
    language TEXT NOT NULL DEFAULT 'es',
    confidence REAL DEFAULT 1.0,
    created_by TEXT NOT NULL DEFAULT 'human_po',
    approved_by TEXT DEFAULT 'PO',
    approved_at TIMESTAMP,
    valid_from TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    valid_to TIMESTAMP,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(family_id, version)
);

CREATE INDEX IF NOT EXISTS idx_memory_project_category ON memory_items(project_id, category, status);
CREATE INDEX IF NOT EXISTS idx_memory_rule_key ON memory_items(rule_key);

-- 3. Tabla Virtual FTS5 para Búsqueda Léxica & BM25
CREATE VIRTUAL TABLE IF NOT EXISTS memory_fts USING fts5(
    title,
    summary_l0,
    content_l1,
    content='memory_items',
    content_rowid='id',
    tokenize='unicode61 remove_diacritics 2'
);

-- Triggers de Sincronización Automática FTS5
CREATE TRIGGER IF NOT EXISTS memory_ai AFTER INSERT ON memory_items BEGIN
    INSERT INTO memory_fts(rowid, title, summary_l0, content_l1)
    VALUES (new.id, new.title, new.summary_l0, new.content_l1);
END;

CREATE TRIGGER IF NOT EXISTS memory_ad AFTER DELETE ON memory_items BEGIN
    INSERT INTO memory_fts(memory_fts, rowid, title, summary_l0, content_l1)
    VALUES ('delete', old.id, old.title, old.summary_l0, old.content_l1);
END;

CREATE TRIGGER IF NOT EXISTS memory_au AFTER UPDATE ON memory_items BEGIN
    INSERT INTO memory_fts(memory_fts, rowid, title, summary_l0, content_l1)
    VALUES ('delete', old.id, old.title, old.summary_l0, old.content_l1);
    INSERT INTO memory_fts(rowid, title, summary_l0, content_l1)
    VALUES (new.id, new.title, new.summary_l0, new.content_l1);
END;

-- 4. Relaciones entre Memorias (Derivadas, Sustituciones, Excepciones)
CREATE TABLE IF NOT EXISTS memory_relations (
    from_id INTEGER NOT NULL REFERENCES memory_items(id) ON DELETE CASCADE,
    to_id INTEGER NOT NULL REFERENCES memory_items(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK(kind IN ('derived_from', 'supersedes', 'contradicts', 'excepts')),
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY(from_id, to_id, kind)
);

-- 5. Bindings Normativos Obligatorios por Tipo de Tarea
CREATE TABLE IF NOT EXISTS normative_bindings (
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    rule_key TEXT NOT NULL,
    task_kind TEXT NOT NULL,
    component_key TEXT NOT NULL DEFAULT '*',
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY(project_id, rule_key, task_kind, component_key)
);

-- 6. Manifiestos de Contexto Reutilizable L0/L1/L2
CREATE TABLE IF NOT EXISTS context_manifests (
    id TEXT PRIMARY KEY,
    story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL,
    policy_version INTEGER NOT NULL DEFAULT 1,
    input_digest TEXT NOT NULL,
    estimated_tokens INTEGER NOT NULL DEFAULT 0,
    l0_tokens INTEGER NOT NULL DEFAULT 0,
    l1_tokens INTEGER NOT NULL DEFAULT 0,
    manifest_json TEXT NOT NULL,
    invalidated_at TIMESTAMP,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- 7. Contratos Formales para Paralelismo (OpenAPI / TypeScript)
CREATE TABLE IF NOT EXISTS contracts (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    version TEXT NOT NULL DEFAULT '1.0.0',
    schema_type TEXT NOT NULL DEFAULT 'openapi' CHECK(schema_type IN ('openapi', 'typescript_types', 'json_schema')),
    content TEXT NOT NULL,
    digest TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'approved' CHECK(status IN ('draft', 'approved', 'superseded', 'revoked')),
    approved_by TEXT DEFAULT 'Architect Agent & PO',
    approved_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- 8. Dependencias DAG entre Historias y Tareas
CREATE TABLE IF NOT EXISTS task_dependencies (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    prerequisite_story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
    dependent_story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
    condition_kind TEXT NOT NULL CHECK(condition_kind IN ('contract_approved', 'artifact_available', 'task_completed', 'qa_passed')),
    condition_data TEXT,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(prerequisite_story_id, dependent_story_id, condition_kind)
);

-- 9. Leases de Orquestación y Fencing Tokens
CREATE TABLE IF NOT EXISTS agent_leases (
    id TEXT PRIMARY KEY,
    story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    host_id TEXT NOT NULL DEFAULT 'mac-primary',
    generation INTEGER NOT NULL DEFAULT 1,
    state TEXT NOT NULL DEFAULT 'active' CHECK(state IN ('active', 'completed', 'lost', 'cancelled')),
    worktree_path TEXT,
    worktree_branch TEXT,
    acquired_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    last_heartbeat TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    expires_at TIMESTAMP NOT NULL,
    released_at TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_leases_story_state ON agent_leases(story_id, state);

-- 10. Backfill de decisiones existentes hacia memory_items
INSERT OR IGNORE INTO memory_items (
    family_id, version, project_id, story_id, category, status, rule_key,
    title, summary_l0, content_l1, evidence_l2, source_reference, created_by, approved_by
)
SELECT
    'mem-' || id,
    1,
    project_id,
    story_id,
    CASE 
        WHEN category = 'adr' THEN 'normative'
        WHEN category = 'po_feedback' THEN 'episodic'
        ELSE 'semantic'
    END,
    'approved',
    CASE 
        WHEN category = 'adr' THEN 'RULE-ARCH-' || id
        ELSE NULL
    END,
    title,
    context,
    decision,
    consequences,
    'Decisión migrada de tabla decisions ' || id,
    author_id,
    'PO'
FROM decisions;

-- Sincronizar FTS inicial con los datos migrados
INSERT INTO memory_fts(rowid, title, summary_l0, content_l1)
SELECT id, title, summary_l0, content_l1 FROM memory_items
WHERE id NOT IN (SELECT rowid FROM memory_fts);
