# OrqestrAI — Arquitectura del Harness de Ingeniería con Agentes (Iteración 2)

> **Documento:** `docs/designs/agentic-engineering-harness-v2.md`  
> **Revisión de:** la revisión de ingeniería de agentes y el plan de implementación internos (no publicados)  
> **Estado:** Especificación Arquitectónica Formal (Propuesta para Aprobación)  
> **Fecha:** 24 de Noviembre de 2026  
> **Área:** Core Runtime, Protocolo de Contención, TCB, Verificación y Gobernanza de Autonomía  

---

## 0. Resumen Ejecutivo y Corrección de Fundamentos

### 0.1. Objetivo Reenfocado
Se elimina la promesa ilusoria de "imposibilidad física universal de cometer errores" (ninguna verificación puede prevenir una especificación de negocio equivocada). El objetivo formal de OrqestrAI se redefine como:

> **Objetivo:** *Reducir progresivamente el espacio de soluciones incorrectas y garantizar el cumplimiento de invariantes explícitos, bajo condiciones verificables, aislamiento riguroso y políticas de ejecución deterministas.*

### 0.2. Diagnóstico del Estado Real del Repositorio (Existente vs Nuevo)

Antes de proponer abstracciones, se auditaron las tablas, modelos y módulos reales de `orqestrai`:

| Dominio | Componente en el Repositorio Actual | Estado Real en Código | Brecha / Modificación Requerida |
|---|---|---|---|
| **Aislamiento & Leases** | `agent_leases` (SQLite), `git_flow.rs` | **Existente** (controla worktree, rama, generación, expires_at y heartbeat). | Falta aislar procesos y credenciales más allá del worktree Git (sandbox). |
| **Contexto Stateless** | `context_manifests` (SQLite) | **Existente** (`policy_version`, `input_digest`, snapshots L0/L1 en JSON). | Se debe convertir en el **Execution Context Manifest** inmutable con revocación en vuelo. |
| **Contratos** | `contracts` (SQLite) | **Existente** (almacena OpenAPI, TS types y JSON schema aprobados con digest). | Debe integrarse al **Constraint IR** multilingüe y a los Feature Maps. |
| **Gobernanza Git & QA** | `src/runner/scrum_guard.rs`, `src/runner/git_flow.rs` | **Existente** (evalúa `verdicts`, worktrees, DoR, DoD). | Actualmente confía en el reporte del agente; requiere el **Independent Verification Runner**. |
| **Concurrencia** | `stories_next` en `src/mcp/mod.rs` | **Existente** (permite tomar historias asignadas). | Asignación laxa; falta el **Concurrency Policy Engine** (fencing tokens y leases estrictos). |
| **Análisis Estático** | Inexistente en el core de Rust. | **Nuevo** | Crear `src/containment/static_analysis/` con adaptadores por lenguaje. |
| **Evidence Registry** | Inexistente (solo logs en texto). | **Nuevo** | Crear `evidence_attestations` certificadas por el ejecutor independiente. |
| **Regression Learning** | Inexistente formalmente. | **Nuevo** | Conectar observaciones del PO a generación de pruebas en rojo y propuestas de reglas AST. |

---

## 1. Topología de Tres Dominios y Trusted Computing Base (TCB)

```text
┌────────────────────────────────────────────────────────────────────────┐
│                   DOMINIO 1: ORQESTRAI CORE (TCB)                      │
│  - Orquestación y Máquina de Estados (SQLite WAL)                      │
│  - Capability Manager & Policy Registry (Inmutable para agentes)       │
│  - Concurrency Policy Engine (Leases, Fencing Tokens, WIP limits)       │
│  - Independent Verification Runner (Ejecutor aislado en host)          │
│  - Evidence Attestation & Quality Gate Evaluator                       │
└───────────────────┬────────────────────────────────┬───────────────────┘
                    │                                │
                    ▼                                ▼
┌─────────────────────────────────────┐  ┌───────────────────────────────┐
│ DOMINIO 2: PROJECT HARNESS          │  │ DOMINIO 3: UNTRUSTED AGENT    │
│ - Project Capability Discovery      │  │             SWARM             │
│ - Constraint IR & Language Adapters │  │ - Agentes en Git Worktrees    │
│   (Rust, TS, Go, Python, Swift)     │  │   aislados                    │
│ - Invariant Registry & Feature Maps │  │ - Sesiones Stateless Run      │
│ - Protected Oracles & Baseline Lints│  │ - Sin acceso a credenciales   │
│ - Regression Learning Engine        │  │   del verificador ni TCB      │
└─────────────────────────────────────┘  └───────────────────────────────┘
```

