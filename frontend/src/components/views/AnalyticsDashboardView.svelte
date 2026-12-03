<script lang="ts">
  // Analítica de ingeniería por sprint. Todos los valores vienen de
  // GET /api/projects/{id}/sprints/{sprint}/analytics; si un dato no existe se muestra "—".
  import { BarChart3, Clock, Gauge, ShieldCheck, Users, Workflow, Table2, TrendingDown, Info } from 'lucide-svelte';

  let { projectId = '', activeSprintId = '' } = $props<{ projectId?: string; activeSprintId?: string }>();

  interface FunnelStep { gate_level: number; gate_name: string; total_evaluated: number; passed: number; failed: number; pass_rate_percent: number | null }
  interface AgentActivity { agent_id: string; agent_name: string; role: string; runs: number; failed_runs: number; total_tokens: number; cost_usd: number }
  interface AgentTime { agent_id: string; agent_name: string; role: string; working_seconds: number; idle_seconds: number; utilization_percent: number | null }
  interface Metrics {
    sprint_id: string; sprint_name: string; status: string;
    started_at: string | null; ended_at: string | null; duration_formatted: string | null;
    capacity_sp: number; committed_sp: number; completed_sp: number; commitment_reliability_percent: number | null;
    completed_stories_count: number; total_stories_count: number; stories_by_status: Record<string, number>;
    avg_lead_time_minutes: number | null; avg_cycle_time_minutes: number | null; avg_review_time_minutes: number | null;
    flow_efficiency_percent: number | null; throughput_stories_per_day: number | null;
    burndown: { timestamp: string; remaining_sp: number }[];
    cfd: { timestamp: string; counts: Record<string, number> }[];
    cycle_times: { story_id: string; title: string; done_at: string; cycle_minutes: number }[];
    quality_funnel: FunnelStep[]; first_pass_yield_percent: number | null; rework_rate_percent: number | null; defect_escape_count: number;
    agent_times: AgentTime[]; agent_activity: AgentActivity[];
    total_tokens_consumed: number; total_cost_usd: number; tokens_per_story: number | null; cost_per_story_usd: number | null;
    autonomous_completion_rate: number | null; human_intervention_count: number; has_flow_history: boolean;
  }
  interface SprintOption { id: string; name: string; status: string }

  const STAGES = [
    { key: 'backlog', label: 'Backlog' },
    { key: 'ready', label: 'Ready' },
    { key: 'in_progress', label: 'In Progress' },
    { key: 'qa', label: 'QA' },
    { key: 'review', label: 'Review' },
    { key: 'done', label: 'Done' },
  ];
  // Orden fijo: cada etapa conserva su color (paleta validada en app.css)
  const STAGE_COLOR: Record<string, string> = {
    backlog: 'var(--viz-1)', ready: 'var(--viz-2)', in_progress: 'var(--viz-3)',
    qa: 'var(--viz-4)', review: 'var(--viz-5)', done: 'var(--viz-6)',
  };

  type Tab = 'overview' | 'burndown' | 'flow' | 'quality' | 'agents' | 'table';
  const TABS: { id: Tab; label: string; icon: typeof BarChart3 }[] = [
    { id: 'overview', label: 'Resumen', icon: Gauge },
    { id: 'burndown', label: 'Burndown', icon: TrendingDown },
    { id: 'flow', label: 'Flujo', icon: Workflow },
    { id: 'quality', label: 'Calidad', icon: ShieldCheck },
    { id: 'agents', label: 'Agentes', icon: Users },
    { id: 'table', label: 'Tabla', icon: Table2 },
  ];
  let activeTab = $state<Tab>('overview');

  let sprints = $state<SprintOption[]>([]);
  let selectedSprintId = $state('');
  let metrics = $state<Metrics | null>(null);
  let isLoading = $state(false);
  let error = $state<string | null>(null);

  async function loadSprints(pid: string) {
    try {
      const res = await fetch(`/api/projects/${encodeURIComponent(pid)}/sprints`);
      sprints = res.ok ? await res.json() : [];
    } catch {
      sprints = [];
    }
    if (!sprints.some(s => s.id === selectedSprintId)) {
      selectedSprintId =
        (activeSprintId && sprints.some(s => s.id === activeSprintId) ? activeSprintId : '') ||
        sprints.find(s => s.status === 'active')?.id ||
        sprints[0]?.id || '';
    }
  }

  async function loadMetrics(pid: string, sid: string) {
    isLoading = true;
    error = null;
    try {
      const res = await fetch(`/api/projects/${encodeURIComponent(pid)}/sprints/${encodeURIComponent(sid)}/analytics`);
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      metrics = await res.json();
    } catch (e) {
      metrics = null;
      error = 'No se pudieron cargar las métricas de este sprint.';
      console.error('analytics', e);
    } finally {
      isLoading = false;
    }
  }

  $effect(() => {
    if (projectId) loadSprints(projectId);
  });
  $effect(() => {
    if (projectId && selectedSprintId) loadMetrics(projectId, selectedSprintId);
    else metrics = null;
  });

  // ---------------------------------------------------------------- formato
  const dash = '—';
  function fmtMinutes(m: number | null): string {
    if (m == null) return dash;
    if (m < 60) return `${Math.round(m)} min`;
    const h = Math.floor(m / 60);
    if (h < 48) return `${h}h ${Math.round(m % 60)}m`;
    return `${Math.floor(h / 24)}d ${h % 24}h`;
  }
  const fmtPct = (v: number | null) => (v == null ? dash : `${v.toFixed(1)}%`);
  const fmtNum = (v: number | null) => (v == null ? dash : v.toLocaleString());
  function fmtTokens(v: number | null): string {
    if (v == null) return dash;
    if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(1)}M`;
    if (v >= 1_000) return `${(v / 1_000).toFixed(1)}k`;
    return String(v);
  }
  const fmtUsd = (v: number | null) => (v == null ? dash : `$${v.toFixed(2)}`);
  const ts = (s: string) => new Date(s.replace(' ', 'T') + 'Z').getTime();
  function fmtTime(s: string): string {
    const d = new Date(ts(s));
    return d.toLocaleDateString([], { month: 'short', day: 'numeric' }) + ' ' + d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  }

  // ---------------------------------------------------------------- geometría compartida
  const H = 220;
  const PAD = { l: 40, r: 12, t: 12, b: 26 };
  let chartWidth = $state(600);
  const innerW = $derived(Math.max(chartWidth - PAD.l - PAD.r, 50));
  const innerH = H - PAD.t - PAD.b;

  function timeScale(t0: number, t1: number) {
    const span = Math.max(t1 - t0, 1);
    return (t: number) => PAD.l + ((t - t0) / span) * innerW;
  }
  function yScale(max: number) {
    const m = Math.max(max, 1);
    return (v: number) => PAD.t + innerH - (v / m) * innerH;
  }
  function ticks(max: number, n = 4): number[] {
    if (max <= 0) return [0];
    const step = Math.max(1, Math.ceil(max / n));
    const out = [];
    for (let v = 0; v <= max; v += step) out.push(v);
    return out;
  }

  // ---------------------------------------------------------------- burndown
  const burn = $derived.by(() => {
    const pts = metrics?.burndown ?? [];
    if (pts.length < 1 || !metrics) return null;
    const t0 = ts(pts[0].timestamp);
    const t1 = Math.max(ts(metrics.ended_at ?? pts[pts.length - 1].timestamp), ts(pts[pts.length - 1].timestamp), t0 + 60_000);
    const x = timeScale(t0, t1);
    const max = Math.max(...pts.map(p => p.remaining_sp), metrics.committed_sp);
    const y = yScale(max);
    // Línea escalonada: el remanente se mantiene hasta el siguiente cambio
    let d = `M${x(t0)},${y(pts[0].remaining_sp)}`;
    for (let i = 1; i < pts.length; i++) {
      d += ` H${x(ts(pts[i].timestamp))} V${y(pts[i].remaining_sp)}`;
    }
    d += ` H${x(t1)}`;
    return { d, x, y, t0, t1, max, pts, ideal: { x1: x(t0), y1: y(metrics.committed_sp), x2: x(t1), y2: y(0) } };
  });
  let burnHover = $state<number | null>(null);

  // ---------------------------------------------------------------- CFD (áreas apiladas)
  const cfd = $derived.by(() => {
    const pts = metrics?.cfd ?? [];
    if (pts.length < 2) return null;
    const t0 = ts(pts[0].timestamp);
    const t1 = ts(pts[pts.length - 1].timestamp);
    const x = timeScale(t0, t1);
    const totals = pts.map(p => STAGES.reduce((a, s) => a + (p.counts[s.key] ?? 0), 0));
    const y = yScale(Math.max(...totals));
    // Apilado de abajo (done) hacia arriba (backlog)
    const order = [...STAGES].reverse();
    const bands = order.map((stage, si) => {
      const lower = pts.map(p => order.slice(0, si).reduce((a, s) => a + (p.counts[s.key] ?? 0), 0));
      const upper = pts.map((p, i) => lower[i] + (p.counts[stage.key] ?? 0));
      const top = pts.map((p, i) => `${x(ts(p.timestamp))},${y(upper[i])}`).join(' L');
      const bottom = pts.map((p, i) => `${x(ts(p.timestamp))},${y(lower[i])}`).reverse().join(' L');
      return { ...stage, d: `M${top} L${bottom} Z` };
    });
    return { bands, x, y, pts, max: Math.max(...totals) };
  });
  let cfdHover = $state<number | null>(null);

  // ---------------------------------------------------------------- control chart
  const control = $derived.by(() => {
    const pts = metrics?.cycle_times ?? [];
    if (pts.length === 0) return null;
    // Eje X: orden de finalización (las historias pueden terminar casi a la vez)
    const n = pts.length;
    const x = (i: number) => PAD.l + (n === 1 ? innerW / 2 : (i / (n - 1)) * innerW);
    const max = Math.max(...pts.map(p => p.cycle_minutes)) * 1.1;
    const y = yScale(max);
    const avg = pts.reduce((a, p) => a + p.cycle_minutes, 0) / pts.length;
    return { pts, x, y, max, avg };
  });
  let controlHover = $state<number | null>(null);

  function nearestIndex(e: MouseEvent, xs: number[]): number | null {
    const svg = (e.currentTarget as SVGElement).getBoundingClientRect();
    const mx = e.clientX - svg.left;
    if (xs.length === 0) return null;
    let best = 0;
    for (let i = 1; i < xs.length; i++) if (Math.abs(xs[i] - mx) < Math.abs(xs[best] - mx)) best = i;
    return best;
  }

  const maxAgentTokens = $derived(Math.max(1, ...(metrics?.agent_activity ?? []).map(a => a.total_tokens)));

  const tableRows = $derived.by(() => {
    const m = metrics;
    if (!m) return [] as [string, string, string][];
    return [
      ['Alcance', 'Capacidad (SP)', fmtNum(m.capacity_sp)],
      ['Alcance', 'Comprometido (SP)', fmtNum(m.committed_sp)],
      ['Alcance', 'Completado (SP)', fmtNum(m.completed_sp)],
      ['Alcance', 'Fiabilidad del compromiso', fmtPct(m.commitment_reliability_percent)],
      ['Alcance', 'Historias completadas', `${m.completed_stories_count} / ${m.total_stories_count}`],
      ['Flujo', 'Duración', m.duration_formatted ?? dash],
      ['Flujo', 'Lead time medio', fmtMinutes(m.avg_lead_time_minutes)],
      ['Flujo', 'Cycle time medio', fmtMinutes(m.avg_cycle_time_minutes)],
      ['Flujo', 'Tiempo en revisión medio', fmtMinutes(m.avg_review_time_minutes)],
      ['Flujo', 'Eficiencia de flujo', fmtPct(m.flow_efficiency_percent)],
      ['Flujo', 'Throughput (historias/día)', m.throughput_stories_per_day == null ? dash : m.throughput_stories_per_day.toFixed(1)],
      ['Calidad', 'First pass yield (QA)', fmtPct(m.first_pass_yield_percent)],
      ['Calidad', 'Tasa de retrabajo', fmtPct(m.rework_rate_percent)],
      ['Calidad', 'Historias reabiertas tras done', fmtNum(m.defect_escape_count)],
      ...m.quality_funnel.map(f => ['Calidad', f.gate_name, f.total_evaluated ? `${f.passed} ok / ${f.failed} fallos (${fmtPct(f.pass_rate_percent)})` : dash] as [string, string, string]),
      ['Coste', 'Tokens totales', fmtNum(m.total_tokens_consumed)],
      ['Coste', 'Coste total', fmtUsd(m.total_cost_usd)],
      ['Coste', 'Tokens por historia', fmtTokens(m.tokens_per_story)],
      ['Coste', 'Coste por historia', fmtUsd(m.cost_per_story_usd)],
      ['Autonomía', 'Completadas sin intervención', fmtPct(m.autonomous_completion_rate)],
      ['Autonomía', 'Intervenciones del PO', fmtNum(m.human_intervention_count)],
      ...STAGES.map(s => ['Estado actual', s.label, fmtNum(m.stories_by_status[s.key] ?? 0)] as [string, string, string]),
    ] as [string, string, string][];
  });
</script>

<div class="p-4 md:p-6 space-y-4 max-w-6xl mx-auto">
  <!-- Encabezado y selector de sprint -->
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div class="flex items-center gap-2 min-w-0">
      <BarChart3 size={18} class="text-[var(--text-secondary)] shrink-0" />
      <h2 class="text-base font-bold text-[var(--text-primary)] truncate">Analítica de ingeniería</h2>
    </div>
    {#if sprints.length > 0}
      <label class="flex items-center gap-2 text-xs text-[var(--text-secondary)]">
        <span>Sprint</span>
        <select
          bind:value={selectedSprintId}
          class="bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2 py-1.5 text-xs text-[var(--text-primary)] max-w-[260px]"
        >
          {#each sprints as s (s.id)}
            <option value={s.id}>{s.name}{s.status === 'active' ? ' (activo)' : ''}</option>
          {/each}
        </select>
      </label>
    {/if}
  </div>

  {#if !projectId || (sprints.length === 0 && !isLoading)}
    <div class="p-8 rounded-xl border border-dashed border-[var(--border-subtle)] text-center text-sm text-[var(--text-muted)]">
      Este proyecto todavía no tiene sprints. Las métricas aparecerán cuando planifiques y ejecutes el primero.
    </div>
  {:else if error}
    <div class="p-4 rounded-xl border border-[var(--border-subtle)] text-sm text-[var(--text-secondary)]" role="alert">{error}</div>
  {:else if isLoading && !metrics}
    <div class="p-8 text-center text-sm text-[var(--text-muted)]">Cargando métricas…</div>
  {:else if metrics}
    {#if !metrics.has_flow_history}
      <div class="flex gap-2 p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-xs text-[var(--text-secondary)]">
        <Info size={15} class="shrink-0 mt-0.5" />
        <span>Este sprint no tiene historial de cambios de estado, así que el flujo (lead time, burndown, CFD) aún no se puede calcular. Se registra automáticamente desde ahora.</span>
      </div>
    {/if}

    <!-- Pestañas -->
    <div class="flex flex-wrap gap-1.5" role="tablist">
      {#each TABS as t (t.id)}
        {@const Icon = t.icon}
        <button
          role="tab"
          aria-selected={activeTab === t.id}
          onclick={() => (activeTab = t.id)}
          class="flex items-center gap-1.5 px-3 py-1.5 rounded-full text-xs font-semibold border transition-colors cursor-pointer
            {activeTab === t.id
              ? 'bg-[var(--bg-card-hover)] text-[var(--text-primary)] border-[var(--text-muted)]'
              : 'text-[var(--text-secondary)] border-[var(--border-subtle)] hover:bg-[var(--bg-card-hover)]'}"
        >
          <Icon size={13} />
          {t.label}
        </button>
      {/each}
    </div>

    {#if activeTab === 'overview'}
      <div class="grid grid-cols-2 md:grid-cols-4 gap-3">
        {#each [
          { label: 'Compromiso', value: `${metrics.completed_sp} / ${metrics.committed_sp} SP`, sub: `Fiabilidad ${fmtPct(metrics.commitment_reliability_percent)}` },
          { label: 'Duración', value: metrics.duration_formatted ?? dash, sub: metrics.status === 'completed' ? 'Sprint cerrado' : 'En curso' },
          { label: 'Cycle time medio', value: fmtMinutes(metrics.avg_cycle_time_minutes), sub: `Lead time ${fmtMinutes(metrics.avg_lead_time_minutes)}` },
          { label: 'Throughput', value: metrics.throughput_stories_per_day == null ? dash : `${metrics.throughput_stories_per_day.toFixed(1)} / día`, sub: `${metrics.completed_stories_count} de ${metrics.total_stories_count} historias` },
          { label: 'First pass yield', value: fmtPct(metrics.first_pass_yield_percent), sub: `Retrabajo ${fmtPct(metrics.rework_rate_percent)}` },
          { label: 'Autonomía', value: fmtPct(metrics.autonomous_completion_rate), sub: `${metrics.human_intervention_count} intervenciones del PO` },
          { label: 'Tokens', value: fmtTokens(metrics.total_tokens_consumed), sub: `${fmtTokens(metrics.tokens_per_story)} por historia` },
          { label: 'Coste', value: fmtUsd(metrics.total_cost_usd), sub: `${fmtUsd(metrics.cost_per_story_usd)} por historia` },
        ] as kpi}
          <div class="p-3.5 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)]">
            <div class="text-[11px] text-[var(--text-muted)]">{kpi.label}</div>
            <div class="text-xl font-bold text-[var(--text-primary)] font-mono mt-0.5">{kpi.value}</div>
            <div class="text-[11px] text-[var(--text-secondary)] mt-0.5">{kpi.sub}</div>
          </div>
        {/each}
      </div>

      <div class="p-4 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)]">
        <h3 class="text-xs font-bold text-[var(--text-primary)] mb-3">Historias por estado</h3>
        <div class="flex h-3 w-full rounded overflow-hidden gap-[2px]" aria-hidden="true">
          {#each STAGES as s (s.key)}
            {@const n = metrics.stories_by_status[s.key] ?? 0}
            {#if n > 0}
              <div style="flex: {n}; background: {STAGE_COLOR[s.key]}" title="{s.label}: {n}"></div>
            {/if}
          {/each}
        </div>
        <ul class="flex flex-wrap gap-x-4 gap-y-1 mt-3 text-[11px] text-[var(--text-secondary)]">
          {#each STAGES as s (s.key)}
            <li class="flex items-center gap-1.5">
              <span class="w-2.5 h-2.5 rounded-sm" style="background: {STAGE_COLOR[s.key]}"></span>
              {s.label} <span class="font-mono text-[var(--text-primary)]">{metrics.stories_by_status[s.key] ?? 0}</span>
            </li>
          {/each}
        </ul>
      </div>
    {/if}

    {#if activeTab === 'burndown'}
      <div class="p-4 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)]">
        <div class="flex flex-wrap items-baseline justify-between gap-2 mb-2">
          <h3 class="text-xs font-bold text-[var(--text-primary)]">Puntos de historia restantes</h3>
          <span class="text-[11px] text-[var(--text-secondary)]">Línea discontinua: ritmo ideal</span>
        </div>
        {#if burn}
          <div class="relative" bind:clientWidth={chartWidth}>
            <svg
              width={chartWidth} height={H} role="img"
              aria-label="Burndown: de {metrics.committed_sp} a {burn.pts[burn.pts.length - 1].remaining_sp} SP restantes"
              onmousemove={e => (burnHover = nearestIndex(e, burn.pts.map(p => burn.x(ts(p.timestamp)))))}
              onmouseleave={() => (burnHover = null)}
            >
              {#each ticks(burn.max) as v}
                <line x1={PAD.l} x2={PAD.l + innerW} y1={burn.y(v)} y2={burn.y(v)} stroke="var(--border-subtle)" stroke-width="1" />
                <text x={PAD.l - 6} y={burn.y(v) + 3} text-anchor="end" font-size="10" fill="var(--text-muted)">{v}</text>
              {/each}
              <line x1={burn.ideal.x1} y1={burn.ideal.y1} x2={burn.ideal.x2} y2={burn.ideal.y2} stroke="var(--text-muted)" stroke-width="1.5" stroke-dasharray="4 4" />
              <path d={burn.d} fill="none" stroke="var(--viz-1)" stroke-width="2" stroke-linejoin="round" />
              {#if burnHover != null}
                {@const p = burn.pts[burnHover]}
                <line x1={burn.x(ts(p.timestamp))} x2={burn.x(ts(p.timestamp))} y1={PAD.t} y2={PAD.t + innerH} stroke="var(--text-muted)" stroke-width="1" />
                <circle cx={burn.x(ts(p.timestamp))} cy={burn.y(p.remaining_sp)} r="4" fill="var(--viz-1)" stroke="var(--bg-card)" stroke-width="2" />
              {/if}
              <text x={PAD.l} y={H - 6} font-size="10" fill="var(--text-muted)">{fmtTime(burn.pts[0].timestamp)}</text>
              <text x={PAD.l + innerW} y={H - 6} text-anchor="end" font-size="10" fill="var(--text-muted)">{metrics.ended_at ? fmtTime(metrics.ended_at) : 'ahora'}</text>
            </svg>
            {#if burnHover != null}
              {@const p = burn.pts[burnHover]}
              <div class="absolute top-1 right-1 px-2 py-1 rounded-md bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-[11px] text-[var(--text-primary)] pointer-events-none">
                {fmtTime(p.timestamp)} · <span class="font-mono">{p.remaining_sp} SP</span> restantes
              </div>
            {/if}
          </div>
        {:else}
          <p class="text-xs text-[var(--text-muted)] py-8 text-center">Sin historial de historias completadas en este sprint.</p>
        {/if}
      </div>
    {/if}

    {#if activeTab === 'flow'}
      <div class="p-4 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)]">
        <h3 class="text-xs font-bold text-[var(--text-primary)] mb-2">Diagrama de flujo acumulado</h3>
        {#if cfd}
          <ul class="flex flex-wrap gap-x-4 gap-y-1 mb-2 text-[11px] text-[var(--text-secondary)]">
            {#each STAGES as s (s.key)}
              <li class="flex items-center gap-1.5"><span class="w-2.5 h-2.5 rounded-sm" style="background: {STAGE_COLOR[s.key]}"></span>{s.label}</li>
            {/each}
          </ul>
          <div class="relative" bind:clientWidth={chartWidth}>
            <svg
              width={chartWidth} height={H} role="img" aria-label="Diagrama de flujo acumulado por estado"
              onmousemove={e => (cfdHover = nearestIndex(e, cfd.pts.map(p => cfd.x(ts(p.timestamp)))))}
              onmouseleave={() => (cfdHover = null)}
            >
              {#each ticks(cfd.max) as v}
                <text x={PAD.l - 6} y={cfd.y(v) + 3} text-anchor="end" font-size="10" fill="var(--text-muted)">{v}</text>
              {/each}
              {#each cfd.bands as b (b.key)}
                <path d={b.d} fill={STAGE_COLOR[b.key]} fill-opacity="0.85" stroke="var(--bg-card)" stroke-width="2" stroke-linejoin="round" />
              {/each}
              {#if cfdHover != null}
                {@const x = cfd.x(ts(cfd.pts[cfdHover].timestamp))}
                <line x1={x} x2={x} y1={PAD.t} y2={PAD.t + innerH} stroke="var(--text-primary)" stroke-width="1" />
              {/if}
              <text x={PAD.l} y={H - 6} font-size="10" fill="var(--text-muted)">{fmtTime(cfd.pts[0].timestamp)}</text>
              <text x={PAD.l + innerW} y={H - 6} text-anchor="end" font-size="10" fill="var(--text-muted)">{fmtTime(cfd.pts[cfd.pts.length - 1].timestamp)}</text>
            </svg>
            {#if cfdHover != null}
              {@const p = cfd.pts[cfdHover]}
              <div class="absolute top-1 right-1 px-2.5 py-1.5 rounded-md bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-[11px] text-[var(--text-primary)] pointer-events-none space-y-0.5">
                <div class="text-[var(--text-secondary)]">{fmtTime(p.timestamp)}</div>
                {#each STAGES as s (s.key)}
                  <div class="flex items-center gap-1.5"><span class="w-2 h-2 rounded-sm" style="background: {STAGE_COLOR[s.key]}"></span>{s.label} <span class="font-mono ml-auto pl-3">{p.counts[s.key] ?? 0}</span></div>
                {/each}
              </div>
            {/if}
          </div>
        {:else}
          <p class="text-xs text-[var(--text-muted)] py-8 text-center">Sin historial de cambios de estado en este sprint.</p>
        {/if}
      </div>

      <div class="p-4 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)]">
        <div class="flex flex-wrap items-baseline justify-between gap-2 mb-2">
          <h3 class="text-xs font-bold text-[var(--text-primary)] flex items-center gap-1.5"><Clock size={13} /> Control chart: cycle time por historia</h3>
          {#if control}<span class="text-[11px] text-[var(--text-secondary)]">Media {fmtMinutes(control.avg)} (línea discontinua)</span>{/if}
        </div>
        {#if control}
          <div class="relative" bind:clientWidth={chartWidth}>
            <svg width={chartWidth} height={H} role="img" aria-label="Cycle time de {control.pts.length} historias completadas" onmouseleave={() => (controlHover = null)}>
              {#each ticks(control.max) as v}
                <line x1={PAD.l} x2={PAD.l + innerW} y1={control.y(v)} y2={control.y(v)} stroke="var(--border-subtle)" stroke-width="1" />
              {/each}
              <text x={PAD.l - 6} y={PAD.t + 8} text-anchor="end" font-size="10" fill="var(--text-muted)">{fmtMinutes(control.max)}</text>
              <text x={PAD.l - 6} y={PAD.t + innerH} text-anchor="end" font-size="10" fill="var(--text-muted)">0</text>
              <line x1={PAD.l} x2={PAD.l + innerW} y1={control.y(control.avg)} y2={control.y(control.avg)} stroke="var(--text-muted)" stroke-width="1.5" stroke-dasharray="4 4" />
              {#each control.pts as p, i (p.story_id)}
                <circle
                  cx={control.x(i)} cy={control.y(p.cycle_minutes)} r={controlHover === i ? 6 : 4.5}
                  fill="var(--viz-1)" stroke="var(--bg-card)" stroke-width="2"
                  role="presentation"
                  onmouseenter={() => (controlHover = i)}
                />
                <!-- área de hover mayor que el punto -->
                <circle cx={control.x(i)} cy={control.y(p.cycle_minutes)} r="12" fill="transparent" role="presentation" onmouseenter={() => (controlHover = i)} />
              {/each}
              <text x={PAD.l} y={H - 6} font-size="10" fill="var(--text-muted)">1ª terminada</text>
              <text x={PAD.l + innerW} y={H - 6} text-anchor="end" font-size="10" fill="var(--text-muted)">última</text>
            </svg>
            {#if controlHover != null}
              {@const p = control.pts[controlHover]}
              <div class="absolute top-1 right-1 max-w-[60%] px-2 py-1 rounded-md bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-[11px] text-[var(--text-primary)] pointer-events-none">
                <div class="truncate font-semibold">{p.title}</div>
                <div class="text-[var(--text-secondary)]">{fmtMinutes(p.cycle_minutes)} · terminada {fmtTime(p.done_at)}</div>
              </div>
            {/if}
          </div>
        {:else}
          <p class="text-xs text-[var(--text-muted)] py-8 text-center">Ninguna historia completada con registro de inicio en este sprint.</p>
        {/if}
      </div>
    {/if}

    {#if activeTab === 'quality'}
      <div class="p-4 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)]">
        <h3 class="text-xs font-bold text-[var(--text-primary)] mb-3">Funnel de quality gates</h3>
        <div class="space-y-3">
          {#each metrics.quality_funnel as g (g.gate_level)}
            <div>
              <div class="flex items-baseline justify-between gap-3 text-xs">
                <span class="text-[var(--text-primary)]">{g.gate_name}</span>
                <span class="font-mono text-[var(--text-secondary)] shrink-0">
                  {#if g.total_evaluated > 0}{g.passed} ok · {g.failed} fallos · {fmtPct(g.pass_rate_percent)}{:else}sin evaluaciones{/if}
                </span>
              </div>
              <div class="mt-1 h-2.5 w-full rounded bg-[var(--bg-subtle)] overflow-hidden">
                {#if g.total_evaluated > 0}
                  <div class="h-full rounded" style="width: {g.pass_rate_percent ?? 0}%; background: var(--viz-1)"></div>
                {/if}
              </div>
            </div>
          {/each}
        </div>
        <div class="grid grid-cols-3 gap-3 mt-4 text-center">
          <div><div class="text-lg font-bold font-mono text-[var(--text-primary)]">{fmtPct(metrics.first_pass_yield_percent)}</div><div class="text-[11px] text-[var(--text-muted)]">Pasan QA a la primera</div></div>
          <div><div class="text-lg font-bold font-mono text-[var(--text-primary)]">{fmtPct(metrics.rework_rate_percent)}</div><div class="text-[11px] text-[var(--text-muted)]">Con retrabajo</div></div>
          <div><div class="text-lg font-bold font-mono text-[var(--text-primary)]">{metrics.defect_escape_count}</div><div class="text-[11px] text-[var(--text-muted)]">Reabiertas tras done</div></div>
        </div>
      </div>
    {/if}

    {#if activeTab === 'agents'}
      <div class="p-4 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)]">
        <h3 class="text-xs font-bold text-[var(--text-primary)] mb-3">Actividad por agente</h3>
        {#if metrics.agent_activity.length > 0}
          <div class="space-y-3">
            {#each metrics.agent_activity as a (a.agent_id)}
              <div>
                <div class="flex flex-wrap items-baseline justify-between gap-x-3 text-xs">
                  <span class="text-[var(--text-primary)] font-semibold truncate">{a.agent_name} <span class="font-normal text-[var(--text-muted)]">{a.role}</span></span>
                  <span class="font-mono text-[var(--text-secondary)]">{fmtTokens(a.total_tokens)} tokens · {fmtUsd(a.cost_usd)} · {a.runs} ejecuciones{a.failed_runs ? ` (${a.failed_runs} fallidas)` : ''}</span>
                </div>
                <div class="mt-1 h-2.5 w-full rounded bg-[var(--bg-subtle)] overflow-hidden">
                  <div class="h-full rounded" style="width: {(a.total_tokens / maxAgentTokens) * 100}%; background: var(--viz-1)"></div>
                </div>
              </div>
            {/each}
          </div>
        {:else}
          <p class="text-xs text-[var(--text-muted)] py-6 text-center">Ningún agente registró ejecuciones ni tokens en este sprint.</p>
        {/if}
      </div>

      {#if metrics.agent_times.length > 0}
        <div class="p-4 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)]">
          <h3 class="text-xs font-bold text-[var(--text-primary)] mb-3">Tiempo trabajando vs inactivo</h3>
          <div class="space-y-3">
            {#each metrics.agent_times as a (a.agent_id)}
              <div>
                <div class="flex items-baseline justify-between gap-3 text-xs">
                  <span class="text-[var(--text-primary)] truncate">{a.agent_name}</span>
                  <span class="font-mono text-[var(--text-secondary)] shrink-0">{fmtMinutes(a.working_seconds / 60)} trabajando · {fmtPct(a.utilization_percent)}</span>
                </div>
                <div class="mt-1 h-2.5 w-full rounded bg-[var(--bg-subtle)] overflow-hidden">
                  <div class="h-full rounded" style="width: {a.utilization_percent ?? 0}%; background: var(--viz-1)"></div>
                </div>
              </div>
            {/each}
          </div>
        </div>
      {/if}
    {/if}

    {#if activeTab === 'table'}
      <div class="rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] overflow-x-auto">
        <table class="w-full text-xs">
          <thead>
            <tr class="text-left text-[var(--text-muted)] border-b border-[var(--border-subtle)]">
              <th class="px-3 py-2 font-semibold">Grupo</th>
              <th class="px-3 py-2 font-semibold">Métrica</th>
              <th class="px-3 py-2 font-semibold text-right">Valor</th>
            </tr>
          </thead>
          <tbody>
            {#each tableRows as [group, name, value], i (i)}
              <tr class="border-b border-[var(--border-subtle)] last:border-0">
                <td class="px-3 py-1.5 text-[var(--text-muted)]">{group}</td>
                <td class="px-3 py-1.5 text-[var(--text-primary)]">{name}</td>
                <td class="px-3 py-1.5 text-right font-mono text-[var(--text-primary)]">{value}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  {/if}
</div>
