-- Migration 24: registro automático de transiciones de estado de historias.
-- Alimenta lead time, cycle time, burndown, CFD y control chart en Analytics.
-- Los triggers cubren cualquier camino (API, runner, MCP o SQL directo).

CREATE TRIGGER IF NOT EXISTS trg_story_transition_insert
AFTER INSERT ON stories
BEGIN
    INSERT INTO story_state_transitions (id, story_id, sprint_id, project_id, from_status, to_status, agent_id, reason)
    VALUES ('tr-' || lower(hex(randomblob(8))), NEW.id, NEW.sprint_id, NEW.project_id, NULL, NEW.status,
            NEW.assigned_agent_id, 'created');
END;

CREATE TRIGGER IF NOT EXISTS trg_story_transition_update
AFTER UPDATE OF status ON stories
WHEN OLD.status IS NOT NEW.status
BEGIN
    INSERT INTO story_state_transitions (id, story_id, sprint_id, project_id, from_status, to_status, agent_id, reason)
    VALUES ('tr-' || lower(hex(randomblob(8))), NEW.id, NEW.sprint_id, NEW.project_id, OLD.status, NEW.status,
            NEW.assigned_agent_id, NULL);
END;
