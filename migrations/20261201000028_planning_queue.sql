-- Migration 28: cola de Sprint Planning.
-- El botón de Sprint Planning y el agente Architect (MCP planning_request) encolan; el hub planifica de una en una.

CREATE TABLE IF NOT EXISTS planning_requests (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
    requested_by TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'running', 'done', 'failed')),
    message TEXT,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_planning_requests_status ON planning_requests(status, created_at);

UPDATE project_roles
SET allowed_tools_json = (
    SELECT json_group_array(value) FROM (
        SELECT value FROM json_each(project_roles.allowed_tools_json)
        UNION SELECT 'planning_request'
    )
)
WHERE id IN ('architect', 'tech_lead')
  AND json_valid(allowed_tools_json)
  AND allowed_tools_json NOT LIKE '%"*"%';
