// Retrabajo del proyecto actual (GET /api/projects/{id}/rework): historias rechazadas por el PO
// y si siguen en corrección o ya las atendió un agente (OAI-S1534 / OAI-S1536).

export interface Remediation {
  summary: string;
  at: string;
  agent_id: string | null;
  commit: string | null;
}

export interface ReworkInfo {
  story_id: string;
  source: 'sprint_review' | 'board_review';
  state: 'in_correction' | 'attended';
  observation: string;
  rejected_at: string | null;
  remediation: Remediation | null;
}

export const rework = $state<{ projectId: string; byStory: Record<string, ReworkInfo> }>({
  projectId: '',
  byStory: {},
});

let timer: ReturnType<typeof setTimeout> | null = null;

export async function loadRework(projectId: string): Promise<void> {
  if (!projectId) {
    rework.projectId = '';
    rework.byStory = {};
    return;
  }
  try {
    const res = await fetch(`/api/projects/${encodeURIComponent(projectId)}/rework`);
    if (!res.ok) return;
    const list: ReworkInfo[] = await res.json();
    rework.projectId = projectId;
    rework.byStory = Object.fromEntries(list.map(r => [r.story_id, r]));
  } catch {
    // sin conexión: se conserva el último estado conocido
  }
}

/** Recarga agrupada: varios eventos seguidos producen una sola petición. */
export function scheduleReworkRefresh(projectId: string, delayMs = 600): void {
  if (timer) clearTimeout(timer);
  timer = setTimeout(() => loadRework(projectId), delayMs);
}
