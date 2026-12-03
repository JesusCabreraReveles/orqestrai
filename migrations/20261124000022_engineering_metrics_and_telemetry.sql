-- Migration 22: Engineering Metrics, Time Tracking, Quality Funnel & Agent Telemetry

-- 1. Extend sprints table with exact started_at and ended_at timestamps
ALTER TABLE sprints ADD COLUMN started_at TIMESTAMP;
ALTER TABLE sprints ADD COLUMN ended_at TIMESTAMP;
ALTER TABLE sprints ADD COLUMN duration_seconds INTEGER DEFAULT 0;

-- Backfill timestamps for existing completed sprints
UPDATE sprints SET 
    started_at = COALESCE(start_date || ' 00:00:00', created_at),
    ended_at = COALESCE(end_date || ' 23:59:59', CURRENT_TIMESTAMP)
WHERE started_at IS NULL;

-- 2. State transition logs for exact Lead Time, Cycle Time, CFD and Control Chart
CREATE TABLE IF NOT EXISTS story_state_transitions (
    id TEXT PRIMARY KEY,
    story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
    sprint_id TEXT REFERENCES sprints(id) ON DELETE SET NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    from_status TEXT,
    to_status TEXT NOT NULL,
    agent_id TEXT,
    reason TEXT,
    timestamp TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_state_trans_story ON story_state_transitions(story_id);
CREATE INDEX IF NOT EXISTS idx_state_trans_sprint ON story_state_transitions(sprint_id, timestamp);

-- 3. Agent time logs: tracks Working vs Idle periods (including MCP agents like Claude)
CREATE TABLE IF NOT EXISTS agent_time_logs (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    sprint_id TEXT REFERENCES sprints(id) ON DELETE SET NULL,
    agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    story_id TEXT REFERENCES stories(id) ON DELETE SET NULL,
    state TEXT NOT NULL CHECK (state IN ('working', 'idle', 'blocked')),
    started_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    ended_at TIMESTAMP,
    duration_seconds INTEGER DEFAULT 0,
    context_note TEXT
);
CREATE INDEX IF NOT EXISTS idx_agent_time_sprint ON agent_time_logs(sprint_id, agent_id);

-- 4. Quality Gate evaluation logs for Quality Gate Funnel
CREATE TABLE IF NOT EXISTS quality_gate_logs (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    sprint_id TEXT REFERENCES sprints(id) ON DELETE SET NULL,
    story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
    agent_id TEXT,
    gate_level INTEGER NOT NULL, -- 1: Implementation, 2: Code Rules, 3: Static Analysis, 4: Contracts/Invariants, 5: Tests, 6: QA Review, 7: PO Acceptance
    gate_name TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('passed', 'failed', 'bypassed')),
    details TEXT,
    timestamp TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_quality_gate_sprint ON quality_gate_logs(sprint_id, gate_level);

-- 5. (Sin datos sembrados: las métricas se registran a partir del uso real)

