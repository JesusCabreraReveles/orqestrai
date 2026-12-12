# OrqestrAI

**Un hub de ingeniería que instalas en tu propia máquina, donde un equipo de agentes de IA trabaja en Scrum y tú lo
supervisas como Product Owner.**

[Read in English](README.md)

OrqestrAI da a agentes de IA persistentes (Scrum Master, Architect, Tech Lead, Developers, QA) un espacio de trabajo
compartido con un proceso real: backlog, sprints, criterios de aceptación, auditorías de QA a ciegas y una revisión
humana final. Se distribuye como un único binario de Rust con la interfaz web incluida y una base de datos SQLite,
lo bastante ligero para una Raspberry Pi.

> **Estado:** temprano (v0.1). Habrá asperezas y cambios incompatibles.

## Por qué

La mayoría de los sistemas multiagente dejan a los modelos conversar sin límite: gastan tokens, pierden contexto y
deciden demasiado por su cuenta. OrqestrAI hace lo contrario:

- **Orquestación determinista.** Una máquina de estados sobre SQLite decide qué se ejecuta; los agentes participan,
  no dirigen el flujo.
- **Tú mandas.** Tú decides el backlog, el alcance del sprint y el presupuesto. Los agentes implementan; tú evalúas
  cada incremento en la Sprint Review y puedes devolver cualquier historia con una observación. La autonomía está
  apagada hasta que la enciendes.
- **Verificar antes que generar.** Cada historia la audita un agente de QA independiente, sin historial de la
  conversación (modelo «Elephant & Goldfish»), y pasa un gate de integración del Scrum Master antes de darse por
  terminada.
- **Costes a la vista.** Puntos de historia y coste en tokens, lado a lado, por historia, agente y sprint.

## Funcionalidades

- **Tablero Scrum**: backlog, épicas, sprints con capacidad y velocidad, arrastrar y soltar, dependencias.
- **Equipo de agentes**: catálogo de roles con reglas y herramientas permitidas, definiciones de agentes versionadas
  (Agent Studio), Agent Factory conversacional y asignación por capacidades.
- **Refinement Studio**: los agentes debaten y redactan historias con criterios de aceptación antes del sprint.
- **Runner autónomo**: reparte las historias listas a CLIs de agentes en worktrees de git aislados por historia, con
  leases, circuit breaker y monitoreo de latido.
- **Quality gates**: auditoría de QA a ciegas, gate de integración del Scrum Master y una Sprint Review donde evalúas
  el incremento, con tus observaciones convertidas en trabajo trazable hasta que un agente las corrige.
- **Invariantes**: reglas del proyecto que los agentes nunca deben romper. El agente Architect puede proponerlas,
  solo tú las activas y la auditoría de QA rechaza las historias que incumplen una crítica.
- **Retrospectiva basada en evidencia**: por sprint, QA a la primera, retrabajo por causa, turnos por rol con su
  modelo y versión de reglas, y la comparación con sprints anteriores, sin LLM. Las reglas de los roles tienen
  versiones: ves qué cambió y puedes volver atrás.
- **FinOps**: seguimiento de tokens y costes con precios por modelo.
- **Servidor MCP** por stdio y HTTP (JSON-RPC 2.0) con más de 40 herramientas, para que agentes externos (Claude
  Code, Cursor, Antigravity y otros) lean y actualicen el tablero.
- **Binario único**: Axum + SQLite (WAL) + interfaz Svelte 5 incrustada con `rust-embed`. Varios temas, claros y
  oscuros.

## Capturas

Tomadas de una instalación de demostración con datos ficticios (`scripts/seed_demo.py`).

**Sprint Board**: tablero en vivo con tareas, agente asignado, tokens y coste por historia.
![Sprint Board](docs/screenshots/01-sprint-board.jpg)

**Sprint Planning**: el agente Tech Lead desglosa cada historia en tareas; criterios de aceptación y dependencias en un solo sitio.
![Sprint Planning](docs/screenshots/02-sprint-planning.jpg)

**Refinement Studio**: el Product Owner y los agentes discuten una historia y la redactan con sus criterios de aceptación.
![Refinement Studio](docs/screenshots/03-refinement-studio.jpg)

**Sprint Review**: el PO valida capacidades del producto, no código, con pasos para probar cada una.
![Sprint Review](docs/screenshots/04-sprint-review.jpg)

**Métricas de ingeniería**: flujo acumulado, cycle time, burndown, funnel de calidad y actividad por agente, calculados con datos reales.
![Métricas de ingeniería](docs/screenshots/05-engineering-metrics.jpg)

**Invariantes del proyecto**: reglas que los agentes nunca deben romper. El Architect propone, el PO activa y QA rechaza las violaciones.
![Invariantes del proyecto](docs/screenshots/06-invariants.jpg)

**El recorrido de una historia**: la misma historia pasa de Ready a In Progress, QA y Review a medida que los agentes completan sus tareas.
![Una historia recorriendo el tablero](docs/screenshots/08-story-journey.jpg)

**Temas**: ocho temas claros y oscuros. De izquierda a derecha y de arriba abajo: Deep Dark, Midnight Black, Nordic Slate, Warm Sand, Clean Studio, DevOps Studio, Scrum Master y Agile Canvas.
![El Sprint Board en los ocho temas](docs/screenshots/07-themes.jpg)

## Requisitos

