-- Evidencia para la retrospectiva: causas de retrabajo, contexto de cada turno, reglas de rol con
-- versiones y la foto del informe al cerrar un sprint.

-- Cada rechazo de una entrega: verificación automática, QA o Product Owner.
CREATE TABLE IF NOT EXISTS rework_events (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    sprint_id TEXT,
    story_id TEXT NOT NULL,
    -- 'verify' | 'qa' | 'po'
    source TEXT NOT NULL,
    -- ambiguous_criteria | missing_context | architecture_pattern | failing_tests | invariant_violation
    -- | regression | incomplete | other | unclassified
    cause TEXT NOT NULL DEFAULT 'unclassified',
    reason TEXT NOT NULL DEFAULT '',
    -- quién rechazó (agente QA, PO) y a quién (agente asignado a la historia)
    actor_id TEXT,
    agent_id TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_rework_events_sprint ON rework_events(sprint_id, source, cause);
CREATE INDEX IF NOT EXISTS idx_rework_events_story ON rework_events(story_id);

-- Rechazos anteriores a esta migración, tomados del registro del runner. Su causa no se conoce,
-- salvo la verificación automática, que siempre es una prueba fallida.
INSERT OR IGNORE INTO rework_events (id, project_id, sprint_id, story_id, source, cause, reason, actor_id, agent_id, created_at)
SELECT 'rw-log-' || l.id, s.project_id, s.sprint_id, l.story_id,
       CASE l.event_type WHEN 'qa_audit_failed' THEN 'qa' WHEN 'verify_failed' THEN 'verify' ELSE 'po' END,
       CASE l.event_type WHEN 'verify_failed' THEN 'failing_tests' ELSE 'unclassified' END,
       l.message, l.agent_id, s.assigned_agent_id,
       strftime('%Y-%m-%dT%H:%M:%SZ', l.created_at)
FROM daemon_run_logs l JOIN stories s ON s.id = l.story_id
WHERE l.event_type IN ('qa_audit_failed', 'verify_failed', 'review_rejected');

-- Contexto de cada turno de agente: con qué rol, modelo, reglas, revisión y versión de OrqestrAI trabajó.
ALTER TABLE agent_sessions ADD COLUMN role TEXT;
ALTER TABLE agent_sessions ADD COLUMN model TEXT;
ALTER TABLE agent_sessions ADD COLUMN role_version INTEGER;
ALTER TABLE agent_sessions ADD COLUMN agent_revision_id TEXT;
ALTER TABLE agent_sessions ADD COLUMN app_version TEXT;

-- Historial de las reglas de cada rol. La versión vigente es la de número mayor.
CREATE TABLE IF NOT EXISTS project_role_versions (
    id TEXT PRIMARY KEY,
    role_id TEXT NOT NULL,
    version INTEGER NOT NULL,
    name TEXT NOT NULL,
    description TEXT NOT NULL,
    rules_markdown TEXT NOT NULL,
    allowed_tools_json TEXT NOT NULL,
    system_prompt_template TEXT NOT NULL,
    author_id TEXT,
    note TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    UNIQUE(role_id, version)
);

INSERT OR IGNORE INTO project_role_versions
    (id, role_id, version, name, description, rules_markdown, allowed_tools_json, system_prompt_template, author_id, note, created_at)
SELECT 'rv-' || id || '-1', id, 1, name, description, rules_markdown, allowed_tools_json, system_prompt_template,
       NULL, 'Versión inicial', strftime('%Y-%m-%dT%H:%M:%SZ', COALESCE(updated_at, created_at, CURRENT_TIMESTAMP))
FROM project_roles;

-- Foto del informe de retrospectiva al cerrar el sprint.
CREATE TABLE IF NOT EXISTS sprint_retrospectives (
    sprint_id TEXT PRIMARY KEY,
    report_json TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
