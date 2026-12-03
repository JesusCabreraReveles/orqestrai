-- Migration 25: enrutado de historias a repositorios configurable por proyecto.
-- Sustituye reglas que estaban escritas en el código para repositorios concretos.

-- Palabras clave (separadas por comas) que envían una historia a este repo
ALTER TABLE project_repositories ADD COLUMN routing_keywords TEXT NOT NULL DEFAULT '';
-- Repo de reserva cuando ninguna regla da señal (uno por proyecto)
ALTER TABLE project_repositories ADD COLUMN is_default_route BOOLEAN NOT NULL DEFAULT 0;
-- Cómo verificar un cambio en este repo (stack local, usuarios de prueba...). Se añade al prompt del agente.
ALTER TABLE project_repositories ADD COLUMN test_instructions TEXT;
