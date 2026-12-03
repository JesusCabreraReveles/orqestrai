-- Migration: 20261114000015_daemon_active_task.sql
-- Description: Campos de monitor en tiempo real de tarea activa y agente en ejecucion

ALTER TABLE daemon_state ADD COLUMN active_agent_name TEXT;
ALTER TABLE daemon_state ADD COLUMN active_story_title TEXT;
ALTER TABLE daemon_state ADD COLUMN active_task_title TEXT;
ALTER TABLE daemon_state ADD COLUMN active_working_dir TEXT;
ALTER TABLE daemon_state ADD COLUMN active_started_at TIMESTAMP;

-- Alcance de la autonomía ('global' | 'project') y proyecto objetivo cuando es 'project'
ALTER TABLE daemon_state ADD COLUMN autonomy_scope TEXT DEFAULT 'global';
ALTER TABLE daemon_state ADD COLUMN target_project_id TEXT DEFAULT NULL;
