-- Trabajo TERMINADO de sprints anteriores que aún no está en el tronco y que se integra al crear
-- la rama sprint-N de este repo (lista separada por comas de ramas o commits). Nunca WIP.
ALTER TABLE project_repositories ADD COLUMN sprint_base_refs TEXT;
