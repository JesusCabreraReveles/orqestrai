#!/usr/bin/env python3
"""Datos ficticios para demos y para las capturas del README: proyecto "Acme Store" (tienda online).

Uso (sobre una base de datos de demostración, nunca la tuya):
    ./target/release/orqestrai --db "sqlite://demo.db?mode=rwc" serve --port 3300   # crea el esquema
    python3 scripts/seed_demo.py demo.db
    ./target/release/orqestrai --db "sqlite://demo.db" user create --username ana --name "Ana Ruiz" --role admin
"""
import random
import sqlite3
import sys
from datetime import datetime, timedelta

random.seed(7)
db = sqlite3.connect(sys.argv[1])
db.execute("PRAGMA foreign_keys = OFF")
P = "proj-acme"


def ts(d: datetime) -> str:
    return d.strftime("%Y-%m-%d %H:%M:%S")


NOW = datetime(2026, 12, 3, 11, 0)
db.execute("DELETE FROM projects WHERE id = ?", (P,))
db.execute(
    "INSERT INTO projects (id, name, slug, description, methodology, created_at) VALUES (?,?,?,?,?,?)",
    (P, "Acme Store", "acme-store", "Tienda online: catálogo, carrito, checkout y pagos", "scrum", ts(NOW - timedelta(days=45))),
)

# ── equipo de agentes
agents = [
    ("agent-architect", "Architect", "architect", "anthropic", "claude-opus"),
    ("agent-techlead", "Tech Lead", "tech_lead", "anthropic", "claude-sonnet"),
    ("agent-backend", "Backend Developer", "developer", "anthropic", "claude-sonnet"),
    ("agent-frontend", "Frontend Developer", "developer", "google", "gemini-pro"),
    ("agent-qa", "QA Auditor", "qa", "google", "gemini-pro"),
    ("agent-sm", "Scrum Master", "scrum_master", "anthropic", "claude-haiku"),
]
for a in agents:
    db.execute(
        "INSERT OR REPLACE INTO agents (id, project_id, name, role, provider, model_name, status) VALUES (?,?,?,?,?,?, 'active')",
        (a[0], P, a[1], a[2], a[3], a[4]),
    )

# ── épicas
epics = [
    ("epic-catalog", "Catálogo y búsqueda", "#6366f1"),
    ("epic-checkout", "Carrito y checkout", "#10b981"),
    ("epic-payments", "Pagos", "#f59e0b"),
    ("epic-accounts", "Cuentas de cliente", "#ec4899"),
]
for e in epics:
    db.execute("INSERT OR REPLACE INTO epics (id, project_id, title, description, status, color) VALUES (?,?,?,?, 'active', ?)", (e[0], P, e[1], "", e[2]))

# ── sprints
sprints = [
    ("sp-acme-1", "Sprint 1: Catálogo navegable", "completed", NOW - timedelta(days=30), NOW - timedelta(days=17), 21, 21, 21),
    ("sp-acme-2", "Sprint 2: Carrito persistente", "completed", NOW - timedelta(days=16), NOW - timedelta(days=3), 24, 26, 23),
    ("sp-acme-3", "Sprint 3: Checkout y pagos con tarjeta", "active", NOW - timedelta(days=2), NOW + timedelta(days=11), 26, 26, None),
]
for s in sprints:
    db.execute(
        """INSERT OR REPLACE INTO sprints (id, project_id, name, status, goal, capacity_sp, committed_sp, velocity_sp,
           start_date, end_date, started_at, ended_at, max_tokens_budget) VALUES (?,?,?,?,?,?,?,?,?,?,?,?, 3000000)""",
        (s[0], P, s[1], s[2], "Que un cliente pueda pagar su pedido con tarjeta de principio a fin" if s[2] == "active" else "",
         s[5], s[6], s[7], s[3].strftime("%Y-%m-%d"), s[4].strftime("%Y-%m-%d"), ts(s[3]), ts(s[4]) if s[2] == "completed" else None),
    )

