-- Migration: 20261114000009_sync_role_allowed_tools.sql
-- Description: Sincroniza los nombres reales de herramientas MCP con allowed_tools_json en project_roles

UPDATE project_roles
SET allowed_tools_json = '["decisions_record", "oai_memory_search", "oai_memory_propose", "oai_context_build", "stories_list", "stories_create", "refinement_session_get", "refinement_message_post", "refinement_draft_propose", "agent_registry_search", "agent_draft_create", "agent_draft_patch"]'
WHERE id = 'architect';

UPDATE project_roles
SET allowed_tools_json = '["stories_list", "stories_create", "stories_update_status", "sprints_get_current", "sprints_create", "sprints_activate", "refinement_session_create", "refinement_session_get", "refinement_message_post", "refinement_draft_propose", "refinement_turns_run"]'
WHERE id = 'scrum_master';

UPDATE project_roles
SET allowed_tools_json = '["stories_list", "stories_create", "stories_next", "tasks_list", "tasks_create", "tasks_update", "stories_submit_review", "decisions_record", "refinement_message_post", "refinement_draft_propose"]'
WHERE id = 'tech_lead';

UPDATE project_roles
SET allowed_tools_json = '["stories_next", "stories_list", "tasks_list", "tasks_create", "tasks_update", "stories_submit_review", "decisions_record", "finops_log_tokens"]'
WHERE id = 'developer';

UPDATE project_roles
SET allowed_tools_json = '["stories_list", "egm_audit_story", "tasks_list", "stories_update_status"]'
WHERE id = 'qa';