### 1.1. Principio del TCB Mínimo y Protegido
El agente desarrollador **nunca controla el mecanismo que evalúa su trabajo**:
1. **Inmutabilidad de Pruebas de Aceptación:** El worktree del agente no tiene permisos de escritura sobre los archivos de prueba definidos en el contrato de la historia (`protected_oracles`).
2. **Entorno de Verificación Independiente:** Las pruebas y linters finales no se ejecutan dentro de la sesión interactiva del agente. Al llamar a `stories_submit_review`, el **OrqestrAI Core** toma el hash del commit del agente y lo compila/evalúa en un runner independiente fuera del alcance del LLM.
3. **Autenticidad de Evidencias:** No se aceptan hashes ni logs enviados por el agente como texto. La evidencia es generada, capturada y firmada directamente por el runner de verificación del Core.

---

## 2. Stateless Run & Execution Context Manifest

Para erradicar la degradación conversacional y la saturación de contexto (*prose bloat*), cada tarea de un agente se ejecuta como un **Stateless Run**:
- Cero memoria de conversaciones previas.
- Identidad, permisos y conocimiento recuperados determinísticamente mediante un manifest inmutable.

```mermaid
sequenceDiagram
    autonumber
    participant D as OrqestrAI Dispatcher
    participant CM as Context Manifest Engine
    participant A as Agent (Stateless Session)
    participant VR as Independent Verifier

    D->>CM: Generar Execution Context Manifest (Commit base, Políticas, Invariantes)
    CM-->>D: Manifest Digest & Fencing Token
    D->>A: Inicializar Sesión Stateless con Token & Workspace
    Note over A: Ejecución de código dentro de límites AST
    A->>D: stories_submit_review(commit_hash)
    D->>VR: Ejecutar suite protegida en commit_hash
    VR-->>D: Evidence Attestation (Logs, Métricas, Exit Codes)
    D->>D: Evaluar Quality Gates & Trust Risk
```

### Esquema del Context Manifest (`src/runner/mod.rs` & SQLite)
Aprovechando la tabla existente `context_manifests`, se expande para fijar la versión exacta de políticas:
* `story_id`, `agent_id`, `generation`.
* `fencing_token`: Entero monotónicamente creciente ligado al lease.
* `base_commit_hash`: Commit limpio desde el que partió el agente.
* `policy_version`: Versión inmutable de las reglas estáticas activas.
* `protected_oracle_hashes`: SHA-256 de los tests de aceptación que el agente no puede modificar.

---

## 3. Las Cinco Capas de Contención

```mermaid
flowchart BT
    L5["5. Humano: Risk-Based Authorization (A0-A5), Excepciones & Intención"] --> L4["4. Texto: Knowledge Graph Estructurado, Versionado & Snapshot"]
    L4 --> L3["3. Verificación: Oráculos Protegidos, Feature Maps & Evidencias"]
    L3 --> L2["2. Análisis Estático: 6 Categorías, Baselines & AST Adapters"]
    L2 --> L1["1. Base de Código: Typestates, Smart Constructors & Caminos Obligatorios"]

    style L1 fill:#064e3b,stroke:#059669,color:#fff
    style L2 fill:#1e3a5f,stroke:#2563eb,color:#fff
    style L3 fill:#78350f,stroke:#d97706,color:#fff
    style L4 fill:#4c1d95,stroke:#7c3aed,color:#fff
    style L5 fill:#831843,stroke:#db2777,color:#fff
```

### 3.1. Capa 1: Base de Código (Garantías por Construcción)
No asumimos falsas promesas del compilador (ej. `pub(crate)` no evita dependencias circulares, ni `u32` evita bugs lógicos). Implementamos patrones rigurosos adaptados a cada lenguaje:
* **Typestate Pattern:** Objetos cuyas transiciones de estado solo compilan si se ejecutan en orden legal (ej. `DraftStory -> RefinedStory -> CommittedStory`).
* **Smart Constructors:** Instanciación privada donde la única forma de construir una entidad es mediante una función que valida invariantes y devuelve `Result<T, InvariantViolation>`.
* **Caminos Canónicos Obligatorios:** Las operaciones sensibles (acceso a DB, mutación de estado, llamadas externas) exigen un token de capacidad (`CapabilityToken`) no falsificable.

