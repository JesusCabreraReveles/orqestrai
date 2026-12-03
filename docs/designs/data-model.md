# OrqestrAI — Especificación del Modelo de Datos (SQLite WAL)

> **Documento:** `docs/designs/data-model.md`  
> **Rol EGM:** The Elephant  
> **Estado:** Borrador v1.0  
> **Motor:** SQLite 3 (WAL mode, foreign keys activadas)

---

## 1. Esquema Relacional de Tablas

```sql
-- 1. Proyectos
CREATE TABLE projects (
    id TEXT PRIMARY KEY,               -- e.g. 'proj-demo'
    name TEXT NOT NULL,                -- e.g. 'Demo Platform'
    slug TEXT UNIQUE NOT NULL,         -- e.g. 'demo'
    description TEXT,
    methodology TEXT DEFAULT 'scrum',  -- 'scrum' | 'kanban'
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- 2. Sprints
CREATE TABLE sprints (
    id TEXT PRIMARY KEY,               -- e.g. 'sprint-12'
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,                -- e.g. 'Sprint 12: Collaboration & UX Polish'
    status TEXT NOT NULL DEFAULT 'planned', -- 'planned' | 'active' | 'completed' | 'cancelled'
    goal TEXT,
    capacity_sp INTEGER DEFAULT 0,
    committed_sp INTEGER DEFAULT 0,
    velocity_sp INTEGER DEFAULT 0,
    estimated_tokens INTEGER DEFAULT 0,
    max_tokens_budget INTEGER DEFAULT 0,
    estimated_cost_usd REAL DEFAULT 0.0,
    start_date DATE,
    end_date DATE,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- 3. Agentes (Identidades persistentes)
CREATE TABLE agents (
    id TEXT PRIMARY KEY,               -- e.g. 'agent-architect'
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    name TEXT NOT NULL,                -- e.g. 'Architect'
    role TEXT NOT NULL,                -- 'scrum_master' | 'architect' | 'tech_lead' | 'developer' | 'qa' | 'po_proxy'
    provider TEXT NOT NULL,            -- 'anthropic' | 'openai' | 'google' | 'local'
    model_name TEXT NOT NULL,          -- e.g. 'claude-3.5-sonnet', 'gpt-4o', 'gemini-1.5-pro'
    status TEXT NOT NULL DEFAULT 'active', -- 'active' | 'working' | 'paused' | 'offline' | 'blocked'
    current_task_id TEXT,
    system_prompt TEXT,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- 4. Historias de Usuario (Backlog / Sprint Board Items)
CREATE TABLE stories (
    id TEXT PRIMARY KEY,               -- e.g. 'NS-172'
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    sprint_id TEXT REFERENCES sprints(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    description TEXT,
    acceptance_criteria TEXT,           -- Criterios verificables (DoD)
    status TEXT NOT NULL DEFAULT 'backlog', -- 'backlog' | 'ready' | 'in_progress' | 'review' | 'qa' | 'done'
    story_points INTEGER DEFAULT 0,
    estimated_tokens INTEGER DEFAULT 0,
    consumed_tokens INTEGER DEFAULT 0,
    estimated_cost_usd REAL DEFAULT 0.0,
    consumed_cost_usd REAL DEFAULT 0.0,
    assigned_agent_id TEXT REFERENCES agents(id) ON DELETE SET NULL,
    tags TEXT,                         -- Comma-separated (e.g. 'UX,Refactor,Core')
    is_blocked BOOLEAN DEFAULT 0,
    block_reason TEXT,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- 5. Tareas Técnicas (Descomposición de historias)
CREATE TABLE tasks (
    id TEXT PRIMARY KEY,               -- e.g. 'task-172-1'
    story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'todo', -- 'todo' | 'doing' | 'done'
    assigned_agent_id TEXT REFERENCES agents(id) ON DELETE SET NULL,
    consumed_tokens INTEGER DEFAULT 0,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- 6. Gobernanza de Decisiones & ADRs
CREATE TABLE decisions (
    id TEXT PRIMARY KEY,               -- e.g. 'ADR-012', 'DEC-104'
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    story_id TEXT REFERENCES stories(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    category TEXT NOT NULL,            -- 'adr' | 'ux_decision' | 'local_trace' | 'po_feedback'
    status TEXT NOT NULL DEFAULT 'accepted', -- 'proposed' | 'accepted' | 'superseded' | 'rejected'
    context TEXT NOT NULL,             -- Motivo declarado
    decision TEXT NOT NULL,            -- La decisión técnica o de diseño
    consequences TEXT,
    author_type TEXT NOT NULL,         -- 'agent' | 'human_po'
    author_id TEXT NOT NULL,           -- Agent ID or user name
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- 7. Registro de FinOps / Tokens Reales
CREATE TABLE token_metrics (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    sprint_id TEXT REFERENCES sprints(id) ON DELETE SET NULL,
    story_id TEXT REFERENCES stories(id) ON DELETE SET NULL,
    agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    prompt_tokens INTEGER NOT NULL,
    completion_tokens INTEGER NOT NULL,
    cached_tokens INTEGER DEFAULT 0,
    total_tokens INTEGER NOT NULL,
    cost_usd REAL NOT NULL,
    phase TEXT NOT NULL,               -- 'brainstorm' | 'draft_spec' | 'review' | 'implementation' | 'test'
    timestamp TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- 8. Tarifas de Modelos para Cálculo Automático de Costos
CREATE TABLE model_pricing (
    id TEXT PRIMARY KEY,               -- e.g. 'anthropic:claude-3.5-sonnet'
    provider TEXT NOT NULL,
    model_name TEXT NOT NULL,
    prompt_cost_per_1m REAL NOT NULL,  -- USD por 1M tokens de entrada
    completion_cost_per_1m REAL NOT NULL, -- USD por 1M tokens de salida
    cached_cost_per_1m REAL DEFAULT 0.0,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(provider, model_name)
);
```

