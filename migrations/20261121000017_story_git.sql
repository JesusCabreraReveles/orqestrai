-- Flujo git por sprint: rama + worktree aislado por historia, squash a sprint-N al aprobar QA.
CREATE TABLE IF NOT EXISTS story_git (
    story_id TEXT PRIMARY KEY REFERENCES stories(id) ON DELETE CASCADE,
    repo_name TEXT NOT NULL,
    repo_path TEXT NOT NULL,
    sprint_branch TEXT NOT NULL,
    story_branch TEXT NOT NULL,
    worktree_path TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'active', -- 'active' | 'merged'
    merged_commit TEXT,
    how_to_test TEXT,
    qa_rejections INTEGER NOT NULL DEFAULT 0,
    last_qa_report TEXT,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
