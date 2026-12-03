-- La tabla existía en BDs creadas a mano pero no en ninguna migración: una instalación nueva no la tenía.
CREATE TABLE IF NOT EXISTS project_repositories (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    module_type TEXT NOT NULL, -- 'backend', 'mobile_ios', 'mobile_android', 'frontend', 'events', 'infra'
    local_path TEXT NOT NULL,
    default_branch TEXT NOT NULL DEFAULT 'develop',
    stack TEXT NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT 1,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_project_repos_project ON project_repositories(project_id);
