# OrqestrAI — Especificación de Arquitectura de Sistema (EGM Spec)

> **Documento:** `docs/designs/architecture.md`  
> **Rol EGM:** The Elephant (Memoria profunda y especificación técnica)  
> **Estado:** Borrador de diseño arquitectónico v1.0  
> **Fecha:** 12 de Noviembre de 2026  
> **Objetivo:** Definir la topología de software, contratos de datos, infraestructura ligera y directrices para OrqestrAI.

---

## 1. Visión y Principios del Sistema

OrqestrAI es una plataforma self-hosted de orquestación de ingeniería asistida por agentes autónomos y supervisada por un Product Owner (PO) humano.

### Principios Fundamentales
1. **Ultra-Bajo Consumo (Hardware & Software):** Diseñado para equipos de bajo consumo, como una Raspberry Pi (ARM64), y para máquinas de desarrollo. Consumo en reposo < 30 MB RAM.
2. **Binario Único Autocontenido:** Backend en **Rust** (Axum + SQLite embebido) que además sirve el frontend compilado (Svelte 5) mediante `rust-embed`. Cero dependencias externas para ejecución.
3. **Control Estricto de Tokens (AI FinOps):** Desacoplar Story Points (esfuerzo de negocio) de Tokens/Costos de API. Payloads mínimos en MCP.
4. **Gobernanza de Memoria Escalonada:** L0 (IDs/resumen) -> L1 (decisión/motivo) -> L2 (evidencia/PR completa bajo demanda). Evitar contaminación de contexto.
5. **Dogfooding & EGM (Elephant-Goldfish Model):** El diseño y validación de requerimientos se realiza mediante el ciclo Elephant (Drafting) -> Goldfish (Blind Review) -> Scrum Master (Breakdown) antes de programar.
6. **Contención Mecánica y Harness Anti-Slop (Tesis Lauren Tan):** Erradicación de la dependencia en instrucciones textuales o regaños en prosa (*prose-heavy prompts*). La confiabilidad se asegura mediante la Pirámide Invertida de la Confianza: restricciones duras en el compilador/AST, contratos de espacio negativo, oráculos deterministas de verificación (80% del presupuesto de cómputo/tokens en verificación vs 20% en generación - AVR) y poda continua del sustrato de código (*Software Gardening*). Véase [deterministic-containment.md](deterministic-containment.md).

---

## 2. Topología de Componentes

```text
┌────────────────────────────────────────────────────────────────────────┐
│                        OrqestrAI Single Binary                         │
│                                                                        │
│  ┌───────────────────────────────┐  ┌───────────────────────────────┐  │
│  │   Axum Web Server (HTTP/SSE)  │  │   OrqestrAI MCP Server        │  │
│  │   - REST API                  │  │   (JSON-RPC over HTTP/SSE/    │  │
│  │   - Realtime Events (SSE)     │  │    stdio)                     │  │
│  │   - Embedded Svelte 5 Assets  │  │   - projects, sprints, tasks  │  │
│  │     (HTML, CSS, JS)           │  │   - decisions, tokens, egm    │  │
│  └──────────────┬────────────────┘  └───────────────┬───────────────┘  │
│                 │                                   │                  │
│                 ▼                                   ▼                  │
│  ┌──────────────────────────────────────────────────────────────────┐  │
│  │                    Core Domain & Service Layer                   │  │
│  └──────────────────────────────────┬───────────────────────────────┘  │
│                                     │                                  │
│                                     ▼                                  │
│  ┌──────────────────────────────────────────────────────────────────┐  │
│  │            SQLite Database (WAL Mode + Memory Caches)            │  │
│  │  - projects, sprints, stories, tasks, agents, decisions, tokens  │  │
│  └──────────────────────────────────────────────────────────────────┘  │
└────────────────────────────────────────────────────────────────────────┘
          ▲                                             ▲
          │ HTTP / SSE                                  │ MCP Protocol
          ▼                                             ▼
┌──────────────────┐                         ┌───────────────────────┐
│   Web Browser    │                         │   Cualquier Agente    │
│ (Svelte 5 SPA)   │                         │ (Claude Code, Gemini, │
│ Themes: Deep /   │                         │  Cursor, Antigravity) │
│ Midnight / Light │                         └───────────────────────┘
└──────────────────┘
```

---

## 3. Decisiones Tecnológicas

