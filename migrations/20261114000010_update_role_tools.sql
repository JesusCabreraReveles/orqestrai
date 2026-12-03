-- Migration: 20261114000010_update_role_tools.sql
-- Description: Agrega sprints_get_current y herramientas de refinamiento a architect y tech_lead

UPDATE project_roles
SET allowed_tools_json = '["sprints_get_current", "stories_list", "stories_create", "decisions_record", "oai_memory_search", "oai_memory_propose", "oai_context_build", "refinement_session_create", "refinement_session_get", "refinement_message_post", "refinement_draft_propose", "agent_registry_search", "agent_draft_create", "agent_draft_patch"]'
WHERE id = 'architect';

UPDATE project_roles
SET allowed_tools_json = '["sprints_get_current", "stories_list", "stories_create", "stories_next", "tasks_list", "tasks_create", "tasks_update", "stories_submit_review", "decisions_record", "oai_context_build", "refinement_session_get", "refinement_message_post", "refinement_draft_propose"]'
WHERE id = 'tech_lead';
