-- Ajustes por repo para que los agentes puedan compilar en sus worktrees:
--   local_files: rutas relativas (una por línea o separadas por comas) de archivos ignorados por git
--                que se copian de la carpeta principal al worktree de cada historia, además de
--                .env / local.properties / local-stack/.env (ej. Package.resolved de Xcode).
--   agent_timeout_minutes: presupuesto del turno de dev/QA en este repo (NULL = 10 min + 10 de gracia).
ALTER TABLE project_repositories ADD COLUMN local_files TEXT NOT NULL DEFAULT '';
ALTER TABLE project_repositories ADD COLUMN agent_timeout_minutes INTEGER;