### 3.1 Backend: Rust (Axum + SQLx)
- **Framework Web:** `axum` (Tokio runtime). Máxima velocidad, consumo mínimo de CPU/RAM, tipado estricto.
- **Base de Datos:** SQLite embebido con **`sqlx`** (features: `sqlite`, `runtime-tokio-rustls`, `migrate`). Manejo asíncrono nativo mediante `SqlitePool` sin bloquear el loop de Tokio.
- **Configuración SQLite (Pragmas obligatorios al inicializar pool):**
  ```sql
  PRAGMA journal_mode = WAL;
  PRAGMA synchronous = NORMAL;
  PRAGMA foreign_keys = ON;
  PRAGMA busy_timeout = 5000;
  ```
- **CLI y Separación de Modos de Ejecución (Higiene de Stdout para MCP):**
  - `orqestrai serve --port 3000`: Modo servidor web con API REST, SSE para eventos en tiempo real y UI embebida. Logs estándar vía `tracing_subscriber` a stdout/stderr.
  - `orqestrai mcp --stdio`: Modo cliente MCP puro para conectarse a herramientas como Claude Code o Cursor. **Los logs de diagnóstico se dirigen exclusivamente a `stderr`** para mantener limpio el stream JSON-RPC en `stdout`.
- **Empaquetado Frontend:** `rust-embed` para compilar los archivos de Svelte 5 (`frontend/dist/`) dentro del binario. Para permitir compilación independiente del backend (Tarea #10 antes de #12), se provee un placeholder estático `frontend/dist/index.html` en el repositorio.

### 3.2 Frontend: Svelte 5 + Tailwind CSS (Theming Semántico)
- **Framework UI:** **Svelte 5 (Runes)**. No utiliza Virtual DOM, compilando a JavaScript plano reactivo. Bundle final < 50 KB comprimido.
- **Sistema de Temas:**
  - Variables semánticas CSS aplicadas en el elemento raíz `<html>` con clases (`theme-deep`, `theme-midnight`, `theme-light`).
  - Paleta base:
    * `--bg-app`: `#090d16` (Deep Dark) / `#000000` (Midnight) / `#f8fafc` (Light)
    * `--bg-surface`: `#0f172a` / `#0a0a0a` / `#ffffff`
    * `--bg-card`: `#131d31` / `#121212` / `#f1f5f9`
    * `--accent-cyan`: `#06b6d4` / `#22d3ee`
    * `--accent-green`: `#10b981`
    * `--text-primary`: `#f8fafc` / `#0f172a`
    * `--text-muted`: `#64748b`
- **Componentes Clave (fieles a la maqueta de referencia):**
  1. *Sprint Board View:* Columnas (Backlog, Ready, In Progress, Review, QA, Done) con tarjetas interactivas que reflejan SP, tokens estimados y responsable.
  2. *Top KPIs Bar:* Capacidad, Story Points, Tokens consumidos/estimados, Costo acumulado en USD, Bloqueos y Velocity.
  3. *AI Engineering Team Panel:* Estado en vivo de Scrum Master, Architect, Tech Lead, Devs y QA, con indicación del modelo LLM configurado.
  4. *Decision & Review Panel:* Registro de feedback del PO humano y seguimiento hasta historias derivadas.
  5. *Memory & Experience Panel:* ADRs, preguntas arquitectónicas y lecciones aprendidas.
  6. *Cost Analytics:* Gráfico comparativo de consumo de tokens y costo por rol y por historia.

---

## 4. Flujo EGM (Elephant-Goldfish Model) en OrqestrAI

1. **Ideación (PO Humano):** El PO introduce una necesidad u objetivo de negocio en lenguaje común.
2. **The Elephant (Arquitecto / Lead):**
   - Carga el contexto existente de arquitectura, modelos y ADRs.
   - Genera el borrador técnico de la especificación y desglosa épicas/historias candidatas.
3. **The Goldfish (Revisores Ciegos sin contexto previo):**
   - Instancias efímeras de agentes que leen *únicamente* la especificación redactada.
   - Evalúan: completitud de criterios de aceptación, riesgos no contemplados, costo desmedido y ambigüedades.
4. **The Resolution & Backlog Breakdown (Scrum Master):**
   - Se ajusta la especificación con base en las observaciones válidas.
   - Se crean formalmente las Historias de Usuario con estimación de puntos de historia y presupuesto de tokens.
   - Se envía la propuesta a la cola de aprobación del PO.

---

## 5. Interoperabilidad con otros gestores de tareas

OrqestrAI expone su propio servidor MCP (`orqestrai mcp`), así que cualquier herramienta con un cliente MCP o acceso a la API REST puede importar o sincronizar tareas: se leen del sistema de origen y se crean como historias con `POST /api/stories` o con las herramientas `stories.*` del MCP.
