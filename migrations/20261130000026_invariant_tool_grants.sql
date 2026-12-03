-- Migration 26: herramientas de invariantes por rol.
-- Lectura: architect, qa y tech_lead (invariantes + evidencia); developer solo la lista.
-- Escritura: solo propuestas del architect (invariants_propose crea 'draft'); activar es cosa del PO en la UI.
-- Se añaden sin duplicar y sin quitar herramientas existentes.

UPDATE project_roles
SET allowed_tools_json = (
    SELECT json_group_array(value) FROM (
        SELECT value FROM json_each(project_roles.allowed_tools_json)
        UNION SELECT 'invariants_list'
        UNION SELECT 'evidence_get'
    )
)
WHERE id IN ('architect', 'qa', 'tech_lead')
  AND json_valid(allowed_tools_json)
  AND allowed_tools_json NOT LIKE '%"*"%';

UPDATE project_roles
SET allowed_tools_json = (
    SELECT json_group_array(value) FROM (
        SELECT value FROM json_each(project_roles.allowed_tools_json)
        UNION SELECT 'invariants_propose'
    )
)
WHERE id = 'architect'
  AND json_valid(allowed_tools_json)
  AND allowed_tools_json NOT LIKE '%"*"%';

UPDATE project_roles
SET allowed_tools_json = (
    SELECT json_group_array(value) FROM (
        SELECT value FROM json_each(project_roles.allowed_tools_json)
        UNION SELECT 'invariants_list'
    )
)
WHERE id = 'developer'
  AND json_valid(allowed_tools_json)
  AND allowed_tools_json NOT LIKE '%"*"%';
