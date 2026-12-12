<script lang="ts">
  // Retrospectiva basada en evidencia: cómo trabajó el equipo en un sprint, calculado sin LLM a partir
  // de rechazos, turnos de agentes, tokens y bloqueos. Un sprint activo se ve en vivo; uno cerrado, con
  // la foto que se guardó al cerrarlo.
  import { onDestroy } from 'svelte';
  import { onEvent } from '../../events';
  import { RotateCcw, AlertTriangle, RefreshCw, History } from 'lucide-svelte';

  interface Count { key: string; label: string; count: number }
  interface RoleStats { role: string; turns: number; failed_turns: number; rework: number; models: string[]; rules_versions: number[] }
  interface StoryLine { id: string; title: string; status: string; points: number; rework: number; tokens: number; blocked: boolean }
  interface RoleChange { role_id: string; version: number; note: string | null; author_id: string | null; created_at: string }
  interface SprintSummary {
    sprint_id: string; name: string; status: string; started_at: string | null; ended_at: string | null;
    duration_hours: number | null; stories_total: number; stories_done: number; points_committed: number;
    points_done: number; delivered: number; audited: number; first_pass: number; first_pass_rate: number | null;
    rework_total: number; tokens_total: number; tokens_per_done_story: number | null;
  }
  interface RetroReport {
    project_id: string; goal: string | null; live: boolean; generated_at: string; summary: SprintSummary;
    po_rejections: number; rework_by_source: Count[]; rework_by_cause: Count[]; unclassified: number;
    roles: RoleStats[]; resumes: number; cost_usd: number; blocked_now: number; block_events: number;
    role_changes: RoleChange[]; stories: StoryLine[]; previous: SprintSummary[]; notes: string[];
  }

  interface Props { projectId: string }
  let { projectId }: Props = $props();

  let sprints = $state<SprintSummary[]>([]);
  let selectedId = $state<string | null>(null);
  let report = $state<RetroReport | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);

  const ROLE_LABEL: Record<string, string> = {
    developer: 'Desarrollo', qa: 'QA', tech_lead: 'Tech Lead', architect: 'Arquitectura', scrum_master: 'Scrum Master',
  };
  const STATUS_LABEL: Record<string, string> = {
    backlog: 'Backlog', ready: 'Lista', in_progress: 'En curso', qa: 'QA', review: 'Review', done: 'Hecha',
  };

  async function loadList(pid: string) {
    try {
      const res = await fetch(`/api/projects/${encodeURIComponent(pid)}/retrospectives`);
      if (!res.ok) throw new Error(await res.text());
      sprints = await res.json();
      if (!selectedId || !sprints.some(s => s.sprint_id === selectedId)) selectedId = sprints[0]?.sprint_id ?? null;
    } catch {
      error = 'No se pudo cargar la lista de sprints.';
    }
  }

  async function loadReport(sid: string) {
    loading = true;
    error = null;
    try {
      const res = await fetch(`/api/sprints/${encodeURIComponent(sid)}/retrospective`);
      if (!res.ok) throw new Error(await res.text());
      report = await res.json();
    } catch {
      error = 'No se pudo calcular la retrospectiva de este sprint.';
      report = null;
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    if (projectId) {
      selectedId = null;
      report = null;
      loadList(projectId);
    }
  });
  $effect(() => {
    if (selectedId) loadReport(selectedId);
  });

  // Un sprint activo se recalcula cuando algo cambia
  let timer: ReturnType<typeof setTimeout> | null = null;
  function refreshSoon() {
    if (!report?.live || !selectedId) return;
    if (timer) clearTimeout(timer);
    const sid = selectedId;
    timer = setTimeout(() => loadReport(sid), 1000);
  }
  const offs = ['story_updated', 'story_created', 'story_deleted', 'daemon_activity'].map(e => onEvent(e, refreshSoon));
  offs.push(
    onEvent('sprint_closed', async () => {
      if (!projectId) return;
      await loadList(projectId);
      if (selectedId) await loadReport(selectedId);
    })
  );
  onDestroy(() => {
    offs.forEach(off => off());
    if (timer) clearTimeout(timer);
  });

  function pct(r: number | null): string {
    return r === null ? '—' : `${Math.round(r * 100)} %`;
  }
  function num(n: number | null): string {
    return n === null ? '—' : n.toLocaleString();
  }
  function hours(h: number | null): string {
    if (h === null) return '—';
    return h < 48 ? `${h} h` : `${Math.round(h / 24)} días`;
  }
  function fmtDate(s: string | null): string {
    if (!s) return '';
    const d = new Date(/[zZ]|[+-]\d\d:?\d\d$/.test(s) ? s : s.replace(' ', 'T') + 'Z');
    return isNaN(d.getTime()) ? s : d.toLocaleString();
  }

  // Comparación con el promedio de los sprints anteriores que tienen datos
  function avg(vals: (number | null)[]): number | null {
    const v = vals.filter((x): x is number => x !== null);
    return v.length ? v.reduce((a, b) => a + b, 0) / v.length : null;
  }
  let prev = $derived(report?.previous ?? []);
  let prevFirstPass = $derived(avg(prev.map(p => p.first_pass_rate)));
  let prevReworkPerStory = $derived(avg(prev.map(p => (p.delivered > 0 ? p.rework_total / p.delivered : null))));
  let prevTokens = $derived(avg(prev.map(p => p.tokens_per_done_story)));
  let reworkPerStory = $derived(report && report.summary.delivered > 0 ? report.summary.rework_total / report.summary.delivered : null);
  let maxCause = $derived(Math.max(1, ...(report?.rework_by_cause ?? []).map(c => c.count)));

  /** Texto de comparación: "+12 pts vs. 3 sprints anteriores". `better` dice si subir es bueno. */
  function delta(cur: number | null, base: number | null, kind: 'pct' | 'ratio' | 'tokens', better: 'up' | 'down') {
    if (cur === null || base === null) return null;
    const d = cur - base;
    if (Math.abs(d) < (kind === 'tokens' ? 1 : 0.005)) return { text: 'igual que antes', tone: 'flat' };
    const text = kind === 'pct' ? `${d > 0 ? '+' : ''}${Math.round(d * 100)} pts` : kind === 'tokens' ? `${d > 0 ? '+' : ''}${Math.round(d).toLocaleString()}` : `${d > 0 ? '+' : ''}${d.toFixed(2)}`;
    const good = better === 'up' ? d > 0 : d < 0;
    return { text: `${text} vs. promedio anterior`, tone: good ? 'good' : 'bad' };
  }