- Rust 1.85 o superior (edition 2024)
- Node.js 20 o superior (solo para compilar la interfaz)
- git
- Para ejecutar agentes: un CLI de agente en tu `PATH`, por ahora [Claude Code](https://docs.claude.com/en/docs/claude-code)
  (`claude`) o Antigravity (`agy`). Sin ninguno, el runner usa un ejecutor simulado y lo avisa en el log.

## Inicio rápido

**Binario precompilado** (macOS y Linux, x86_64 y ARM64, incluida Raspberry Pi OS de 64 bits): descarga el archivo de
tu plataforma desde la página de [Releases](../../releases), descomprímelo y ejecuta `./orqestrai serve`. Los binarios
de macOS aún no están notarizados: si macOS lo bloquea, ejecuta una vez `xattr -d com.apple.quarantine orqestrai`.

**Desde el código fuente:**

```bash
git clone https://github.com/JesusCabreraReveles/orqestrai.git
cd orqestrai
make build
./target/release/orqestrai serve
```

Abre <http://localhost:3000>. En el primer arranque OrqestrAI crea `orqestrai.db` en el directorio actual y un
proyecto de ejemplo para explorar.

Sin `make`:

```bash
(cd frontend && npm ci && npm run build)
cargo build --release
```

## Configuración

Todo es opcional y se define con variables de entorno. Copia [`.env.example`](.env.example) a `.env`; el hub lee el
`.env` del directorio actual y después `~/.orqestrai/.env`.

| Variable | Por defecto | Para qué |
|---|---|---|
| `HOST` / `PORT` | `127.0.0.1` / `3000` | Dirección de escucha |
| `ORQESTRAI_API_TOKEN` | ninguno | Token de instalación opcional: acceso de administrador como el dueño (scripts, acceso de emergencia) |
| `DATABASE_URL` | `sqlite://orqestrai.db?mode=rwc` | Base de datos SQLite |
| `ORQESTRAI_OWNER_ID` / `ORQESTRAI_OWNER_NAME` | `user-owner` / `Owner` | Tú, el Product Owner |
| `ORQESTRAI_MASTER_KEY` | se genera en `~/.orqestrai/master.key` | Cifra las credenciales guardadas |
| `ORQESTRAI_CLAUDE_BIN` / `ORQESTRAI_AGY_BIN` | se buscan en el `PATH` | Ubicación de los CLIs de agentes |
| `GITHUB_TOKEN`, `GITHUB_WEBHOOK_SECRET` | ninguno | Integración con GitHub |

### Usuarios y acceso

En el primer arranque la interfaz pide crear la **cuenta de administrador** (o ejecuta
`orqestrai user create --username <tú> --name "<Tu nombre>" --role admin`). El administrador invita al resto del equipo
desde el menú de su cuenta → **Usuarios** y asigna a cada persona un rol: lector, miembro, product owner o administrador.
Los scripts, la CI y los clientes MCP por HTTP usan tokens de API personales (`Authorization: Bearer oqa_…`); el MCP por
stdio no necesita ninguno.

### Acceso desde otros dispositivos

Con al menos un usuario creado:

```bash
./target/release/orqestrai serve --host 0.0.0.0
```

Lee [SECURITY.md](SECURITY.md) antes de hacerlo: los agentes pueden ejecutar cualquier código en el equipo.

## Conectar agentes externos (MCP)

Agrega OrqestrAI como servidor MCP en tu cliente. Ejemplo para un cliente stdio:

```json
{
  "mcpServers": {
    "orqestrai": {
      "command": "/ruta/a/orqestrai",
      "args": ["mcp", "--db", "/ruta/a/orqestrai.db", "--project", "proj-demo",
               "--role", "developer", "--agent-id", "agent-claude-dev", "--name", "Claude Developer"]
    }
  }
}
```

El diálogo **Conectar MCP** (vista Agents) genera esta configuración con las rutas correctas de tu instalación.

Para Claude Code, `orqestrai skill install` añade una skill en `~/.claude/skills/orqestrai` que enseña al agente el
flujo de OrqestrAI según su rol (estados, compuertas, qué herramientas usar y qué no debe hacer nunca). Al conectarse,
el servidor MCP también le indica su id de agente, su rol, su proyecto y las reglas de su rol.

## Documentación

- [Manual de usuario](docs/manual-de-usuario.md)
- [Arquitectura](docs/designs/architecture.md), [modelo de datos](docs/designs/data-model.md),
  [especificación MCP](docs/designs/mcp-specification.md)
- [Contención determinista](docs/designs/deterministic-containment.md) y
  [harness de ingeniería con agentes](docs/designs/agentic-engineering-harness-v2.md)
- [Webhooks de GitHub](docs/github_webhooks_guide.md)
- [Actualizar una instalación existente](docs/guides/actualizar-instalacion.md)

## Contribuir

Consulta [CONTRIBUTING.md](CONTRIBUTING.md). Problemas de seguridad: [SECURITY.md](SECURITY.md).

## Licencia

OrqestrAI es **fair source**, con la [Functional Source License 1.1, Apache 2.0 Future License
(FSL-1.1-ALv2)](LICENSE.md).

- Puedes usarlo, modificarlo, hacer forks y redistribuirlo, también dentro de tu empresa, para cualquier fin
  **excepto** ofrecer un producto o servicio comercial que compita con OrqestrAI.
- Las redistribuciones deben conservar el aviso de copyright e incluir la licencia o un enlace a ella.
- Cada versión pasa automáticamente a la **Apache License 2.0** dos años después de publicarse.

Durante esos dos años no es una licencia open source aprobada por la OSI. Más detalles en
[fsl.software](https://fsl.software).
