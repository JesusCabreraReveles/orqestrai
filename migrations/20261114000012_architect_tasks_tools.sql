-- Migration: 20261114000012_architect_tasks_tools.sql
-- Description: Agrega tasks_list, tasks_update y finops_log_tokens al rol architect

UPDATE project_roles
SET allowed_tools_json = '["sprints_get_current", "stories_list", "stories_create", "stories_update", "stories_update_status", "tasks_list", "tasks_update", "finops_log_tokens", "decisions_record", "oai_memory_search", "oai_memory_propose", "oai_context_build", "refinement_session_create", "refinement_session_get", "refinement_message_post", "refinement_draft_propose", "refinement_session_apply", "agent_registry_search", "agent_draft_create", "agent_draft_patch"]'
WHERE id = 'architect';