---

## 2. Índices de Rendimiento
- `CREATE INDEX idx_stories_sprint_status ON stories(sprint_id, status);`
- `CREATE INDEX idx_stories_project ON stories(project_id);`
- `CREATE INDEX idx_sprints_project ON sprints(project_id);`
- `CREATE INDEX idx_tasks_story ON tasks(story_id);`
- `CREATE INDEX idx_token_metrics_sprint_agent ON token_metrics(sprint_id, agent_id);`
- `CREATE INDEX idx_decisions_project ON decisions(project_id, category);`

## Tablas y columnas añadidas tras la versión inicial

| Tabla / columna | Propósito |
|---|---|
| `sprint_deliverables` | Entregables de la Sprint Review por sprint (título, qué evaluar, cómo probar, resultado esperado, historias vinculadas). |
| `story_state_transitions` + triggers `trg_story_transition_*` | Registro automático de cada cambio de estado de una historia. Base de lead/cycle time, burndown, CFD y control chart. |
| `project_repositories.routing_keywords` | Palabras clave (separadas por comas) que envían historias a ese repo. |
| `project_repositories.is_default_route` | Repo de reserva cuando ninguna regla de enrutado da señal (uno por proyecto). |
| `project_repositories.test_instructions` | Cómo verificar cambios en ese repo; se añade a los prompts de desarrollador y QA. `{story_branch}` se sustituye por la rama de la historia. |
| `project_repositories.local_files` | Archivos ignorados por git (uno por línea) que se copian de la carpeta principal al worktree de cada historia. |
| `project_repositories.verify_command` | Comando del gate de verificación que se ejecuta antes de QA (exit 0 = pasa; vacío = sin gate). |
| `users` | Personas: usuario único (sin distinguir mayúsculas), hash Argon2id, rol (`admin`, `product_owner`, `member`, `viewer`), activo, contraseña temporal. `id` = id del agente humano que la representa. |
| `user_sessions` | Sesiones de la UI: SHA-256 del token de la cookie, caducidad por inactividad y absoluta. |
| `user_recovery_codes` | Códigos de recuperación de un solo uso por usuario (solo el SHA-256). |
| `api_tokens` | Tokens de API con nombre por usuario: SHA-256, prefijo visible, último uso, revocación. |
| `story_git.verified_commit` | Último commit de la historia que pasó la verificación; evita repetir el build. |
| `project_repositories.agent_timeout_minutes` | Presupuesto del turno de dev/QA en ese repo (NULL = 10 min + 10 de gracia); también fija el máximo de un comando Bash del agente. |
| `project_invariants.status = 'draft'` | Propuestas de invariantes del agente Architect, pendientes de activación por el PO. |
| `daemon_state.autonomy_scope`, `daemon_state.target_project_id` | Alcance de la autonomía (global o un proyecto). |
