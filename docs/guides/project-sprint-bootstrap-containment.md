# Guía Operativa: Inicio de Proyectos y Sprints bajo el Harness de Contención Determinista (Lauren Tan v2)

> **Documento:** `docs/guides/project-sprint-bootstrap-containment.md`  
> **Audiencia:** Product Owners (Humanos), Architect Agents, Tech Leads y Desarrolladores  
> **Propósito:** Procedimiento paso a paso para inicializar un nuevo proyecto y arrancar un sprint en OrqestrAI aplicando las cinco capas de contención mecánica, invariantes de espacio negativo, oráculos protegidos y verificación independiente.

---

## 1. Visión General del Flujo

```mermaid
flowchart TD
    subgraph P1["Paso 1: Alta y Capability Discovery"]
        A[Crear Proyecto en OrqestrAI] --> B[Vincular Repositorio Local]
        B --> C[ProjectCapabilityDiscovery automático]
    end

    subgraph P2["Paso 2: Definición de Invariantes y Espacio Negativo"]
        C --> D[Architect / PO registran Invariantes]
        D --> E[Constraint IR: Reglas AST, Linter y Tipos]
    end

    subgraph P3["Paso 3: Refinamiento y Feature Maps"]
        E --> F[Crear Historias con Criterios Técnicos]
        F --> G[Vincular Feature Maps con Oráculos Protegidos]
    end

    subgraph P4["Paso 4: Activación de Sprint y Stateless Runs"]
        G --> H[Activar Sprint]
        H --> I[Agente invoca stories_next: WIP=1 estricto]
        I --> J[Ejecución de código en Worktree aislado]
    end

    subgraph P5["Paso 5: Compuerta TCB y Sprint Review"]
        J --> K[stories_submit_review]
        K --> L{TCB Gate: Linter & Tests independientes}
        L -- Falla --> J
        L -- Pasa --> M[Review / QA / PO Sensorial]
        M -- Observación PO --> N[Generación de Failing Oracle en Rojo]
        N --> J
        M -- Aprobado --> O[Autonomous Merge / Done]
    end
```

---

## 2. Paso a Paso: Cómo Inicializar un Proyecto

### 2.1. Crear el Proyecto y Vincular el Repositorio
1. **Crear el proyecto en la UI o vía API REST:**
   ```bash
   curl -X POST http://localhost:3000/api/projects \
     -H "Content-Type: application/json" \
     -d '{
       "name": "Mi Nuevo Proyecto",
       "description": "Sistema con contención determinista",
       "methodology": "Scrum"
     }'
   ```
2. **Vincular el repositorio local del código fuente:**
   ```bash
   curl -X POST http://localhost:3000/api/projects/<project_id>/repositories \
     -H "Content-Type: application/json" \
     -d '{
       "name": "core-backend",
       "local_path": "/ruta/absoluta/a/mi-proyecto",
       "default_branch": "main",
       "stack": "Rust"
     }'
   ```
3. **Capability Discovery Automático:**
   El módulo `ProjectCapabilityDiscovery` de OrqestrAI detectará de inmediato los archivos clave del repositorio (`Cargo.toml`, `package.json`, `Package.swift`, `pyproject.toml`) y fijará los comandos de verificación estricta (`cargo clippy -- -D warnings`, `npm run lint`, etc.).

---

### 2.2. Registrar los Invariantes y Contratos de Espacio Negativo (Nivel 1 & 4)
Antes de permitir a cualquier agente escribir una sola línea de código, el Arquitecto (o tú como PO) debe definir qué está **terminantemente prohibido** en la base de código.

* **Ejemplo: Prohibir I/O bloqueante o variables globales mutables:**
  ```bash
  curl -X POST http://localhost:3000/api/projects/<project_id>/invariants \
    -H "Content-Type: application/json" \
    -d '{
      "domain": "concurrency_and_io",
      "title": "Cero llamadas síncronas bloqueantes",
      "description": "Prohibido invocar std::thread::sleep o std::net bloqueante en pipelines asíncronos.",
      "severity": "critical",
      "authority": "Architect Agent & PO",
      "scope": "src/**",
      "condition": "async_execution_only",
      "constraint_ir": {
        "id": "io.non_blocking",
        "project_id": "<project_id>",
        "domain": "concurrency",
        "severity": "critical",
        "authority": "Architect (ADR-001)",
        "scope": "src/**",
        "condition": "async_only",
        "enforcement": [
          {
            "layer": "l1_code",
            "mechanism": "typestate_nonblocking_stream"
          },
          {
            "layer": "l2_static",
            "mechanism": "clippy_disallowed_methods",
            "rule": "std::thread::sleep"
          }
        ]
      }
    }'
  ```

