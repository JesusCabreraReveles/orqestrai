# Manual de Configuración: Webhooks Entrantes de GitHub en OrqestrAI

Este manual detalla paso a paso cómo conectar los repositorios de GitHub con **OrqestrAI** mediante Webhooks entrantes para sincronización reactiva en tiempo real del ciclo de vida de Historias de Usuario, Sprints y Agentes autónomos.

---

## 🎯 ¿Qué hace esta integración?

Cuando los desarrolladores o agentes trabajan en GitHub, OrqestrAI reacciona automáticamente:
1. **`pull_request.opened` / `pull_request.synchronize`:**
   - Detecta la clave de la historia en la rama (`feat/OAI-12-rbac`), título (`OAI-12: Implementar RBAC`) o descripción del PR.
   - Mueve la historia automáticamente al estado **QA**.
   - Despierta de inmediato al **Autonomous Runner Supervisor** para que inicie la auditoría técnica de QA (EGM Audit) sin esperar al sondeo periódico.
   - Notifica al Product Owner en la bandeja de entrada del Dashboard.
2. **`pull_request.closed` (merged = true):**
   - Marca la historia como **DONE** en el Sprint activo.
   - Genera notificación de éxito para el Product Owner.
3. **`issue_comment.created`:**
   - Registra comentarios de code review o discusiones de GitHub directamente como notificaciones operativas vinculadas a la historia.

---

## 📋 Requisitos Previos

1. **Servidor OrqestrAI en ejecución:** Escuchando en el puerto configurado (por defecto `:3000`).
2. **URL Pública accesible desde Internet:**
   - Si estás en desarrollo local, puedes exponer tu puerto local con una herramienta como `ngrok`, `cloudflared` o `localtunnel`:
     ```bash
     ngrok http 3000
     # Obtendrás una URL como: https://abc123xyz.ngrok-free.app
     ```
   - Si estás en un servidor VPS/Cloud, usa tu dominio o IP pública:
     ```
     https://tu-dominio-orqestrai.com
     ```
3. **Secreto del Webhook (Shared Secret):**
   - Una cadena secreta segura generada aleatoriamente (ej. `openssl rand -hex 24`).

---

## ⚙️ Paso 1: Configurar la Variable de Entorno en OrqestrAI

En el entorno donde ejecutas `orqestrai serve`, define la variable `GITHUB_WEBHOOK_SECRET`:

```bash
export GITHUB_WEBHOOK_SECRET="tu_secreto_super_seguro_12345"
```
*(También puedes colocarlo dentro del archivo `.env` en la raíz del proyecto).*

> **Nota de Seguridad:** OrqestrAI valida criptográficamente cada petición entrante mediante **HMAC-SHA256** comparando el encabezado `X-Hub-Signature-256`. Si la firma no coincide o no es válida, la petición es rechazada con código `401 Unauthorized`. Si la variable no está configurada, el endpoint opera en modo permisivo para pruebas locales de desarrollo.

---

## 🌐 Paso 2: Crear el Webhook en tu Repositorio de GitHub

1. Entra a tu repositorio en GitHub: `https://github.com/tu-usuario/tu-repositorio`.
2. Ve a la pestaña **Settings** (Configuración) en la barra superior.
3. En la barra lateral izquierda, selecciona **Webhooks**.
4. Haz clic en el botón verde **Add webhook** (Agregar webhook).
5. Completa el formulario con los siguientes campos:

| Campo | Valor Requerido |
| :--- | :--- |
| **Payload URL** | `https://tu-url-publica/api/webhooks/github` (ej: `https://abc123xyz.ngrok-free.app/api/webhooks/github`) |
| **Content type** | Selecciona obligatoriamente **`application/json`** |
| **Secret** | El mismo valor definido en `GITHUB_WEBHOOK_SECRET` |
| **SSL verification** | Marca **Enable SSL verification** |

6. En la sección **"Which events would you like to trigger this webhook?"**:
   - Selecciona **"Let me select individual events."**
   - Marca las siguientes casillas:
     - ✅ **Pull requests**
     - ✅ **Issue comments**
7. Asegúrate de que la casilla **Active** esté marcada.
8. Haz clic en **Add webhook**.

---

## 🧪 Paso 3: Validar la Conexión (Ping Test)

1. Inmediatamente después de guardar, GitHub enviará un evento `ping`.
2. En GitHub, verás un check verde `✔` con código de respuesta `200 OK`.
3. En la pestaña **Recent Deliveries** de GitHub, la respuesta recibida debe ser:
   ```json
   {
     "status": "pong",
     "message": "GitHub Webhook configurado exitosamente en OrqestrAI"
   }
   ```
4. En los logs de OrqestrAI verás:
   ```text
   📥 [GitHub Webhook] Recibido evento 'ping' desde GitHub
   ```

---

## 🚀 Paso 4: Convención de Nombres para Enlazar Historias

Para que OrqestrAI detecte automáticamente la historia vinculada al Pull Request, incluye la clave de la historia (ej. `OAI-12`, `OAI-S1501`, `story-88a0924e`) en cualquiera de los siguientes lugares:

1. **En el nombre de la rama (Branch):**
   ```bash
   git checkout -b feat/OAI-12-rbac-security
   ```
2. **O en el título del Pull Request:**
   ```text
   feat: [OAI-12] Implementación de middleware RBAC
   ```
3. **O en el cuerpo del Pull Request:**
   ```markdown
   Closes OAI-12. Implementa control de acceso basado en roles para OrqestrAI.
   ```

Al abrir o actualizar el PR, OrqestrAI moverá de inmediato la historia a `qa`, emitirá el evento SSE a la UI y activará al Runner Supervisor para auditar el cambio.
