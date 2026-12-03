-- Migration: 20261114000011_add_stories_update_tool.sql
-- Description: Agrega stories_update y refinement_session_apply a architect, tech_lead y scrum_master

UPDATE project_roles
SET allowed_tools_json = '["sprints_get_current", "stories_list", "stories_create", "stories_update", "stories_update_status", "decisions_record", "oai_memory_search", "oai_memory_propose", "oai_context_build", "refinement_session_create", "refinement_session_get", "refinement_message_post", "refinement_draft_propose", "refinement_session_apply", "agent_registry_search", "agent_draft_create", "agent_draft_patch"]'
WHERE id = 'architect';

UPDATE project_roles
SET allowed_tools_json = '["sprints_get_current", "stories_list", "stories_create", "stories_update", "stories_update_status", "stories_next", "tasks_list", "tasks_create", "tasks_update", "stories_submit_review", "decisions_record", "oai_context_build", "refinement_session_get", "refinement_message_post", "refinement_draft_propose", "refinement_session_apply"]'
WHERE id = 'tech_lead';

UPDATE project_roles
SET allowed_tools_json = '["stories_list", "stories_create", "stories_update", "stories_update_status", "sprints_get_current", "sprints_create", "sprints_activate", "refinement_session_create", "refinement_session_get", "refinement_message_post", "refinement_draft_propose", "refinement_session_apply", "refinement_turns_run"]'
WHERE id = 'scrum_master';
