-- Migration 23: Entregables de producto por sprint (lo que el PO evalúa en Sprint Review)
-- Sustituye a los entregables que estaban escritos en el código de la vista Reviews.

CREATE TABLE IF NOT EXISTS sprint_deliverables (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    sprint_id TEXT NOT NULL REFERENCES sprints(id) ON DELETE CASCADE,
    number INTEGER NOT NULL DEFAULT 1,
    title TEXT NOT NULL,
    icon_type TEXT NOT NULL DEFAULT 'generic',   -- 'voice' | 'bargein' | 'memory' | 'generic'
    tag TEXT NOT NULL DEFAULT '',
    what_to_evaluate TEXT NOT NULL DEFAULT '',
    test_instruction TEXT NOT NULL DEFAULT '',
    expected_outcome TEXT NOT NULL DEFAULT '',
    linked_story_ids TEXT NOT NULL DEFAULT '[]',  -- JSON array de ids de historias
    technical_titles TEXT NOT NULL DEFAULT '[]',  -- JSON array de títulos técnicos
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_sprint_deliverables_sprint ON sprint_deliverables(sprint_id, number);