### 3.2. Capa 2: Análisis Estático (Motor de Políticas Multilingüe)
El Core no asume un linter universal. Utiliza **Project Capability Discovery** para detectar qué herramientas existen en el repositorio del proyecto:
* **Rust:** `cargo clippy`, `cargo-deny` (licencias/dependencias), `cargo-geiger` (unsafe).
* **TypeScript:** `eslint`, `tsc --noEmit`, linters de arquitectura (import boundaries).
* **Python:** `ruff`, `mypy --strict`, `bandit`.
* **Swift / iOS:** `swiftlint --strict`, analizador estático de Xcode.

#### Manejo de Severidades y Baselines:
* **Critical / Error:** Bloquea la admisión a review.
* **Warning:** Se evalúa contra la política del proyecto.
* **Baseline de Deuda Técnica:** No se exige refactorizar código legacy de golpe. Se congela un *baseline digest*. El agente tiene prohibido **incrementar** la deuda técnica preexistente.

### 3.3. Capa 3: Verificación (Oráculos Protegidos y Feature Maps)
* **Feature Map Registry:** Cada funcionalidad está vinculada bidireccionalmente a:
  $$\text{Feature ID} \longleftrightarrow \text{Criterio de Aceptación} \longleftrightarrow \text{Oráculo Protegido} \longleftrightarrow \text{Evidencia}$$
* **Pruebas de Propiedades y Fuzzing:** No solo pruebas de ejemplos fijos (*golden tests*), sino validación de invariantes sobre rangos amplios de entrada.
* **Mutation Testing Consciente:** No como rechazo ciego de cada mutación, sino como indicador de mutantes sobrevivientes en lógica crítica.

### 3.4. Capa 4: Texto y Engineering Knowledge Graph
Se erradica la dependencia exclusiva en búsquedas vectoriales (que son probabilísticas y pueden omitir reglas obligatorias):
* **Recuperación Determinista:** Las políticas e invariantes vinculados a la historia se inyectan obligatoriamente en el manifest antes de cualquier búsqueda.
* **Modelo Lógico de Grafo:** Relaciones formales en SQLite (`decisions`, `invariants`, `requirements`, `skills`). Cada entrada cuenta con procedencia, autoridad, versión y estado de mecanización.

### 3.5. Capa 5: Humano — Risk-Based Authorization Engine
Se sustituye la supervisión rutinaria de PRs por niveles de riesgo explícitos:

| Nivel de Riesgo | Ámbito de Cambio | Criterio de Verificación Requerido | Autorización Requerida |
|---|---|---|---|
| **A0** | Inspección, auditoría, lectura | Permiso de lectura verificado | Automática |
| **A1** | Cambios locales reversibles (docs, typos) | Linter en verde | Automática |
| **A2** | Funcionalidad rutinaria con oráculos | Oráculos al 100%, AVR $\ge 2.0$, 0 warnings | **Autonomous Merge** |
| **A3** | Cambio arquitectónico o nuevas dependencias | Impacto analizado, Guardrails OK | Tech Lead / Architect Agent |
| **A4** | Cambios de seguridad, auth o pagos | Oráculos específicos + revisión estática | **Product Owner Humano** |
| **A5** | Migraciones de DB destructivas | Plan de rollback verificado | **Doble confirmación PO** |

---

## 4. Constraint Engineering Engine e Invariant IR

En lugar de prometer un "compilador universal" de texto libre a código, diseñamos un **Constraint IR** estructurado para familias conocidas de invariantes:

```yaml
# Representación Intermedia de Invariante (Constraint IR)
id: "audio.zero_blocking_io"
project_id: "proj-demo"
domain: "audio_pipeline"
severity: "critical"
authority: "Architect (ADR-004)"
scope: "src/audio/**"
condition: "async_execution_only"
enforcement:
  - layer: "l1_code"
    mechanism: "typestate_nonblocking_stream"
  - layer: "l2_static"
    mechanism: "clippy_disallowed_methods"
    rule: "std::thread::sleep, std::net::TcpStream"
  - layer: "l3_verification"
    mechanism: "latency_benchmark_p99"
    threshold_ms: 15
```

---

## 5. Concurrency Policy Engine & Aclaración de WIP

