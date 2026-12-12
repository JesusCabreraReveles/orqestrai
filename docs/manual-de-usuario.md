# 📖 Manual de Usuario & Guía de Inicio Rápido de OrqestrAI

Bienvenido a **OrqestrAI: Self-Hosted Multi-Agent Engineering Hub**. Este documento es la guía integral para instalar, configurar y operar un equipo completo de agentes de inteligencia artificial autónomos bajo una metodología Scrum rigurosa y supervisión humana del Product Owner (PO), **completamente desde la interfaz web**.

---

## Índice de Contenidos

1. [Filosofía & Arquitectura de Binario Único](#1-filosofía--arquitectura-de-binario-único)
2. [Instalación y Primer Arranque](#2-instalación-y-primer-arranque)
3. [Configuración Inicial (Settings & Proveedores LLM)](#3-configuración-inicial-settings--proveedores-llm)
4. [Creación y Gestión de Proyectos](#4-creación-y-gestión-de-proyectos)
5. [El Equipo de Agentes: Roles, Factory y Studio](#5-el-equipo-de-agentes-roles-factory-y-studio)
6. [Definición de Iniciativas: Épicas, Historias y Refinement Studio](#6-definición-de-iniciativas-épicas-historias-y-refinement-studio)
7. [Planificación de Sprints y Gestión del Backlog](#7-planificación-de-sprints-y-gestión-del-backlog)
8. [Ejecución Autónoma con Agentes (Runner & Git Branches)](#8-ejecución-autónoma-con-agentes-runner--git-branches)
9. [Garantía de Calidad: Auditoría Ciega EGM QA & PO Gate](#9-garantía-de-calidad-auditoría-ciega-egm-qa--po-gate)
10. [FinOps & Monitoreo de Tokens en Tiempo Real](#10-finops--monitoreo-de-tokens-en-tiempo-real)
11. [Configuración, Identidad y Acceso Remoto](#11-configuración-identidad-y-acceso-remoto)
12. [Invariantes y Gobernanza de Agentes](#12-invariantes-y-gobernanza-de-agentes)
13. [Retrabajo: Historias Devueltas por el PO](#13-retrabajo-historias-devueltas-por-el-po)
14. [Entregables de la Sprint Review](#14-entregables-de-la-sprint-review)
15. [Métricas de Ingeniería](#15-métricas-de-ingeniería)
16. [Enrutado de Historias en Proyectos Multi-Repo](#16-enrutado-de-historias-en-proyectos-multi-repo)
17. [Esperando por ti: la bandeja del PO](#17-esperando-por-ti-la-bandeja-del-po)
18. [Retrospectiva basada en evidencia](#18-retrospectiva-basada-en-evidencia)
19. [Preguntas Frecuentes (FAQ)](#19-preguntas-frecuentes-faq)

---

## 1. Filosofía & Arquitectura de Binario Único

OrqestrAI está diseñado bajo principios fundamentales de ingeniería:
- **Cero Microservicios Externos:** Un único ejecutable compilado en **Rust** que integra el servidor HTTP Axum, el motor relacional SQLite con Write-Ahead Logging (WAL) y la interfaz de usuario moderna reactiva construida en **Svelte 5 Runes**.
- **Dogfooding Scrum:** Todo el desarrollo avanza en iteraciones de Sprints con estimación de puntos de historia (SP), capacidad controlada y medición de velocidad empírica.
- **Auditoría Ciega EGM:** Ninguna tarea se considera completa solo porque un agente diga que terminó. Un subagente auditor independiente evalúa el código real contra la *Definition of Done* (DoD).
- **Gobernanza Humana:** Los agentes proponen e implementan a alta velocidad, pero el Product Owner humano aprueba historias, valida entregables y autoriza la integración en producción.

---

## 2. Instalación y Primer Arranque

La terminal solo es necesaria una única vez para arrancar el servicio en segundo plano.

### Paso 1: Ejecutar el Servidor
```bash
./orqestrai serve --port 3000
```
*Salida esperada:*
```text
INFO orqestrai: Starting OrqestrAI Hub...
INFO orqestrai::db: Database migrations applied successfully.
INFO orqestrai: 🚀 OrqestrAI Dashboard listening on http://127.0.0.1:3000
INFO orqestrai: 📡 API & Realtime SSE active at http://127.0.0.1:3000/api/events
```

### Paso 2: Abrir el Navegador
Accede a [http://localhost:3000](http://localhost:3000). El sistema inicializa automáticamente la base de datos relacional local (`orqestrai.db`) en modo WAL y crea un **Proyecto de ejemplo** para que explores el flujo.

### Paso 3: Crear la cuenta de administrador
La primera vez, la interfaz pide crear la **cuenta de administrador** (usuario, nombre y contraseña). Desde este mismo equipo basta con rellenarla. Si abres el hub desde otra máquina, te pedirá además el **código de primer arranque** que el hub imprime en su log al arrancar sin usuarios.

También puedes crearla desde la terminal:

```bash
./orqestrai user create --username ada --name "Ada Lovelace" --role admin
```

Después, el administrador invita al resto del equipo desde el menú de su cuenta (arriba a la derecha) → **Usuarios**.

### Paso 4 (opcional): Acceso desde otros dispositivos
Por defecto el hub solo escucha en este equipo (`127.0.0.1`). Con al menos un usuario creado puedes abrirlo a tu red:

```bash
./orqestrai serve --host 0.0.0.0 --port 3000
```

Sirvelo detrás de HTTPS si sale de tu red local (la cookie de sesión se marca `Secure` cuando llega `X-Forwarded-Proto: https` o con `ORQESTRAI_COOKIE_SECURE=1`). Consulta `.env.example` para ver todas las opciones.

---

## 3. Configuración Inicial (Settings & Proveedores LLM)

En la barra lateral izquierda, dirígete a **Settings**:

### A. Proveedores de Modelos de Lenguaje (LLMs)
Ingresa tus credenciales según los modelos que desees utilizar:
- **Google Gemini (Recomendado):** `GEMINI_API_KEY` (Gemini 2.0 Flash para ejecución ultra-rápida y económica).
- **Anthropic:** `ANTHROPIC_API_KEY` (Claude 3.5 Sonnet para razonamiento profundo, arquitectura y QA).
- **OpenAI:** `OPENAI_API_KEY` (GPT-4o para tareas generales).
- **Ollama / DeepSeek Local:** `http://localhost:11434` para ejecución local offline y 100% gratuita.

### B. Integración con GitHub (Opcional)
Para que los agentes puedan abrir Pull Requests en tus repositorios remotos:
1. Genera un **GitHub Personal Access Token (PAT)** clásico con permisos `repo`.
2. Configura el Propietario (`repo_owner`), Nombre del repositorio (`repo_name`) y la rama base (`main`).
3. Tus credenciales se cifran simétricamente en reposo con **AES-256-GCM**.

---

## 4. Creación y Gestión de Proyectos

En OrqestrAI puedes tener múltiples proyectos aislados.

1. Ve a la vista **Projects** en el menú lateral.
2. Haz clic en **"+ Nuevo Proyecto"**.
3. Ingresa:
   - **Nombre:** Ej. *"E-Commerce API & Backend"*.
   - **Descripción:** Objetivos del proyecto.
   - **Metodología:** Selecciona *Scrum* (recomendado) o *Kanban*.
4. Al hacer clic en **Crear Proyecto**, el sistema genera automáticamente el **Sprint 1: Kickoff & Base Setup** con 30 SP de capacidad para comenzar de inmediato.
5. Puedes alternar entre proyectos en cualquier momento desde el selector superior en la cabecera.

---

## 5. El Equipo de Agentes: Roles, Factory y Studio

Dirígete a la vista **Agents**. OrqestrAI ofrece tres métodos para construir a tus especialistas virtuales:

### Método 1: Agent Factory (Diseño Conversacional con IA)
Si no sabes cómo redactar un system prompt complejo:
1. Abre la **Agent Factory** (botón *"Agent Factory"* con icono de destellos).
2. Escribe lo que necesitas en lenguaje natural:
   > *"Necesito un especialista en Rust y SQLite que diseñe endpoints de alta concurrencia y optimice consultas SQL."*
3. La Factory te hará preguntas de afinación (nivel de seniority, tolerancia a dependencias externas, frameworks preferidos).
4. La IA sintetiza el perfil y materializa al agente con sus capacidades y prompt calibrado.

### Método 2: Agent Studio (Ingeniería y Certificación de Agentes)
Al hacer clic en el botón *"Studio"* de cualquier agente:
- **Menú Vertical Lateral:** Navega entre 7 dimensiones técnicas:
  - **Identidad:** Nombre, rol operativo y slug estable.
  - **Instrucciones & Prompt:** Editor con conteo reactivo de tokens en tiempo real.
  - **Runtime & Modelo:** Proveedor, modelo y parámetros de temperatura.
  - **Capacidades:** Lista de destrezas declaradas (ej. `rust`, `sql`, `jwt`).
  - **Evaluaciones Sandbox:** Ejecuta pruebas de robustez adversarial y genera la **Certificación EGM**.
  - **Visual Diff:** Comparador antes/después para ver el impacto semántico de tus cambios.
  - **Revisiones:** Control de versiones inmutable (v1, v2, v3) con reversión a un clic.

### Método 3: Registro Rápido
Pulsa **"Registrar Agente"** para ingresar manualmente el nombre, rol, proveedor y modelo en 10 segundos.

### Roles y su historial de versiones
En **Agents → Roles & Gobernanza** editas las reglas, las herramientas MCP permitidas y la plantilla de prompt de cada rol (Developer, QA, Tech Lead, Architect, Scrum Master).

- Cada vez que guardas un rol se crea una **versión nueva** (v1, v2, v3…). Puedes escribir el motivo del cambio junto al botón de guardar.
- **Historial** muestra todas las versiones, quién y cuándo las creó, y qué cambió respecto a la anterior, línea a línea.
- **Restaurar** vuelve el rol al contenido de una versión anterior. La restauración también crea una versión nueva, así que el historial nunca se pierde.
- Cada turno de un agente guarda con qué versión de las reglas de su rol trabajó. La [retrospectiva](#18-retrospectiva-basada-en-evidencia) lo usa para comparar antes y después de un cambio.

Por API: `GET /api/roles/{rol}/versions` y `POST /api/roles/{rol}/versions/{n}/restore` (solo administradores).

---

## 6. Definición de Iniciativas: Épicas, Historias y Refinement Studio

### Creación de Épicas
Las épicas agrupan grandes módulos funcionales:
1. En **Backlog & Épicas**, pulsa **"+ Nueva Épica"**.
2. Asigna un título, descripción estratégica y un color distintivo.

### Refinement Studio (Mesa Redonda Autónoma)
Para descomponer iniciativas en historias técnicas sin redactarlas manualmente:
1. Ve a **Refinement Studio**.
2. Crea una sesión con un objetivo (ej. *"Diseño del módulo de pagos con Stripe"*).
3. Invita a los agentes clave (Arquitecto, Desarrollador, QA).
4. Pulsa **"Ejecutar Turno de Agentes"**. Los agentes debaten, contrastan alternativas y generan **Borradores de Historias de Usuario**.
5. Como PO, revisa los borradores y pulsa **"Aprobar Historia"**. La historia se deposita automáticamente en el Product Backlog.

---

## 7. Planificación de Sprints y Gestión del Backlog

En la vista **Backlog & Épicas**:
- **Drag & Drop Interactivo:** Arrastra historias entre el *Product Backlog* y el *Sprint Activo*, o utiliza los botones rápidos *"+ Al Sprint"* / *"A Backlog"*.
- **Indicador de Capacidad:** La barra superior calcula los Story Points comprometidos contra el cupo del sprint (ej. `25 / 30 SP`). Si excedes el límite, se alerta en rojo sobrecarga de capacidad.
- **Filtros Multidimensionales:**
  - Barra de búsqueda reactiva por ID, título, descripción, tags o agente responsable.
  - Píldoras de estado (*Todos, Backlog, Ready, In Progress, Review, QA, Done*).
- **Limpieza de Historias Terminadas:** Las historias completadas de sprints anteriores se excluyen por defecto del Product Backlog para mantener la pantalla limpia. Puedes activarlas en cualquier momento con el botón *"N terminadas ocultas"*.
- **Gestión de Sprints:** Pulsa *"Gestionar Sprints"* para crear el siguiente ciclo o cerrar el sprint activo calculando la **Velocidad Real (Velocity SP)**.


### Desglose técnico por el Tech Lead
En **Sprint Planning**, el botón **«Pedir desglose al Tech Lead»** (una historia o todo el sprint) pide el desglose al agente Tech Lead del proyecto. El agente:
- lee la historia, los criterios, los invariantes activos y el **código del repositorio** que le corresponde (en un worktree temporal de solo lectura, sin tocar tu carpeta de trabajo);
- crea las **tareas del desarrollador**, concretas y verificables;
- registra aparte, como decisión, lo que **no** es trabajo del desarrollador: aprobaciones del arquitecto, validaciones del PO, esperas a otras historias.

Las peticiones entran en una **cola** que el hub procesa de una en una, aunque la autonomía esté apagada; las tareas aparecen solas al terminar. Si el agente no está disponible, se avisa y no se crea nada: puedes reintentar o crear las tareas a mano.

**Qué código lee:** la **rama del sprint** del repo (por ejemplo `sprint-4`), que se crea desde el tronco y sus bases si aún no existe, igual que hace el runner. Nunca la rama que tengas abierta en tu carpeta.

**Solo historias desbloqueadas:** se planifican las historias sin tareas, no asignadas a personas y sin dependencias pendientes. Una historia bloqueada se planificaría sobre código que todavía no existe; esas las planifica el runner cuando se desbloquean, sobre el código ya integrado. El botón de todo el sprint encola las que se pueden planificar e indica por qué espera cada una de las demás.

**El arquitecto también puede pedirlo** por MCP con `planning_request`, por ejemplo cuando sabe que una historia acaba de desbloquearse.

Cuando el runner autónomo encuentra una historia `ready` sin tareas hace lo mismo. Solo si el agente falla usa el desglose mecánico (una tarea por criterio).

### Revisión del plan (opcional)
En historias de riesgo, añade el tag **`revisar-plan`**. Tras el desglose, la historia **no arranca** hasta que el arquitecto (o tú) revise las tareas y añada **`plan-aprobado`**. Sin ese tag, el trabajo sigue directamente.

Para no arrancar ni siquiera el desglose sin aprobación previa del diseño, usa `requiere-aprobacion` / `aprobada`.

### Dependencias entre historias
Cada historia muestra en Sprint Planning qué historias **espera** y a cuáles **bloquea**. Puedes añadir o quitar dependencias desde ahí. Una historia no arranca hasta que las que espera lleguen a *Review* o *Done*. OrqestrAI rechaza dependencias que crearían un ciclo (también indirecto), duplicados y dependencias entre proyectos distintos. Los agentes Architect y Tech Lead pueden gestionarlas por MCP, y cada cambio queda registrado como decisión con su motivo.

---

## 8. Ejecución Autónoma con Agentes (Runner & Git Branches)

Para que un agente implemente una historia de usuario:
1. Haz clic sobre la tarjeta de la historia para abrir su modal de detalle.
2. Ingresa a la pestaña **"Runner de Agentes"**.
3. Selecciona el proveedor LLM y el agente responsable.
4. (Opcional) Agrega instrucciones complementarias en el campo de texto.
5. Pulsa **"Iniciar Ejecución"**.

### ¿Qué hace el Runner en segundo plano?
- Elige el repositorio de la historia (ver capítulo 16) y crea un **git worktree aislado** en `~/.orqestrai/worktrees`, en la rama de la historia creada desde la rama del sprint. Tu carpeta de trabajo no se toca.
- Incluye en el prompt del agente los criterios de aceptación, los **invariantes activos** (capítulo 12) y las instrucciones de prueba del repo.
- Registra el consumo de tokens y coste en dólares en SQLite WAL.
- Al terminar, la historia pasa a **QA** para la auditoría ciega; si QA aprueba, el orquestador integra la rama en la del sprint (un commit squash por historia) y la historia pasa a **Review**.
- Los agentes tienen prohibido hacer push, merge o cambiar de rama; la apertura de PRs es decisión humana.

### Reanudar un turno interrumpido
Cada turno de un agente con Claude Code se lanza con su propio id de sesión, que queda guardado. Si OrqestrAI se detiene a mitad de un turno (reinicio, caída o apagado del equipo), al arrancar de nuevo esa sesión queda como interrumpida y el siguiente turno de la misma tarea la **retoma con `claude --resume`**: el agente conserva lo que ya había leído y hecho, y no empieza de cero. En el registro del runner aparece como `agent_session_resumed`.

- Se reanuda como mucho 2 veces por tarea y solo si la interrupción ocurrió en las últimas 48 horas; después, el turno empieza de cero.
- Si Claude Code ya no tiene esa sesión (por ejemplo, se borró `~/.claude`), el turno se repite desde cero automáticamente.
- Los turnos que terminan con error o por tiempo agotado no se reanudan: se repiten desde cero como siempre. Antigravity (`agy`) no admite sesiones.

### Modo autónomo
Con la autonomía activada (panel del daemon), el runner toma las historias listas del sprint activo en orden de dependencias, respetando las compuertas (dependencias, tag `requiere-aprobacion`) y el circuit breaker. Las historias asignadas a humanos (`user-*`) nunca se despachan.

---

## 9. Garantía de Calidad: Auditoría Ciega EGM QA & PO Gate

Para evitar que los agentes aprueben código defectuoso o incompleto:

**Gate de verificación automática (antes de QA).** Si el repo tiene un **comando de verificación** (Projects → Repositorios), el hub lo ejecuta en el worktree de la historia antes de la auditoría y lee el código de salida. No depende de lo que diga ningún agente:
- **Código 0:** la historia pasa a QA. El commit verificado se recuerda: si QA se reintenta sin cambios en la entrega, el build no se repite.
- **Otro código:** la historia vuelve al desarrollador con el final de la salida y una tarea de corrección. Cuenta como un rechazo de QA; a los 3, la historia se bloquea.
- **No se puede ejecutar o se agota el tiempo:** la historia se **bloquea** con el motivo. Nunca se da por buena una entrega que no se pudo verificar. Un fallo de configuración no cuenta como rechazo.
- **Sin comando configurado:** QA audita como siempre y el log del runner avisa de que no hubo verificación automática.

La salida completa queda en `~/.orqestrai/verify-logs/<rama>.log`. El desarrollador ve el comando en su prompt, para ejecutarlo antes de entregar.

**Auditoría QA:**
1. En el modal de la historia o desde la vista **Reviews & EGM**, pulsa **"Ejecutar Auditoría EGM"**.
2. El subagente auditor evalúa imparcialmente:
   - Cumplimiento de cada Criterio de Aceptación.
   - Respeto a la *Definition of Done* (DoD).
   - Presencia de pruebas automatizadas y compilación limpia.
3. **Resultado de la auditoría:**
   - **APROBADA:** en el flujo autónomo la rama se integra y la historia pasa a *Review*. Ahí el **gate del Scrum Master** comprueba que no queden subtareas pendientes y la marca como *Done*.
   - **RECHAZADA:** la historia vuelve a desarrollo con el informe de fallos para su corrección.
   - QA también rechaza si se incumple un invariante `critical` o `error` del proyecto.
4. **Tu validación como PO:** evalúas el incremento en la **Sprint Review** (capítulos 13 y 14). Si algo no te convence, registra una observación: la historia vuelve a trabajo y verás cuándo está lista para re-validar.
4. **Draft PR en GitHub:** Pulsa *"Abrir Draft PR en GitHub"* para sincronizar la rama local con el repositorio remoto.

---

## 10. FinOps & Monitoreo de Tokens en Tiempo Real

La vista **Costs & FinOps** ofrece visibilidad financiera total:
- **Consumo Total en USD:** Calculado en tiempo real con las tarifas oficiales de cada modelo.
- **Desglose por Agente:** Identifica qué especialistas consumen mayor presupuesto.
- **Desglose por Fase:** Visualiza el gasto en Refinamiento vs. Implementación vs. Auditorías QA.
- **Protección de Presupuesto:** Configura el `max_tokens_budget` en el sprint para evitar sobrecostes imprevistos.

---

## 11. Configuración, Identidad y Acceso Remoto

Toda la configuración es opcional y se hace con variables de entorno. OrqestrAI lee primero el `.env` del directorio desde el que arrancas y después `~/.orqestrai/.env`. El segundo archivo sirve también para los procesos `orqestrai mcp` que lanzan tus clientes (Claude Code, Cursor, Antigravity) desde otros directorios. Las variables ya definidas nunca se sobrescriben, y si un archivo tiene un error de sintaxis el hub lo avisa al arrancar.

| Variable | Para qué |
|---|---|
| `ORQESTRAI_OWNER_ID` / `ORQESTRAI_OWNER_NAME` | Tú como Product Owner: autor por defecto, destinatario de notificaciones y responsable de las historias humanas. Los valores con espacios van entre comillas: `ORQESTRAI_OWNER_NAME="Ada Lovelace"`. |
| `DEFAULT_PROJECT_ID` | Proyecto que usan los subcomandos CLI/MCP cuando no se indica `--project`. |
| `HOST` / `PORT` | Dirección de escucha. Por defecto `127.0.0.1:3000` (solo este equipo). |
| `ORQESTRAI_API_TOKEN` | Token de instalación (opcional): acceso de administrador en nombre del dueño. Fuera de localhost hace falta este token o al menos un usuario. |
| `ORQESTRAI_COOKIE_SECURE` | `1` para marcar la cookie de sesión como `Secure` (hub detrás de HTTPS). |
| `ORQESTRAI_MASTER_KEY` | Clave AES-256 para cifrar credenciales. Si no existe, se genera en `~/.orqestrai/master.key` (permisos 600). **Haz copia de ese archivo.** |
| `ORQESTRAI_CLAUDE_BIN` / `ORQESTRAI_AGY_BIN` | Rutas de los CLIs de agentes. Por defecto se buscan en el `PATH` y en `~/.local/bin`. |
| `ORQESTRAI_CORS_ORIGINS` | Orígenes externos permitidos (por defecto ninguno). |

### Usuarios, roles y acceso
OrqestrAI es multiusuario. Cada persona entra con su usuario y contraseña. La sesión vive en una cookie HttpOnly y SameSite=Strict, caduca tras 7 días sin uso y como máximo a los 30. Las contraseñas se guardan con Argon2id; las sesiones y los tokens, solo como hash.

| Rol | Puede |
|---|---|
| **Lector** | Consultar todo, salvo credenciales y usuarios. |
| **Miembro** | Trabajar el backlog: historias, tareas, comentarios, refinamiento, decisiones, dependencias y planificación. |
| **Product Owner** | Además, gobernar: activar invariantes, crear, activar y cerrar sprints, Sprint Review y entregables, aceptar historias (review → done) y aprobar borradores de refinamiento. |
| **Administrador** | Además: proyectos, repositorios, agentes y roles, credenciales git, el runner y los usuarios. |

- **Invitar a alguien:** menú de tu cuenta → **Usuarios** → usuario, nombre y rol → **Invitar**. Se genera una contraseña temporal que se muestra una sola vez; la persona debe cambiarla al entrar.
- **Códigos de recuperación:** menú de tu cuenta → **Códigos de recuperación** → genera 10 códigos de un solo uso (pide tu contraseña actual) y guárdalos fuera del equipo. Si olvidas la contraseña, en la pantalla de acceso pulsa «¿Olvidaste la contraseña?», escribe tu usuario, un código y la nueva contraseña. Generar códigos nuevos invalida los anteriores.
- **Olvidó su contraseña y no tiene códigos:** un administrador pulsa **Restablecer contraseña**. Si eres el único administrador: `orqestrai user reset-password --username <usuario>` en la terminal del hub.
- **Desactivar** a alguien cierra sus sesiones y revoca sus tokens al instante. Nunca se puede desactivar ni degradar al último administrador.
- **La interfaz se adapta al rol:** los botones de acciones que tu rol no permite no aparecen (crear proyectos o repositorios, activar invariantes, cerrar sprints, encender el runner…). Si aun así intentas una acción no permitida, verás un aviso con el rol necesario.
- **Notificaciones:** las que piden una decisión del producto (invariantes propuestos por agentes, PRs y comentarios de GitHub) llegan a cada Product Owner y administrador. Una mención `@usuario` en un mensaje de refinamiento llega a esa persona. Cada uno ve solo las suyas.
- **Autoría:** lo que hace cada persona (comentarios, decisiones, aprobaciones, mensajes de refinamiento) queda firmado con su usuario; no se puede firmar en nombre de otro.
- **Reglas de contraseña:** al menos 8 caracteres, una mayúscula, un número y un carácter especial. La pantalla las marca mientras escribes. Si una cuenta tiene una contraseña anterior que no las cumple, al entrar se pide cambiarla.
- **Intentos fallidos:** tras 5 seguidos, el inicio de sesión espera un tiempo creciente (hasta 15 min).

### Tokens de API (scripts, CI, MCP por HTTP)
Menú de tu cuenta → **Tokens de API** → nombre → **Crear**. El token (`oqa_…`) se muestra una sola vez; se envía como `Authorization: Bearer <token>` y actúa con tu identidad y tu rol. Puedes revocarlo cuando quieras. Los agentes conectados por **MCP stdio** (Claude Code, Cursor, Antigravity) no necesitan token.

### Token de instalación (compatibilidad)
`ORQESTRAI_API_TOKEN` sigue funcionando: da acceso de **administrador** en nombre del dueño (`ORQESTRAI_OWNER_ID`), por `Authorization: Bearer` o desde la pantalla de acceso («Entrar con el token de instalación»). Úsalo como acceso de emergencia y guárdalo como una contraseña. Si ya no lo necesitas, quítalo del `.env`.

Antes de exponer el hub lee `SECURITY.md`: los agentes ejecutan código en tu equipo.

---

## 12. Invariantes y Gobernanza de Agentes

Un **invariante** es una regla que los agentes nunca deben romper, como «nunca apuntar a producción», «sin `git push --force`» o «ningún dato cruza de cliente». Se gestionan en **Decisions / ADRs → Invariantes del proyecto**.

### Quién puede hacer qué
- **Tú (PO)** creas invariantes activos, activas o descartas propuestas y retiras los que ya no aplican.
- **El agente Architect** solo puede **proponerlos** con la herramienta MCP `invariants_propose`. La propuesta queda como *pendiente* y recibes una notificación. No tiene efecto hasta que la actives.
- **Ningún agente** puede activar, editar ni retirar invariantes.

### Cómo se aplican
- Los invariantes activos se incluyen en el **prompt del desarrollador** (runner autónomo) y en lo que recibe un agente MCP al pedir trabajo con `stories_next`.
- La **auditoría de QA** los recibe con la instrucción de **rechazar la historia** si se incumple uno de severidad `critical` o `error`, citando su id.
- `warning` y `advisory` se señalan pero no bloquean.

### Escribir buenos invariantes
- Redacta la regla de forma que un auditor pueda comprobarla mirando un diff.
- Empieza por los críticos: producción, credenciales, historia de git, aislamiento entre clientes.
- Usa el **ámbito** para limitarlo a un repo o ruta (`*` aplica a todo).
- Recuerda que es gobernanza, no un sandbox: un agente con permisos totales podría ignorar una regla. Lo que de verdad no debe pasar (por ejemplo, acceso a producción) también tiene que ser imposible en el entorno donde corren los agentes, sin rutas de red ni credenciales.

### Skill de Claude Code
`orqestrai skill install` instala en `~/.claude/skills/orqestrai` una skill que explica a Claude Code cómo trabajar con OrqestrAI por MCP según su rol: estados y compuertas, el flujo del Developer (`stories_next` → subtareas → `stories_submit_review`), qué hacen Architect, Tech Lead, QA y Scrum Master, y lo que un agente nunca debe hacer. Con `--project-dir <carpeta>` se instala solo para ese proyecto, y `orqestrai skill print` la muestra.

Además, al conectarse, el servidor MCP le indica al cliente su `agent_id`, su rol, su proyecto y las reglas de su rol, así el agente no tiene que adivinarlos.

### Herramientas MCP por rol

| Rol | `invariants_list` | `evidence_get` | `invariants_propose` |
|---|---|---|---|
| Architect | ✅ | ✅ | ✅ |
| QA | ✅ | ✅ | — |
| Tech Lead | ✅ | ✅ | — |
| Developer | ✅ | — | — |
| Scrum Master | — | — | — |

Tras actualizar OrqestrAI, **reinicia tus clientes MCP**: los procesos `orqestrai mcp` que ya estaban abiertos siguen con el binario anterior y no ven las herramientas nuevas.

---

## 13. Retrabajo: Historias Devueltas por el PO

Una historia vuelve a trabajo cuando:
- registras una **observación en la Sprint Review** (la historia vuelve a *Ready* con la observación), o
- la **rechazas en la revisión** del tablero (el runner la devuelve a *Ready* con una tarea de corrección).

A partir de ahí la interfaz distingue dos estados:
- **🛠️ En corrección:** la historia está otra vez en el flujo (*Ready*, *In Progress* o *QA*). El paso 5 de la barra superior se pone en **ámbar** («Retrabajo») mientras haya alguna.
- **✅ Atendida por agente · lista para re-validar:** un agente entregó la corrección y pasó QA. Se muestra el resumen del cambio y el commit.

Lo ves en la tarjeta del tablero, en el detalle de la historia (observación original y corrección del agente) y en la Sprint Review, donde el entregable indica «Corrección lista para probar» o cuántas historias siguen en curso. Al aprobar el entregable la observación se limpia; un sprint cerrado cuenta como aprobado.

---

## 14. Entregables de la Sprint Review

La Sprint Review agrupa las historias en **entregables**, las capacidades que pruebas como usuario (por ejemplo «Exportar el informe mensual»), con qué evaluar, cómo probarlo y qué esperar.

- Si el sprint tiene entregables definidos, se muestran esos.
- Si no, OrqestrAI sintetiza uno genérico con todas las historias del sprint.

Se gestionan por API:

```bash
# Listar
curl http://localhost:3000/api/sprints/<sprint_id>/deliverables
# Crear
curl -X POST http://localhost:3000/api/sprints/<sprint_id>/deliverables \
  -H "Content-Type: application/json" \
  -d '{"title":"Exportar informe mensual","what_to_evaluate":"…","test_instruction":"…","expected_outcome":"…","linked_story_ids":["OAI-12AB3"]}'
# Editar / borrar
curl -X PUT    http://localhost:3000/api/deliverables/<id> -H "Content-Type: application/json" -d '{"title":"…"}'
curl -X DELETE http://localhost:3000/api/deliverables/<id>
```

Cuando registras una observación sobre un entregable, eliges también **a qué se debe, sobre todo** (criterio ambiguo, falta de contexto, patrón de arquitectura, prueba fallida, violación de invariante, regresión, entrega incompleta u otra). Si no lo sabes, queda sin clasificar. La causa alimenta la [retrospectiva](#18-retrospectiva-basada-en-evidencia).

---

## 15. Métricas de Ingeniería

**Métricas & Inteligencia** calcula las métricas de cada sprint **solo con datos registrados**. Si falta un dato muestra «—»; nunca inventa valores.

| Fuente | Métricas |
|---|---|
| Cambios de estado de cada historia (se registran automáticamente) | Lead time, cycle time, tiempo en revisión, eficiencia de flujo, throughput, burndown, diagrama de flujo acumulado (CFD), control chart, retrabajo, historias reabiertas |
| Eventos del runner | Funnel de calidad (implementación, auditoría QA, gate del Scrum Master, revisión del PO), first pass yield, actividad por agente, autonomía |
| Registro de tokens | Tokens y coste por sprint, por historia y por agente |

Los sprints anteriores a esta versión no tienen historial de cambios de estado; para ellos el flujo aparece vacío y el resto de métricas sí se calcula. La pestaña **Tabla** muestra todos los valores en texto.

---

## 16. Enrutado de Historias en Proyectos Multi-Repo

Cuando un proyecto tiene varios repositorios, el runner decide en cuál trabaja cada historia. El orden es:
1. Tag explícito `repo:<nombre>` en la historia.
2. Nombre de un repo en el título o los tags.
3. Plataforma: iOS, Android o web, según el tipo de módulo del repo.
4. **Palabras clave** configuradas por repo: gana el que más coincide; si hay empate, decide la descripción.
5. Si nada da señal: el repo móvil si el agente asignado es móvil; si no, el **repo por defecto**; si no, el primero.

En **Projects → Repositorios**, cada repo tiene:
- **Palabras clave de enrutado** (separadas por comas), p. ej. `pagos, facturas, stripe` en un backend de facturación.
- **Repo por defecto**, uno por proyecto.
- **Cómo probar los cambios**: instrucciones de tu entorno local (comandos de build y test, stack, usuarios de prueba). Se añaden al prompt del desarrollador y al de QA. El marcador `{story_branch}` se sustituye por la rama de la historia (con `/` cambiado por `-`), para que cada historia tenga su propia caché de build.
- **Archivos locales a copiar al worktree**: rutas relativas al repo, una por línea, de archivos ignorados por git que hacen falta para compilar. Ejemplo: el `Package.resolved` de Xcode. Se copian siempre `.env`, `local.properties` y `local-stack/.env`; esta lista añade otros. Se crean las carpetas que falten. Un archivo que git no ignora nunca se copia, para que no acabe en un commit. Se rechazan las rutas absolutas y las que contienen `..`.
- **Comando de verificación antes de QA**: comando que debe terminar con código 0 para que la historia llegue a QA (ver capítulo 9). Por ejemplo `cargo test`, `npm test && npm run build` o el `xcodebuild test` del ejemplo de abajo. Admite `{story_branch}`. Usa el mismo tiempo máximo que el turno.
- **Tiempo máximo del turno de dev/QA** (minutos): por defecto, 10 min más 10 de gracia. Súbelo en repos con builds largos (máximo 240). Con este valor, los comandos de la herramienta Bash del agente también pueden durar hasta ese tiempo. Si no, Claude Code cortaría a los 10 min cualquier build más largo.

Ejemplo para una app iOS cuyo build completo tarda unos 11 minutos:

```text
Archivos locales:
  MiApp.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved

Cómo probar los cambios:
  xcodebuild -resolvePackageDependencies -project MiApp.xcodeproj -scheme MiApp \
    -clonedSourcePackagesDirPath ~/Library/Developer/Xcode/SourcePackages-MiApp
  xcodebuild test -project MiApp.xcodeproj -scheme MiApp \
    -destination 'platform=iOS Simulator,name=iPhone 17' \
    -clonedSourcePackagesDirPath ~/Library/Developer/Xcode/SourcePackages-MiApp \
    -onlyUsePackageVersionsFromResolvedFile \
    -derivedDataPath ~/.orqestrai/derived-data/{story_branch}

Tiempo máximo del turno: 45
```

Para comprobar cómo se enrutaría el backlog sin ejecutar nada:

```bash
PROJECT_ID=<proyecto> [SPRINT_ID=<sprint>] cargo test --release sprint_routing_dry_run -- --ignored --nocapture
```

(lee `./orqestrai.db` en modo solo lectura).

---

## 17. Esperando por ti: la bandeja del PO

La primera entrada de la barra lateral, **Esperando por ti**, reúne todo lo que hoy necesita una decisión del Product Owner en el proyecto actual. El contador rojo dice cuántas cosas esperan y se actualiza solo.

| Grupo | Qué espera | Dónde se resuelve |
|---|---|---|
| Runner detenido | El circuit breaker paró el runner | Sprint Board (panel del daemon) |
| Historias para aceptar | Historias en `review` | Sprint Review |
| Historias bloqueadas | Historias con bloqueo, con su motivo | Detalle de la historia |
| Historias por aprobar | Tag `requiere-aprobacion` sin `aprobada` | Sprint Planning |
| Planes por revisar | Tag `revisar-plan` sin `plan-aprobado` | Sprint Planning |
| Asignadas a personas | Historias del sprint asignadas a un usuario | Detalle de la historia |
| Borradores de refinamiento | Borradores de historia sin aprobar | Refinement Studio |
| Invariantes propuestas | Invariantes en borrador del Architect | Decisions / ADRs |
| Ideas y decisiones pendientes | Decisiones en estado `proposed` | Decisions / ADRs |

La misma lista está en la API: `GET /api/projects/{id}/inbox`.

---

## 18. Retrospectiva basada en evidencia

La vista **Retrospectiva** (barra lateral, en *Ciclo Scrum*) muestra cómo trabajó el equipo en un sprint. Se calcula sin LLM, solo con lo que el hub registró:

- **Cifras clave:** historias y puntos hechos, *QA a la primera*, rechazos, tokens por historia, duración, bloqueos y turnos reanudados. Cada cifra se compara con el promedio de los sprints anteriores.
- **Retrabajo por causa:** de dónde vino cada rechazo.
- **Turnos por rol:** cuántos turnos hizo cada rol, cuántos fallaron, con qué modelo y con qué versión de las reglas de su rol.
- **Cambios de reglas durante el sprint**, y la tabla de **comparación** con los últimos 5 sprints cerrados.
- **Historias del sprint**, de la que tuvo más rechazos a la que menos.

Un sprint activo se ve **en vivo** y se recalcula cuando algo cambia. Al **cerrar el sprint** se guarda una foto del informe, que ya no cambia aunque después se muevan o borren historias.

### De dónde salen las causas
Cada rechazo de una entrega se guarda con una causa de una lista fija:

| Origen | Causa |
|---|---|
| Verificación automática | Siempre *prueba fallida*. |
| QA del runner | QA la indica en su veredicto: `VEREDICTO: RECHAZADA [causa] — motivo`. Si no la indica, queda *sin clasificar*. |
| Product Owner | La eliges al registrar una observación en Sprint Review, o con `cause` en `POST /api/stories/{id}/review/reject`. |

Los rechazos de QA anteriores a esta versión se recuperaron del registro del runner, sin causa.

### Cómo leerla
- *QA a la primera* solo cuenta las historias que pasaron por verificación automática o QA; las hechas sin QA no cuentan.
- Con menos de 10 historias entregadas, el informe avisa que son pocos datos: úsalo como referencia, no como tendencia.

Por API: `GET /api/projects/{id}/retrospectives` (lista de sprints) y `GET /api/sprints/{id}/retrospective` (informe).

---

## 19. Preguntas Frecuentes (FAQ)

### ¿Se requiere Docker o Kubernetes para usar OrqestrAI?
**No.** OrqestrAI es un binario autocontenido. No requiere contenedores ni servicios adicionales.

### ¿Puedo trabajar 100% desconectado de internet (Offline)?
**Sí.** Configurando Ollama localmente (`http://localhost:11434`), todas las operaciones de agentes e inferencia se ejecutan en tu hardware sin conexión a la nube.

### ¿Por qué aparece la etiqueta "⚠️ Sin asignar" en una historia?
La metodología Scrum de OrqestrAI exige que ninguna historia en estado *In Progress* o *Review* carezca de responsable. Basta con seleccionar un agente en el desplegable de la tarjeta. Además, el sistema auto-asigna al desarrollador principal por defecto para prevenir ítems huérfanos.

### ¿Cómo actualizo una instalación existente?
Sigue [la guía de actualización](guides/actualizar-instalacion.md): respaldo, detener el hub, ajustar checksums de migraciones si corresponde y reiniciar los clientes MCP.

### ¿Dónde puedo ver este manual dentro de la aplicación?
Haz clic en **"Ayuda & Guía"** en la barra lateral izquierda en cualquier momento para consultar los capítulos interactivos y ejemplos prácticos sin salir de la interfaz.
