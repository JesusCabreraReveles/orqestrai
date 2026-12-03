-- Gate de verificación determinista antes de QA.
--   project_repositories.verify_command: comando que el hub ejecuta en el worktree de la historia
--     (exit 0 = pasa). Admite {story_branch}. Vacío = sin verificación automática.
--   story_git.verified_commit: último commit que pasó la verificación (evita repetir un build largo
--     si QA se reintenta sin cambios en la entrega).
ALTER TABLE project_repositories ADD COLUMN verify_command TEXT NOT NULL DEFAULT '';
ALTER TABLE story_git ADD COLUMN verified_commit TEXT;
