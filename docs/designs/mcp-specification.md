# OrqestrAI — Especificación del Servidor MCP

> **Documento:** `docs/designs/mcp-specification.md`  
> **Rol EGM:** The Elephant  
> **Protocolo:** Model Context Protocol (JSON-RPC 2.0 sobre Stdio & HTTP/SSE)  
> **Estado:** Borrador v1.0

---

## 1. Principios de Diseño de Herramientas MCP en OrqestrAI

1. **Payloads Mínimos (L0/L1):** Por defecto, las listas devuelven solo identificadores, títulos, estados y métricas clave. Solo las llamadas `*.get` devuelven la descripción completa y criterios de aceptación (L2).
2. **Idempotencia:** Las herramientas de actualización o registro no duplican registros si se reintentan con el mismo identificador o contexto.
3. **Imputación de Costos Obligatoria:** Cada acción que consuma cómputo o tokens reporta métricas para mantener el panel FinOps actualizado.

---

## 2. Catálogo de Herramientas Iniciales

### 2.1 Proyectos y Sprints
* `projects.list()`: Lista los proyectos registrados (id, name, slug, active_sprint_id).
* `projects.get(project_id: string)`: Devuelve el detalle del proyecto, configuración de metodología y equipo de agentes.
* `sprints.get_current(project_id: string)`: Devuelve el sprint activo con sus KPIs (capacidad, SP, tokens, costo, bloqueos).

### 2.2 Historias y Backlog
* `stories.list(project_id: string, sprint_id?: string, status?: string)`: Lista historias filtradas con resumen L0 (id, title, status, story_points, estimated_tokens, assigned_agent).
* `stories.get(story_id: string)`: Devuelve detalle L2 (descripción completa, criterios de aceptación DoD, tareas hijas, historial de decisiones).
* `stories.create(project_id: string, title: string, story_points: number, estimated_tokens: number, sprint_id?: string, tags?: string[])`: Propone una nueva historia en el backlog o en un sprint específico.
* `stories.update_status(story_id: string, new_status: string, reason?: string)`: Mueve la historia entre columnas (`ready`, `in_progress`, `review`, `qa`, `done`).

### 2.3 Decisiones & ADRs
* `decisions.record(project_id: string, title: string, category: string, context: string, decision: string, consequences?: string, story_id?: string)`: Registra una decisión técnica formal o feedback del PO.
* `decisions.list(project_id: string, category?: string)`: Consulta decisiones relevantes sin saturar el contexto.

### 2.4 AI FinOps
* `finops.log_tokens(project_id: string, sprint_id: string, story_id: string, agent_id: string, prompt_tokens: number, completion_tokens: number, phase: string)`: Registra el consumo de tokens y calcula el costo según tarifa de modelo.
* `finops.get_summary(sprint_id: string)`: Obtiene el desglose agrupado por rol y por historia para alimentar el gráfico del dashboard.

### 2.5 EGM Integration (Elephant & Goldfish)
* `egm.trigger_blind_review(story_id: string)`: Dispara una revisión ciega aislada (Goldfish) sobre los criterios de aceptación y riesgos de una historia antes de moverla a `ready`.

## 3. Gobernanza por rol (implementación actual)

Los nombres reales de las herramientas usan guion bajo (`stories_next`, `invariants_list`…). Cada proceso
`orqestrai mcp --role <rol>` solo expone y ejecuta las herramientas permitidas para su rol (`project_roles.allowed_tools_json`);
cualquier otra llamada devuelve *Acceso Denegado*. Un proceso sin `--role` tiene acceso a todas.

### 3.1 Invariantes y evidencia

| Herramienta | Roles | Qué hace |
|---|---|---|
| `invariants_list(project_id, status?)` | architect, qa, tech_lead, developer | Lista invariantes. `status`: `active` (por defecto), `draft` (propuestas pendientes), `deprecated`, `superseded` o `all`. |
| `invariants_propose(project_id, title, condition, description?, severity?, domain?, scope?, agent_id?)` | architect | Crea una **propuesta** (`draft`) y notifica al PO. No tiene efecto hasta que el PO la activa en la UI. |
| `evidence_get(story_id)` | architect, qa, tech_lead | Evidencias de verificación registradas para una historia. |

Ningún agente puede activar, editar ni retirar invariantes: eso se hace en la UI o con la API REST
(`POST /api/projects/{id}/invariants`, `PATCH /api/projects/{id}/invariants/{inv}` con `{"status": "active" | "deprecated"}`).

### 3.2 Invariantes en el flujo de trabajo

- `stories_next` incluye `invariants` (los activos del proyecto) junto a la historia asignada y sus subtareas.
- El runner autónomo inyecta los activos en el prompt del desarrollador y en la auditoría de QA. QA rechaza
  si se incumple uno `critical` o `error`.

### 3.3 Dependencias entre historias

| Herramienta | Roles | Qué hace |
|---|---|---|
| `dependencies_list(project_id, story_id?)` | architect, tech_lead, qa, developer | Dependencias del proyecto (o de una historia), con títulos y estado del prerrequisito. |
| `dependencies_add(project_id, prerequisite_story_id, dependent_story_id, condition_kind?, reason?, agent_id?)` | architect, tech_lead | `dependent` espera a `prerequisite`. Rechaza ciclos (también indirectos), duplicados y dependencias entre proyectos. |
| `dependencies_remove(project_id, dependency_id, reason?, agent_id?)` | architect, tech_lead | Quita una dependencia. |

Cada alta o baja queda registrada como decisión (`local_trace`) con el motivo y el agente.

### 3.4 Sprint Planning

| Herramienta | Roles | Qué hace |
|---|---|---|
| `planning_request(story_id, agent_id?)` | architect, tech_lead | Encola el desglose de la historia por el agente Tech Lead. Solo historias sin tareas, no asignadas a personas y sin dependencias pendientes; si no, devuelve el motivo. El hub procesa la cola de una en una sobre la rama del sprint. |

El desglose en tareas lo hace el agente Tech Lead (runner, `planning_request`, o `POST /api/stories/{id}/plan` / `POST /api/sprints/{id}/plan`, que encolan en `planning_requests`).
Con el tag `revisar-plan`, la historia no arranca hasta que alguien añade `plan-aprobado` (el Architect puede hacerlo con
`stories_update`).

### 3.5 Después de actualizar

Los procesos `orqestrai mcp` cargan el binario al arrancar. Tras actualizar OrqestrAI hay que reiniciar los clientes
(Claude Code/Desktop, Cursor, Antigravity) para que lancen procesos nuevos con las herramientas y permisos actuales.
