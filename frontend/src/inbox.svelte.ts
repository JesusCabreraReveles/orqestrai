// Bandeja "Esperando por ti" del proyecto actual (GET /api/projects/{id}/inbox): todo lo que espera
// una acción del Product Owner. La comparten la barra lateral (contador) y la vista de la bandeja.

import { onEvent, onReconnect } from './events';

export interface InboxItem {
  kind:
    | 'circuit_breaker'
    | 'review'
    | 'blocked'
    | 'approval'
    | 'plan_review'
    | 'assigned_to_you'
    | 'refinement_draft'
    | 'invariant_draft'
    | 'decision';
  action: string;
  title: string;
  detail: string | null;
  story_id: string | null;
  ref_id: string | null;
  view: string;
  since: string | null;
}

export const inbox = $state<{ projectId: string; items: InboxItem[]; loaded: boolean }>({
  projectId: '',
  items: [],
  loaded: false,
});

export async function loadInbox(projectId: string): Promise<void> {
  if (!projectId) {
    inbox.projectId = '';
    inbox.items = [];
    return;
  }
  try {
    const res = await fetch(`/api/projects/${encodeURIComponent(projectId)}/inbox`);
    if (!res.ok) return;
    const data: { items: InboxItem[] } = await res.json();
    inbox.projectId = projectId;
    inbox.items = data.items;
    inbox.loaded = true;
  } catch {
    // sin conexión: se conserva el último estado conocido
  }
}

let timer: ReturnType<typeof setTimeout> | null = null;

/** Recarga agrupada: varios eventos seguidos producen una sola petición. */
export function scheduleInboxRefresh(delayMs = 700): void {
  if (!inbox.projectId) return;
  if (timer) clearTimeout(timer);
  timer = setTimeout(() => loadInbox(inbox.projectId), delayMs);
}

// Eventos que pueden cambiar lo que espera por el PO
const EVENTS = [
  'story_updated', 'story_created', 'story_deleted', 'task_created', 'task_deleted',
  'sprint_activated', 'sprint_closed', 'sprint_updated',
  'decision_created', 'invariant_changed',
  'refinement_draft_created', 'refinement_draft_updated', 'refinement_draft_approved', 'refinement_draft_rejected',
  'daemon_state_changed',
];

let listening = false;

/** Engancha la bandeja a los eventos en vivo (una sola vez). */
export function listenInbox(): void {
  if (listening) return;
  listening = true;
  for (const e of EVENTS) onEvent(e, () => scheduleInboxRefresh());
  onReconnect(() => scheduleInboxRefresh(0));
}