# ── historias: (código, título, épica, sprint, estado, puntos, agente, días desde inicio del sprint hasta done)
S = [
    # Sprint 1
    ("ACME-101", "Listado de productos con paginación", "epic-catalog", "sp-acme-1", "done", 5, "agent-backend"),
    ("ACME-102", "Ficha de producto con galería de imágenes", "epic-catalog", "sp-acme-1", "done", 3, "agent-frontend"),
    ("ACME-103", "Búsqueda por texto con filtros de precio", "epic-catalog", "sp-acme-1", "done", 8, "agent-backend"),
    ("ACME-104", "Categorías en el menú principal", "epic-catalog", "sp-acme-1", "done", 2, "agent-frontend"),
    ("ACME-105", "Caché de catálogo en el borde", "epic-catalog", "sp-acme-1", "done", 3, "agent-backend"),
    # Sprint 2
    ("ACME-201", "Carrito persistente entre dispositivos", "epic-checkout", "sp-acme-2", "done", 8, "agent-backend"),
    ("ACME-202", "Mini-carrito en la cabecera", "epic-checkout", "sp-acme-2", "done", 3, "agent-frontend"),
    ("ACME-203", "Registro e inicio de sesión de clientes", "epic-accounts", "sp-acme-2", "done", 5, "agent-backend"),
    ("ACME-204", "Recuperación de contraseña por email", "epic-accounts", "sp-acme-2", "done", 3, "agent-backend"),
    ("ACME-205", "Lista de deseos", "epic-accounts", "sp-acme-2", "done", 2, "agent-frontend"),
    ("ACME-206", "Stock en tiempo real en la ficha", "epic-catalog", "sp-acme-2", "done", 3, "agent-backend"),
    # Sprint 3 (activo)
    ("ACME-301", "Formulario de dirección de envío con validación", "epic-checkout", "sp-acme-3", "done", 3, "agent-frontend"),
    ("ACME-302", "Cálculo de gastos de envío por zona", "epic-checkout", "sp-acme-3", "done", 5, "agent-backend"),
    ("ACME-303", "Pago con tarjeta mediante pasarela externa", "epic-payments", "sp-acme-3", "review", 8, "agent-backend"),
    ("ACME-304", "Página de confirmación de pedido", "epic-checkout", "sp-acme-3", "qa", 2, "agent-frontend"),
    ("ACME-305", "Webhook de confirmación de la pasarela", "epic-payments", "sp-acme-3", "in_progress", 5, "agent-backend"),
    ("ACME-306", "Email de confirmación con resumen del pedido", "epic-checkout", "sp-acme-3", "ready", 3, "agent-backend"),
    # Backlog
    ("ACME-401", "Cupones de descuento", "epic-checkout", None, "backlog", 5, None),
    ("ACME-402", "Pago con monedero digital", "epic-payments", None, "backlog", 8, None),
    ("ACME-403", "Historial de pedidos del cliente", "epic-accounts", None, "backlog", 3, None),
    ("ACME-404", "Reseñas y valoraciones de productos", "epic-catalog", None, "backlog", 5, None),
    ("ACME-405", "Devoluciones desde la cuenta del cliente", "epic-accounts", None, "backlog", 8, None),
]
AC = {
    "ACME-303": "1. El cliente paga con tarjeta sin salir del checkout.\n2. Si la pasarela rechaza el pago se muestra el motivo y el carrito se conserva.\n3. Nunca se guardan datos de tarjeta en nuestros servidores.\n4. Tests de integración con el entorno de pruebas de la pasarela.",
}
sprint_start = {s[0]: s[3] for s in sprints}
flow = ["backlog", "ready", "in_progress", "qa", "review", "done"]
pos_in_sprint = {}
db.execute("DELETE FROM story_state_transitions WHERE project_id = ?", (P,))
for i, (code, title, epic, sp, status, pts, agent) in enumerate(S):
    sid = "story-" + code.lower()
    tokens = random.randint(60_000, 420_000) if status != "backlog" else 0
    cost = round(tokens / 1_000_000 * 3.2, 3)
    db.execute(
        """INSERT OR REPLACE INTO stories (id, project_id, sprint_id, title, description, acceptance_criteria, status, story_points,
           estimated_tokens, consumed_tokens, consumed_cost_usd, assigned_agent_id, tags, epic_id, created_at, updated_at)
           VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)""",
        (sid, P, sp, f"{code}: {title}", f"Como cliente de Acme Store quiero: {title.lower()}.",
         AC.get(code, "1. Cumple el comportamiento descrito.\n2. Tiene tests automatizados.\n3. Documentado en el changelog."),
         status, pts, pts * 50_000, tokens, cost, agent, "refinement,architect-approved" if sp else "", epic,
         ts(NOW - timedelta(days=40 - i)), ts(NOW - timedelta(hours=i))),
    )
    db.execute("DELETE FROM story_state_transitions WHERE story_id = ?", (sid,))
    if not sp:
        continue
    pos = pos_in_sprint.get(sp, 0)
    pos_in_sprint[sp] = pos + 1
    start = sprint_start[sp] + timedelta(hours=9)
    # cada historia empieza un par de días después de la anterior: el burndown baja de forma escalonada
    t = start + timedelta(hours=pos * 44 + random.randint(0, 12))
    steps = flow[: flow.index(status) + 1]
    for a, b in zip(steps, steps[1:]):
        t += timedelta(hours=random.randint(10, 30) if b in ("in_progress", "qa") else random.randint(2, 10))
        if t > NOW:
            t = NOW - timedelta(minutes=random.randint(10, 300))
        db.execute(
            "INSERT INTO story_state_transitions (id, story_id, sprint_id, project_id, from_status, to_status, agent_id, reason, timestamp) VALUES (?,?,?,?,?,?,?,?,?)",
            (f"tr-{sid}-{b}", sid, sp, P, a, b, agent, "", ts(t)),
        )
    # tareas
    titles = ["Modelo de datos y migración", "Endpoint y validaciones", "Tests de integración", "Documentación y changelog"]
    if agent == "agent-frontend":
        titles = ["Componente y estados de carga", "Accesibilidad y responsive", "Tests de componente"]
    for j, tt in enumerate(titles):
        tstatus = "done" if status in ("qa", "review", "done") else ("done" if status == "in_progress" and j < 2 else "todo")
        db.execute("INSERT OR REPLACE INTO tasks (id, story_id, title, status, assigned_agent_id, consumed_tokens) VALUES (?,?,?,?,?,?)",
                   (f"task-{sid}-{j}", sid, tt, tstatus, agent, random.randint(8_000, 90_000) if tstatus == "done" else 0))