</script>

<div class="flex-1 min-h-0 overflow-y-auto pr-1 space-y-4">
  <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)] gap-3 flex-wrap">
    <div>
      <div class="flex items-center gap-2">
        <RotateCcw size={20} class="text-[var(--accent-cyan)]" />
        <h2 class="text-base font-bold text-[var(--text-primary)]">Retrospectiva</h2>
        {#if report}
          {#if report.live}
            <span class="text-[10px] font-bold px-2 py-0.5 rounded-full bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] border border-[var(--border-subtle)]">En vivo</span>
          {:else}
            <span class="text-[10px] font-semibold px-2 py-0.5 rounded-full bg-[var(--bg-subtle)] text-[var(--text-secondary)] border border-[var(--border-subtle)]" title="Foto guardada al cerrar el sprint">
              Cerrado · {fmtDate(report.generated_at)}
            </span>
          {/if}
        {/if}
      </div>
      <p class="text-[11px] text-[var(--text-muted)] mt-1">
        Cómo trabajó el equipo, medido con lo que registró el hub: rechazos y sus causas, turnos de agentes, tokens y bloqueos. Sin LLM.
      </p>
    </div>
    <div class="flex items-center gap-2">
      <select
        bind:value={selectedId}
        class="text-xs px-2.5 py-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-card)] text-[var(--text-primary)] cursor-pointer max-w-72"
        aria-label="Sprint"
      >
        {#each sprints as s (s.sprint_id)}
          <option value={s.sprint_id}>{s.name}{s.status === 'active' ? ' (activo)' : ''}</option>
        {/each}
      </select>
      <button
        type="button"
        onclick={() => selectedId && loadReport(selectedId)}
        class="flex items-center gap-1.5 text-[11px] font-semibold px-2.5 py-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] text-[var(--text-secondary)] cursor-pointer"
      >
        <RefreshCw size={13} class={loading ? 'animate-spin' : ''} />
        Actualizar
      </button>
    </div>
  </div>

  {#if error}
    <div class="p-3 rounded-xl border border-rose-500/30 bg-rose-500/10 text-rose-400 text-xs">{error}</div>
  {/if}

  {#if !report && !loading && sprints.length === 0 && !error}
    <div class="flex-1 flex flex-col items-center justify-center text-center py-16 gap-2">
      <History size={32} class="text-[var(--accent-cyan)]" />
      <p class="text-sm font-semibold text-[var(--text-primary)]">Aún no hay sprints activos ni cerrados</p>
      <p class="text-[11px] text-[var(--text-muted)] max-w-sm">La retrospectiva aparece en cuanto el proyecto tenga un sprint en marcha.</p>
    </div>
  {/if}

  {#if report}
    {@const s = report.summary}
    {@const fp = delta(s.first_pass_rate, prevFirstPass, 'pct', 'up')}
    {@const rw = delta(reworkPerStory, prevReworkPerStory, 'ratio', 'down')}
    {@const tk = delta(s.tokens_per_done_story, prevTokens, 'tokens', 'down')}
    {#if report.goal}
      <p class="text-xs text-[var(--text-secondary)]"><span class="font-semibold text-[var(--text-primary)]">Meta:</span> {report.goal}</p>
    {/if}

    {#each report.notes as note}
      <div class="flex items-start gap-2 p-2.5 rounded-lg border border-amber-500/30 bg-amber-500/10 text-[11px] text-[var(--text-secondary)]">
        <AlertTriangle size={14} class="text-amber-400 shrink-0 mt-px" />
        <span>{note}</span>
      </div>
    {/each}

    <!-- Cifras clave -->
    <div class="grid grid-cols-2 lg:grid-cols-5 gap-3">
      <div class="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] p-3">
        <div class="text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">Historias hechas</div>
        <div class="text-xl font-bold text-[var(--text-primary)] mt-1">{s.stories_done}<span class="text-sm text-[var(--text-muted)]"> / {s.stories_total}</span></div>
        <div class="text-[10px] text-[var(--text-muted)]">{s.points_done} de {s.points_committed} puntos</div>
      </div>
      <div class="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] p-3" title="De las historias entregadas que pasaron por verificación automática o QA, las que no tuvieron ningún rechazo. Las hechas sin QA no cuentan.">
        <div class="text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">QA a la primera</div>
        <div class="text-xl font-bold text-[var(--text-primary)] mt-1">{pct(s.first_pass_rate)}</div>
        <div class="text-[10px] text-[var(--text-muted)]">{s.audited > 0 ? `${s.first_pass} de ${s.audited} auditadas` : `ninguna de las ${s.delivered} entregadas pasó por QA`}</div>
        {#if fp}<div class="text-[10px] mt-0.5 {fp.tone === 'good' ? 'text-emerald-400' : fp.tone === 'bad' ? 'text-rose-400' : 'text-[var(--text-muted)]'}">{fp.text}</div>{/if}
      </div>
      <div class="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] p-3">
        <div class="text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">Rechazos</div>
        <div class="text-xl font-bold text-[var(--text-primary)] mt-1">{s.rework_total}</div>
        <div class="text-[10px] text-[var(--text-muted)]">{report.po_rejections} del PO · {reworkPerStory === null ? '—' : reworkPerStory.toFixed(2)} por historia</div>
        {#if rw}<div class="text-[10px] mt-0.5 {rw.tone === 'good' ? 'text-emerald-400' : rw.tone === 'bad' ? 'text-rose-400' : 'text-[var(--text-muted)]'}">{rw.text}</div>{/if}
      </div>
      <div class="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] p-3">
        <div class="text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">Tokens por historia hecha</div>
        <div class="text-xl font-bold text-[var(--text-primary)] mt-1">{num(s.tokens_per_done_story)}</div>
        <div class="text-[10px] text-[var(--text-muted)]">{num(s.tokens_total)} en total · ${report.cost_usd.toFixed(2)}</div>
        {#if tk}<div class="text-[10px] mt-0.5 {tk.tone === 'good' ? 'text-emerald-400' : tk.tone === 'bad' ? 'text-rose-400' : 'text-[var(--text-muted)]'}">{tk.text}</div>{/if}
      </div>
      <div class="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] p-3">
        <div class="text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">Duración y bloqueos</div>
        <div class="text-xl font-bold text-[var(--text-primary)] mt-1">{s.status === 'active' ? 'En curso' : hours(s.duration_hours)}</div>
        <div class="text-[10px] text-[var(--text-muted)]">{report.block_events} bloqueo(s) · {report.blocked_now} bloqueada(s) ahora · {report.resumes} reanudación(es)</div>
      </div>
    </div>

    <div class="grid grid-cols-1 lg:grid-cols-2 gap-4">
      <!-- Retrabajo por causa -->
      <section class="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] p-4">
        <h3 class="text-xs font-bold text-[var(--text-primary)]">Retrabajo por causa</h3>
        <p class="text-[10px] text-[var(--text-muted)] mb-3">
          De dónde vino cada rechazo.
          {#if report.rework_by_source.length > 0}
            Origen: {report.rework_by_source.map(c => `${c.label} ${c.count}`).join(' · ')}.
          {/if}
        </p>
        {#if report.rework_by_cause.length === 0}
          <p class="text-[11px] text-[var(--text-muted)]">Ningún rechazo en este sprint.</p>
        {:else}
          <ul class="space-y-2">
            {#each report.rework_by_cause as c (c.key)}
              <li class="grid grid-cols-[9rem_1fr_2rem] items-center gap-2" title="{c.label}: {c.count} rechazo(s)">
                <span class="text-[11px] text-[var(--text-secondary)] truncate">{c.label}</span>
                <span class="h-3 rounded-r bg-[var(--bg-subtle)] overflow-hidden">
                  <span
                    class="block h-full rounded-r {c.key === 'unclassified' ? 'bg-[var(--text-muted)] opacity-40' : 'bg-[var(--accent-cyan)]'}"
                    style="width: {(c.count / maxCause) * 100}%"
                  ></span>
                </span>
                <span class="text-[11px] font-semibold text-[var(--text-primary)] text-right">{c.count}</span>
              </li>
            {/each}
          </ul>
        {/if}
      </section>

      <!-- Turnos por rol -->
      <section class="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] p-4 overflow-x-auto">
        <h3 class="text-xs font-bold text-[var(--text-primary)]">Turnos por rol</h3>
        <p class="text-[10px] text-[var(--text-muted)] mb-3">Con qué modelo y qué versión de las reglas del rol trabajó cada uno.</p>
        {#if report.roles.length === 0}
          <p class="text-[11px] text-[var(--text-muted)]">Ningún agente trabajó en este sprint desde el runner.</p>
        {:else}
          <table class="w-full text-[11px]">
            <thead>
              <tr class="text-left text-[10px] uppercase tracking-wider text-[var(--text-muted)]">
                <th class="font-semibold pb-1.5">Rol</th>
                <th class="font-semibold pb-1.5 text-right">Turnos</th>
                <th class="font-semibold pb-1.5 text-right">Fallidos</th>
                <th class="font-semibold pb-1.5 text-right">Rechazos</th>
                <th class="font-semibold pb-1.5 pl-3">Modelo</th>
                <th class="font-semibold pb-1.5">Reglas</th>
              </tr>
            </thead>
            <tbody class="divide-y divide-[var(--border-subtle)]">
              {#each report.roles as r (r.role)}
                <tr>
                  <td class="py-1.5 font-semibold text-[var(--text-primary)]">{ROLE_LABEL[r.role] ?? r.role}</td>
                  <td class="py-1.5 text-right text-[var(--text-secondary)]">{r.turns}</td>
                  <td class="py-1.5 text-right text-[var(--text-secondary)]">{r.failed_turns}</td>
                  <td class="py-1.5 text-right text-[var(--text-secondary)]">{r.role === 'developer' ? r.rework : '—'}</td>
                  <td class="py-1.5 pl-3 text-[var(--text-muted)]">{r.models.join(', ') || '—'}</td>
                  <td class="py-1.5 text-[var(--text-muted)]">{r.rules_versions.length ? r.rules_versions.map(v => `v${v}`).join(', ') : '—'}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
        {#if report.role_changes.length > 0}
          <div class="mt-3 pt-3 border-t border-[var(--border-subtle)]">
            <div class="text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-1">Cambios de reglas durante el sprint</div>
            <ul class="space-y-0.5">
              {#each report.role_changes as ch (ch.role_id + ch.version)}
                <li class="text-[11px] text-[var(--text-secondary)]">
                  <span class="font-semibold text-[var(--text-primary)]">{ROLE_LABEL[ch.role_id] ?? ch.role_id} v{ch.version}</span>
                  · {ch.note ?? 'sin nota'} · {fmtDate(ch.created_at)}
                </li>
              {/each}
            </ul>
          </div>
        {/if}
      </section>
    </div>

    <!-- Comparación con sprints anteriores -->
    <section class="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] p-4 overflow-x-auto">
      <h3 class="text-xs font-bold text-[var(--text-primary)]">Comparación con sprints anteriores</h3>
      <p class="text-[10px] text-[var(--text-muted)] mb-3">Los últimos {prev.length} sprints cerrados del proyecto y este.</p>
      <table class="w-full text-[11px]">
        <thead>
          <tr class="text-left text-[10px] uppercase tracking-wider text-[var(--text-muted)]">
            <th class="font-semibold pb-1.5">Sprint</th>
            <th class="font-semibold pb-1.5 text-right">Hechas</th>
            <th class="font-semibold pb-1.5 text-right">Puntos</th>
            <th class="font-semibold pb-1.5 text-right">QA a la primera</th>
            <th class="font-semibold pb-1.5 text-right">Rechazos</th>
            <th class="font-semibold pb-1.5 text-right">Tokens / historia</th>
            <th class="font-semibold pb-1.5 text-right">Duración</th>
          </tr>
        </thead>
        <tbody class="divide-y divide-[var(--border-subtle)]">
          {#each [...prev, s] as p (p.sprint_id)}
            <tr class={p.sprint_id === s.sprint_id ? 'bg-[var(--accent-cyan-bg)]' : ''}>
              <td class="py-1.5 pr-2 font-semibold text-[var(--text-primary)]">
                {#if p.sprint_id === s.sprint_id}{p.name}{:else}
                  <button type="button" class="hover:underline cursor-pointer text-left" onclick={() => (selectedId = p.sprint_id)}>{p.name}</button>
                {/if}
              </td>
              <td class="py-1.5 text-right text-[var(--text-secondary)]">{p.stories_done}/{p.stories_total}</td>
              <td class="py-1.5 text-right text-[var(--text-secondary)]">{p.points_done}</td>
              <td class="py-1.5 text-right text-[var(--text-secondary)]">{pct(p.first_pass_rate)}</td>
              <td class="py-1.5 text-right text-[var(--text-secondary)]">{p.rework_total}</td>
              <td class="py-1.5 text-right text-[var(--text-secondary)]">{num(p.tokens_per_done_story)}</td>
              <td class="py-1.5 text-right text-[var(--text-secondary)]">{p.status === 'active' ? 'en curso' : hours(p.duration_hours)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>

    <!-- Historias -->
    <section class="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] p-4 overflow-x-auto">
      <h3 class="text-xs font-bold text-[var(--text-primary)] mb-3">Historias del sprint</h3>
      <table class="w-full text-[11px]">
        <thead>
          <tr class="text-left text-[10px] uppercase tracking-wider text-[var(--text-muted)]">
            <th class="font-semibold pb-1.5">Historia</th>
            <th class="font-semibold pb-1.5">Estado</th>
            <th class="font-semibold pb-1.5 text-right">Puntos</th>
            <th class="font-semibold pb-1.5 text-right">Rechazos</th>
            <th class="font-semibold pb-1.5 text-right">Tokens</th>
          </tr>
        </thead>
        <tbody class="divide-y divide-[var(--border-subtle)]">
          {#each report.stories as st (st.id)}
            <tr>
              <td class="py-1.5 pr-2 text-[var(--text-primary)] max-w-md truncate" title={st.title}>{st.title}</td>
              <td class="py-1.5 text-[var(--text-secondary)] whitespace-nowrap">{STATUS_LABEL[st.status] ?? st.status}{st.blocked ? ' · bloqueada' : ''}</td>
              <td class="py-1.5 text-right text-[var(--text-secondary)]">{st.points}</td>
              <td class="py-1.5 text-right {st.rework > 0 ? 'font-semibold text-[var(--text-primary)]' : 'text-[var(--text-muted)]'}">{st.rework}</td>
              <td class="py-1.5 text-right text-[var(--text-secondary)]">{st.tokens.toLocaleString()}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}
</div>