Los agentes que operen en el proyecto podrán consultar estos invariantes en cualquier momento invocando la herramienta MCP:
`invariants_list(project_id: "<project_id>")`.

---

## 3. Paso a Paso: Cómo Iniciar y Ejecutar un Sprint

### 3.1. Planificación y Creación de Feature Maps (Nivel 3)
1. **Crear las Historias en el Backlog:**
   Cada historia debe incluir criterios de aceptación técnicos y medibles (no discursivos).
2. **Definir el Oráculo Protegido (Feature Map):**
   Para funcionalidades críticas, el Arquitecto o QA define de antemano el archivo de prueba que validará la entrega. El agente desarrollador **no tendrá permisos para modificar este archivo de prueba**.
3. **Activar el Sprint:**
   ```bash
   curl -X POST http://localhost:3000/api/projects/<project_id>/sprints/<sprint_id>/activate
   ```

---

### 3.2. Asignación y Ejecución de Historias por los Agentes (Nivel 1)
1. **Solicitud de Historia (`stories_next`):**
   - El agente invoca `stories_next(project_id, agent_id)`.
   - **Regla Mecánica de WIP:** Si el agente ya tiene una historia en `in_progress`, el Core rechaza la llamada. El agente no puede tomar otra historia hasta concluir o liberar la actual.
2. **Stateless Run en Worktree:**
   - El agente ejecuta en un Git Worktree aislado.
   - Consulta las reglas aplicables con `invariants_list`.
   - Implementa el código para satisfacer los criterios técnicos.

---

### 3.3. Entrega de la Historia y Compuerta TCB (Nivel 2 & 3)
1. **El Agente llama a `stories_submit_review`:**
   ```json
   {
     "story_id": "OAI-123",
     "agent_id": "agent-dev-1",
     "summary": "Implementación de pipeline asíncrono con LanceDB",
     "tokens_used": 45000
   }
   ```
2. **Evaluación de la Compuerta Mecánica (TCB Gate):**
   - El servidor de Rust intercepta la llamada e invoca al `IndependentVerifier`.
   - Ejecuta en el repositorio el linter estricto descubierto (`cargo clippy -- -D warnings`, `swiftlint --strict`, etc.).
   - **Si hay algún error o warning:**
     - La llamada MCP falla de inmediato:
       `RECHAZO MECÁNICO DETERMINISTA (TCB Gate): La verificación estricta falló con exit code 1.`
     - La historia permanece en `in_progress`.
     - El agente recibe únicamente la salida del compilador y debe corregir el código.
   - **Si pasa en limpio:**
     - Se guarda la `EvidenceAttestation` con digest SHA-256 y firma criptográfica de procedencia (`sig-attest-*`).
     - La historia avanza legalmente a `review`.

---

### 3.4. Sprint Review y el Feedback Loop Humano (Nivel 5)
1. **Validación Sensorial del PO:**
   - Como Product Owner, pruebas el incremento en tu iPhone, navegador o terminal.
2. **Aprobación o Rechazo con Failing Oracle:**
   - Si todo funciona correctamente, apruebas la historia para su integración a `main`.
   - **Si encuentras un defecto o comportamiento inaceptable:**
     - Ingresas la observación en el panel de Sprint Review (`ReviewsView.svelte`).
     - **En automático, OrqestrAI genera un Failing Oracle físico en el repositorio:**
       - En Rust: `tests/test_remediation_po_<story_id>.rs` con un `panic!("PO Observation...")`.
       - En Swift: `Tests/test_remediation_po_<story_id>Tests.swift` con un `XCTFail(...)`.
     - La historia de remediación regresa a `in_progress`.
     - **Garantía mecánica:** El agente solo podrá volver a llamar a `stories_submit_review` si implementa la prueba real que reproduzca tu caso y hace que pase a verde.

---

## 4. Checklist Rápido para el Product Owner

| Fase | Acción Requerida | Herramienta / Ubicación |
|---|---|---|
| **Setup de Proyecto** | Crear proyecto y vincular ruta local absoluta del repo | `Proyectos` en UI o `/api/projects` |
| **Gobernanza** | Registrar al menos 1 invariante crítico de espacio negativo | `/api/projects/:id/invariants` |
| **Inicio de Sprint** | Mover historias listas a Sprint y presionar "Activar Sprint" | `Sprint Planning` en UI |
| **Desarrollo** | Dejar que los agentes operen bajo `WIP=1` y compuertas TCB | Tablero `Sprint Board` en vivo |
| **Cierre de Sprint** | Probar entregables en Sprint Review e ingresar observaciones | Pestaña `Reviews / PO Review` |