# ── actividad del runner (FinOps, analítica, consola)
db.execute("DELETE FROM daemon_run_logs WHERE story_id LIKE 'story-acme-%'")
n = 0
for code, title, epic, sp, status, pts, agent in S:
    if not sp or status in ("backlog", "ready"):
        continue
    sid = "story-" + code.lower()
    t0 = sprint_start[sp] + timedelta(hours=random.randint(10, 60))
    events = [("agent-techlead", "tech_lead", "tasks_planned", f"🧭 Tech Lead planificó 4 tareas para '{code}'", 35_000)]
    for k in range(random.randint(2, 4)):
        events.append((agent, "developer", "task_completed", f"✅ {agent.split('-')[1].title()} completó una tarea de '{code}'", random.randint(40_000, 140_000)))
    if random.random() < 0.25:
        events.append((agent, "developer", "task_failed", f"⚠️ Fallo transitorio en '{code}' (reintento)", random.randint(10_000, 30_000)))
    if status in ("qa", "review", "done"):
        events.append((None, "qa", "verify_passed", f"✅ Verificación automática de '{code}' superada en {random.randint(40, 300)} s", 0))
        if random.random() < 0.3:
            events.append(("agent-qa", "qa", "qa_audit_failed", f"⚠️ QA rechazó '{code}': falta un test de error de red", 45_000))
        if status in ("review", "done"):
            events.append(("agent-qa", "qa", "qa_audit_passed", f"🔍 QA aprobó '{code}' y se integró en la rama del sprint", 52_000))
    for k, (ag, role, ev, msg, tok) in enumerate(events):
        n += 1
        db.execute(
            "INSERT INTO daemon_run_logs (id, story_id, agent_id, role, event_type, status, message, tokens_used, cost_usd, created_at) VALUES (?,?,?,?,?,?,?,?,?,?)",
            (f"log-acme-{n}", sid, ag, role, ev, "ok", msg, tok, round(tok / 1_000_000 * 3.2, 4), ts(min(NOW, t0 + timedelta(hours=k * 3)))),
        )

