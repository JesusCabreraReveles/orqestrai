-- Migration: 20261112000002_epics_and_tags.sql
-- Description: Soporte de Épicas, asociación a Historias y Catálogo de Tags por Proyecto

CREATE TABLE IF NOT EXISTS epics (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    description TEXT,
    status TEXT NOT NULL DEFAULT 'in_progress', -- 'planned' | 'in_progress' | 'completed'
    color TEXT DEFAULT '#06b6d4',
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- Add epic_id to stories if not exists (handled safely in SQLite)
ALTER TABLE stories ADD COLUMN epic_id TEXT REFERENCES epics(id) ON DELETE SET NULL;

CREATE TABLE IF NOT EXISTS project_tags (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    color TEXT DEFAULT '#06b6d4',
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(project_id, name)
);

CREATE INDEX IF NOT EXISTS idx_epics_project ON epics(project_id);
CREATE INDEX IF NOT EXISTS idx_stories_epic ON stories(epic_id);
CREATE INDEX IF NOT EXISTS idx_project_tags_project ON project_tags(project_id);
