-- Migration 27: el Architect y el Tech Lead gestionan el orden de las historias (dependencias) por MCP.
-- Se añaden sin duplicar y sin quitar herramientas existentes. Cada cambio queda registrado como decisión.

UPDATE project_roles
SET allowed_tools_json = (
    SELECT json_group_array(value) FROM (
        SELECT value FROM json_each(project_roles.allowed_tools_json)
        UNION SELECT 'dependencies_list'
        UNION SELECT 'dependencies_add'
        UNION SELECT 'dependencies_remove'
    )
)
WHERE id IN ('architect', 'tech_lead')
  AND json_valid(allowed_tools_json)
  AND allowed_tools_json NOT LIKE '%"*"%';

-- QA y Developer pueden consultarlas (saber qué está bloqueado y por qué)
UPDATE project_roles
SET allowed_tools_json = (
    SELECT json_group_array(value) FROM (
        SELECT value FROM json_each(project_roles.allowed_tools_json)
        UNION SELECT 'dependencies_list'
    )
)
WHERE id IN ('qa', 'developer')
  AND json_valid(allowed_tools_json)
  AND allowed_tools_json NOT LIKE '%"*"%';

-- Corrección: invariantes propuestos por agentes y ya activados mostraban «pendiente de aprobación del PO»
UPDATE project_invariants
SET authority = REPLACE(authority, ' (pendiente de aprobación del PO)', '')
                || CASE WHEN status = 'active' THEN ' · aprobado por el PO' ELSE '' END
WHERE authority LIKE '% (pendiente de aprobación del PO)';