# ── invariantes y decisiones
db.execute("DELETE FROM project_invariants WHERE project_id = ?", (P,))
inv = [
    ("inv-acme-1", "pagos", "Sin datos de tarjeta en nuestra BD", "Los datos de tarjeta solo viajan a la pasarela.", "critical", "PO", "active",
     "Ningún modelo, log ni tabla almacena PAN, CVV o fecha de caducidad"),
    ("inv-acme-2", "api", "Precios siempre en céntimos", "Evita errores de redondeo.", "error", "Arquitectura", "active",
     "Los importes se representan como enteros en céntimos, nunca como float"),
    ("inv-acme-3", "frontend", "Accesibilidad AA en el checkout", "", "warning", "Propuesto por Architect · aprobado por el PO (Ana Ruiz)", "active",
     "Todo control del checkout tiene etiqueta accesible y contraste AA"),
    ("inv-acme-4", "api", "Idempotencia en webhooks de pago", "", "error", "Propuesto por Architect", "draft",
     "Los webhooks de la pasarela se procesan de forma idempotente por id de evento"),
]
for i in inv:
    db.execute(
        "INSERT INTO project_invariants (id, project_id, domain, title, description, severity, authority, scope, condition, constraint_ir_yaml, status) VALUES (?,?,?,?,?,?,?,'*',?,'',?)",
        (i[0], P, i[1], i[2], i[3], i[4], i[5], i[7], i[6]),
    )
db.execute("DELETE FROM decisions WHERE project_id = ?", (P,))
decs = [
    ("ADR-ACME01", "Pasarela de pagos externa con tokenización", "architecture", "Necesitamos cobrar con tarjeta sin entrar en el alcance PCI completo.",
     "Integramos una pasarela externa con formulario alojado y tokenización.", "El alcance PCI se reduce a SAQ-A.", "agent", "agent-architect"),
    ("ADR-ACME02", "Carrito en servidor con sesión anónima", "architecture", "El carrito debe sobrevivir entre dispositivos.",
     "El carrito vive en el servidor, ligado a una sesión anónima que se fusiona al iniciar sesión.", "", "agent", "agent-architect"),
    ("ADR-ACME03", "Gastos de envío gratis a partir de 50 €", "product", "Mejorar la conversión del checkout.",
     "Envío gratuito para pedidos de 50 € o más en la península.", "", "human_po", "user-ana"),
]
for d in decs:
    db.execute(
        "INSERT INTO decisions (id, project_id, title, category, status, context, decision, consequences, author_type, author_id, created_at) VALUES (?,?,?,?, 'accepted', ?,?,?,?,?,?)",
        (d[0], P, d[1], d[2], d[3], d[4], d[5], d[6], d[7], ts(NOW - timedelta(days=random.randint(3, 30)))),
    )

# ── entregables de la Sprint Review (sprint activo)
db.execute("DELETE FROM sprint_deliverables WHERE project_id = ?", (P,))
dels = [
    (1, "Checkout con dirección y envío", "feature", "El cliente completa dirección y ve el coste de envío por zona",
     "Añade un producto, ve al checkout y escribe una dirección de Madrid y otra de Canarias", "El coste cambia según la zona; con 50 € o más es gratis",
     '["story-acme-301","story-acme-302"]', '["ACME-301: Formulario de dirección de envío","ACME-302: Cálculo de gastos de envío por zona"]'),
    (2, "Pago con tarjeta", "feature", "Pago de principio a fin con la tarjeta de pruebas de la pasarela",
     "Usa la tarjeta de pruebas 4242 4242 4242 4242 y luego una que la pasarela rechace", "Pedido confirmado; con la rechazada, mensaje claro y carrito intacto",
     '["story-acme-303","story-acme-304"]', '["ACME-303: Pago con tarjeta mediante pasarela externa","ACME-304: Página de confirmación de pedido"]'),
]
for d in dels:
    db.execute(
        """INSERT INTO sprint_deliverables (id, project_id, sprint_id, number, title, icon_type, tag, what_to_evaluate, test_instruction, expected_outcome, linked_story_ids, technical_titles)
           VALUES (?,?,?,?,?, 'check', ?, ?,?,?,?,?)""",
        (f"del-acme-{d[0]}", P, "sp-acme-3", d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]),
    )