Para resolver la contradicción entre paralelismo de enjambres y límites de trabajo:
1. **WIP Limit = 1 por Agente:** Un agente individual solo puede operar en 1 tarea a la vez para evitar dispersión de contexto y pérdida de leases.
2. **Paralelismo a Nivel de Enjambre (Swarm):** Múltiples agentes pueden trabajar en paralelo en diferentes historias del mismo sprint, cada uno en su propio Git Worktree aislado.
3. **Fencing Tokens:** Cada lease (`agent_leases`) incrementa un contador de generación. Si una operación llega de un agente cuyo lease expiró o fue cancelado por el supervisor, la base de datos rechaza la mutación mediante verificación de fencing token.

---

## 6. Regression Learning: El Ciclo de Vida del Error

```mermaid
flowchart TD
    PO[Observación del PO en Sprint Review / Bug] --> RCA[Análisis Causa Raíz: Architect]
    RCA --> IR[Definición de Invariante Violado en Constraint IR]
    IR --> T3[Generación de Failing Oracle en Rojo]
    T3 --> T2[Evaluación: ¿Es traducible a regla AST / Linter?]
    T2 -- Sí --> AST[Regla de Análisis Estático Local]
    T2 -- No --> V3[Suite de Regresión Permanente]
    AST --> L1[Refactorización a Tipos en Próximo Refactor]
    V3 --> L1
```

* Las observaciones humanas nunca se desechan ni se quedan como texto muerto en un chat.
* Si el PO reporta un fallo, el sistema crea inmediatamente un test en rojo. La historia de corrección solo alcanza `done` cuando el test pasa a verde y la regla queda fijada en el harness de regresión.

---

## 7. Plan de Implementación por Etapas Arquitectónicas

```mermaid
flowchart LR
    E0["Etapa 0: TCB & Stateless Run"] --> E1["Etapa 1: Capability Discovery"]
    E1 --> E2["Etapa 2: Invariant Registry & IR"]
    E2 --> E3["Etapa 3: Static Analysis Engine"]
    E3 --> E4["Etapa 4: Independent Verification"]
    E4 --> E5["Etapa 5: Knowledge Graph & Regression"]
    E5 --> E6["Etapa 6: Risk-Based Autonomous Merge"]
```

### Detalle de las Etapas:

* **Etapa 0: Fundamentos de Confianza, TCB y Stateless Run**
  - Robustecer `agent_leases` con fencing tokens y timeout activo.
  - Asegurar inmutabilidad del `context_manifests` para ejecuciones reproducibles.
  - Bloqueo estricto de WIP = 1 por agente en `src/mcp/mod.rs`.
* **Etapa 1: Discovery y Modelado de Capacidades del Proyecto**
  - Módulo `src/harness/discovery.rs` para detectar linters, compilers y test suites reales en el repo destino.
* **Etapa 2: Invariant Registry y Policy Representation**
  - Tablas SQLite `project_invariants` y `project_policies`.
  - Definición del esquema `Constraint IR` (YAML/JSON).
* **Etapa 3: Motor de Análisis Estático y Control de Baselines**
  - Adaptadores locales (`clippy`, `eslint`, `swiftlint`, `ruff`).
  - Validación de baselines para permitir deuda técnica preexistente sin permitir incrementos.
* **Etapa 4: Verificación Independiente y Evidence Attestation**
  - `IndependentVerificationRunner`: ejecución fuera del control del agente.
  - Certificación de procedencia y guardado en `evidence_attestations`.
* **Etapa 5: Engineering Knowledge Graph y Regression Learning**
  - Enlace de decisiones, invariantes y requisitos.
  - Generador de *Failing Oracles* desde feedback en `ReviewsView.svelte`.
* **Etapa 6: Risk-Based Authorization y Autonomous Merge**
  - Motor de niveles A0-A5.
  - Merge queue automatizada en `src/runner/git_flow.rs` para historias A2 verificadas al 100%.

---

## 8. Criterios de Aceptación Verificables del Harness

1. **Anti-Tampering:** Un agente que intente modificar el archivo de oráculos de prueba protegidos ve su PR rechazado mecánicamente por el TCB.
2. **Stateless Replay:** Cualquier ejecución previa puede ser re-ejecutada de manera determinista utilizando únicamente su `context_manifest` y commit hash base.
3. **Fencing Protection:** Si un lease expira mientras un agente está calculando, cualquier intento posterior de escribir en la base de datos devuelve error de lease caducado.
4. **Zero-Slop Merge Gate:** Ninguna historia puede integrarse a `main` sin evidencias firmadas por el runner independiente que cumplan con la política del proyecto.
5. **No Regressions Escaped:** Todo fallo reportado por el PO genera un test ejecutable registrado en el Feature Map.
