-- Migration: 20261114000013_autonomous_daemon.sql
-- Description: Tablas de estado y logs para el Runner Autónomo de OrqestrAI

CREATE TABLE IF NOT EXISTS daemon_state (
    id TEXT PRIMARY KEY DEFAULT 'global',
    is_enabled BOOLEAN NOT NULL DEFAULT 0,
    active_runs INTEGER NOT NULL DEFAULT 0,
    max_parallel_agents INTEGER NOT NULL DEFAULT 2,
    circuit_breaker_tripped BOOLEAN NOT NULL DEFAULT 0,
    trip_reason TEXT,
    total_runs_completed INTEGER NOT NULL DEFAULT 0,
    total_tokens_consumed INTEGER NOT NULL DEFAULT 0,
    total_cost_usd REAL NOT NULL DEFAULT 0.0,
    last_heartbeat TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS daemon_run_logs (
    id TEXT PRIMARY KEY,
    story_id TEXT,
    task_id TEXT,
    agent_id TEXT,
    role TEXT,
    event_type TEXT NOT NULL,
    status TEXT NOT NULL,
    message TEXT NOT NULL,
    tokens_used INTEGER DEFAULT 0,
    cost_usd REAL DEFAULT 0.0,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_daemon_logs_created ON daemon_run_logs(created_at);
CREATE INDEX IF NOT EXISTS idx_daemon_logs_story ON daemon_run_logs(story_id);

INSERT OR IGNORE INTO daemon_state (id, is_enabled, active_runs, max_parallel_agents, circuit_breaker_tripped, trip_reason)
VALUES ('global', 0, 0, 2, 0, NULL);
