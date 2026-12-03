# Actualizar una instalación existente

Guía para pasar de una versión anterior a la actual sin perder datos. Una instalación nueva no necesita nada de esto.

## 1. Antes de empezar

1. **Detén el hub** y cierra los clientes que lanzan `orqestrai mcp` (Claude Code/Desktop, Cursor, Antigravity).
   Comprueba que nada tiene la base de datos abierta: `lsof orqestrai.db`.
2. **Respalda la base de datos** (incluye el contenido del WAL):
   ```bash
   sqlite3 orqestrai.db ".backup orqestrai-backup-$(date +%F).db"
   ```
3. Si guardaste credenciales cifradas, respalda también `~/.orqestrai/master.key` (o tu `ORQESTRAI_MASTER_KEY`).

## 2. Actualizar el código y compilar

```bash
git pull            # o descarga el binario de la nueva versión
make build
```

## 3. Checksums de migraciones (solo si vienes de una versión previa a la publicación)

Algunas migraciones antiguas se limpiaron de datos de ejemplo. sqlx guarda un checksum de cada migración aplicada y
el hub no arranca si el archivo cambió (`VersionMismatch`). El script recalcula los checksums sin volver a ejecutar SQL:

```bash
scripts/fix_migration_checksums.sh orqestrai.db            # muestra qué cambiaría
scripts/fix_migration_checksums.sh orqestrai.db --apply    # aplica (pide confirmar que hiciste backup)
```

Se niega a continuar si algún proceso tiene la base de datos abierta.

## 4. Arrancar

```bash
./target/release/orqestrai serve
```

El primer arranque aplica las migraciones nuevas. Las relevantes de esta versión:

| Migración | Cambio |
|---|---|
| 23 | Entregables de Sprint Review en base de datos (`sprint_deliverables`). |
| 24 | Registro automático de cambios de estado de historias (alimenta las métricas). |
| 25 | Enrutado configurable por repositorio (palabras clave, repo por defecto, instrucciones de prueba). |
| 26 | Herramientas de invariantes por rol (Architect, QA, Tech Lead, Developer). |
| 27 | Herramientas de dependencias para Architect y Tech Lead (consulta para QA y Developer). |
| 28 | Cola de Sprint Planning (`planning_requests`) y herramienta `planning_request` para Architect y Tech Lead. |
| 29 | Por repo: archivos locales a copiar al worktree (`local_files`) y tiempo máximo del turno de dev/QA (`agent_timeout_minutes`). |
| 30 | Gate de verificación antes de QA: `project_repositories.verify_command` y `story_git.verified_commit`. |
| 31 | Usuarios, sesiones y tokens de API (`users`, `user_sessions`, `api_tokens`). |
| 32 | Códigos de recuperación de contraseña (`user_recovery_codes`). |

## 5. Configuración nueva

- **Dueño:** si tus datos usan un id de usuario propio (p. ej. historias humanas asignadas a `user-ana`), define
  `ORQESTRAI_OWNER_ID` con ese id para que sigan siendo tuyas.
- **Proyecto por defecto** de CLI/MCP: `DEFAULT_PROJECT_ID`.
- **Acceso remoto:** el hub escucha ahora en `127.0.0.1`. Para usarlo desde otros equipos define `HOST=0.0.0.0` y
  `ORQESTRAI_API_TOKEN`.
- Pon estas variables en `~/.orqestrai/.env` para que las lean también los procesos MCP.

## 6. Datos que antes estaban en el código

Algunas reglas pasaron del código a la configuración de cada proyecto. Si las usabas, vuelve a definirlas:

- **Enrutado multi-repo:** en *Projects → Repositorios*, añade las palabras clave de cada backend y marca el repo por
  defecto. Comprueba el resultado con `PROJECT_ID=<id> cargo test --release sprint_routing_dry_run -- --ignored --nocapture`.
- **Instrucciones de prueba** de tu entorno local (stack, usuarios sembrados): en el mismo formulario del repo.
- **Entregables de Sprint Review** específicos: créalos con `POST /api/sprints/{id}/deliverables`.

## 7. Después de arrancar

- Reinicia los clientes MCP para que usen el binario nuevo (si no, no verán herramientas como `invariants_propose`).
- Revisa **Decisions / ADRs → Invariantes** y registra los críticos de cada proyecto.

## Volver atrás

Detén el hub, vuelve a la versión anterior del código (`git checkout <versión>` y `make build`) y restaura el respaldo
del paso 1. Las migraciones solo añaden tablas y columnas, pero un binario antiguo no arranca con una base de datos
que tiene migraciones que no conoce.

## Pasar a multiusuario (migración 31)

Al actualizar, la instalación todavía no tiene usuarios y **nada cambia hasta que creas el primero**: el token de instalación sigue funcionando igual.

1. Abre la UI. Verás **Crea la cuenta de administrador**.
   - Si ya entrabas con el token de instalación (cookie guardada), no hace falta nada más.
   - Si no, escribe el token de instalación (o el código de primer arranque del log) en el campo del código.
2. La cuenta se crea **sobre tu identidad actual** (`ORQESTRAI_OWNER_ID`, p. ej. `user-owner`), así que tus comentarios, decisiones y notificaciones siguen siendo tuyos.
3. Desde ese momento la API exige usuario o token. Tus scripts con `ORQESTRAI_API_TOKEN` siguen funcionando; para cada uno conviene crear un token de API con nombre y revocable.
4. Tus agentes por MCP stdio no se ven afectados.

Alternativa por terminal, con el hub detenido o en marcha:

```bash
./orqestrai user create --username <usuario> --name "<Tu nombre>" --role admin --link-owner
```