# ── sesión de refinamiento
db.execute("DELETE FROM refinement_messages WHERE session_id = 'ref-acme-1'")
db.execute("DELETE FROM refinement_participants WHERE session_id = 'ref-acme-1'")
db.execute(
    "INSERT OR REPLACE INTO refinement_sessions (id, project_id, title, goal, status, cost_budget_usd, consumed_cost_usd, created_at) VALUES (?,?,?,?, 'active', 2.0, 0.41, ?)",
    ("ref-acme-1", P, "Cupones de descuento", "Definir el alcance de ACME-401 y sus criterios de aceptación", ts(NOW - timedelta(hours=5))),
)
for ag, alias in [("agent-architect", "Architect"), ("agent-backend", "Backend"), ("agent-qa", "QA")]:
    db.execute("INSERT INTO refinement_participants (session_id, agent_id, role_alias) VALUES (?,?,?)", ("ref-acme-1", ag, alias))
msgs = [
    ("user-ana", "human", "Queremos cupones de porcentaje y de importe fijo. ¿Qué necesitáis para estimarlo? @Architect"),
    ("agent-architect", "agent", "Propongo modelar el cupón como regla aplicada al carrito en el servidor, con caducidad y límite de usos. Importes en céntimos, como dice el invariante de precios."),
    ("agent-backend", "agent", "Necesitamos decidir si un cupón se puede combinar con el envío gratuito. Si no, el cálculo es más simple: 5 puntos."),
    ("agent-qa", "agent", "Criterios que auditaré: cupón caducado, límite de usos agotado, y que nunca deje el total por debajo de 0."),
    ("user-ana", "human", "No se combinan con el envío gratuito. Adelante con 5 puntos."),
]
for k, (snd, typ, content) in enumerate(msgs):
    db.execute(
        "INSERT INTO refinement_messages (id, session_id, sender_id, sender_type, content, mentions_json, token_count, cost_usd, created_at) VALUES (?,?,?,?,?, '[]', ?, ?, ?)",
        (f"msg-acme-{k}", "ref-acme-1", snd, typ, content, 900 if typ == "agent" else 0, 0.08 if typ == "agent" else 0, ts(NOW - timedelta(hours=5) + timedelta(minutes=k * 4))),
    )

db.execute("UPDATE daemon_state SET is_enabled = 0, target_project_id = ?, autonomy_scope = 'project'", (P,))
db.commit()
print("demo lista:", db.execute("SELECT COUNT(*) FROM stories WHERE project_id = ?", (P,)).fetchone()[0], "historias")

# ── métricas de tokens (FinOps)
db.execute("DELETE FROM token_metrics WHERE project_id = ?", (P,))
models = {"agent-backend": ("anthropic", "claude-sonnet"), "agent-frontend": ("google", "gemini-pro"), "agent-qa": ("google", "gemini-pro"),
          "agent-techlead": ("anthropic", "claude-sonnet"), "agent-architect": ("anthropic", "claude-opus")}
m = 0
for code, title, epic, sp, status, pts, agent in S:
    if not sp or status in ("backlog", "ready"):
        continue
    sid = "story-" + code.lower()
    base = sprint_start[sp]
    for phase, ag in [("refinement", "agent-architect"), ("planning", "agent-techlead"), ("implementation", agent), ("implementation", agent), ("qa", "agent-qa")]:
        if phase == "qa" and status in ("in_progress",):
            continue
        m += 1
        total = random.randint(20_000, 60_000) if phase in ("refinement", "planning", "qa") else random.randint(90_000, 260_000)
        prompt = int(total * 0.7)
        prov, model = models[ag]
        rate = 15.0 if model == "claude-opus" else (3.0 if prov == "anthropic" else 1.25)
        db.execute(
            """INSERT INTO token_metrics (id, project_id, sprint_id, story_id, agent_id, prompt_tokens, completion_tokens, cached_tokens, total_tokens, cost_usd, phase, timestamp, attempt, outcome, provider, model)
               VALUES (?,?,?,?,?,?,?,?,?,?,?,?,1,'accepted',?,?)""",
            (f"MET-ACME-{m}", P, sp, sid, ag, prompt, total - prompt, int(prompt * 0.3), total, round(total / 1_000_000 * rate, 4), phase,
             ts(min(NOW, base + timedelta(hours=random.randint(4, 200)))), prov, model),
        )
db.commit()
print("métricas:", m)
