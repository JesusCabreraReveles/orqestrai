<script lang="ts">
  import { requires, can, notAllowed } from '../auth.svelte';
  import { subscribe } from '../events';
  import { onMount } from 'svelte';
  import type { Project } from '../types';
  import {
    Bot,
    Play,
    Pause,
    AlertTriangle,
    Terminal,
    RotateCcw,
    X,
    Activity,
    ShieldAlert,
    Cpu,
    Coins,
    Sparkles,
    Clock,
    FolderGit2,
    Loader2,
    CheckCircle2
  } from 'lucide-svelte';

  interface Props {
    currentProject?: Project;
    projects?: Project[];
  }

  let {
    currentProject = undefined,
    projects = [],
  }: Props = $props();

  interface DaemonState {
    id: string;
    is_enabled: boolean;
    autonomy_scope?: string | null;
    target_project_id?: string | null;
    active_runs: number;
    max_parallel_agents: number;
    circuit_breaker_tripped: boolean;
    trip_reason: string | null;
    total_runs_completed: number;
    total_tokens_consumed: number;
    total_cost_usd: number;
    last_heartbeat: string | null;
    updated_at: string | null;
    active_agent_name?: string | null;
    active_story_title?: string | null;
    active_task_title?: string | null;
    active_working_dir?: string | null;
    active_started_at?: string | null;
  }

  interface DaemonLog {
    id: string;
    story_id: string | null;
    task_id: string | null;
    agent_id: string | null;
    role: string | null;
    event_type: string;
    status: string;
    message: string;
    tokens_used: number;
    cost_usd: number;
    created_at: string;
  }

  let daemonState = $state<DaemonState>({
    id: 'global',
    is_enabled: false,
    autonomy_scope: 'global',
    target_project_id: null,
    active_runs: 0,
    max_parallel_agents: 2,
    circuit_breaker_tripped: false,
    trip_reason: null,
    total_runs_completed: 0,
    total_tokens_consumed: 0,
    total_cost_usd: 0,
    last_heartbeat: null,
    updated_at: null,
  });

  let logs = $state<DaemonLog[]>([]);
  let isConsoleOpen = $state(false);
  let isToggling = $state(false);
  let showScopeModal = $state(false);

  let currentTargetProjectName = $derived.by(() => {
    if (!daemonState.target_project_id) return null;
    const found = projects.find(p => p.id === daemonState.target_project_id);
    return found ? found.name : daemonState.target_project_id;
  });

  async function loadDaemonStatus() {
    try {
      const res = await fetch('/api/daemon/status');
      if (res.ok) {
        const data = await res.json();
        daemonState = data.state;
        logs = data.logs || [];
      }
    } catch (e) {
      console.error('Error fetching daemon status:', e);
    }
  }

  function handleToggleClick() {
    // El indicador se ve con cualquier rol; encender/apagar el runner es de administradores
    if (!can('admin')) {
      notAllowed('Encender o apagar el runner corresponde a un administrador.');
      return;
    }
    if (daemonState.circuit_breaker_tripped) {
      isConsoleOpen = true;
      return;
    }
    if (daemonState.is_enabled) {
      executeToggle(false);
    } else {
      showScopeModal = true;
    }
  }

  async function executeToggle(enable: boolean, scope: 'global' | 'project' = 'global', projectId?: string | null) {
    isToggling = true;
    showScopeModal = false;
    try {
      const res = await fetch('/api/daemon/toggle', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          is_enabled: enable,
          scope: enable ? scope : undefined,
          project_id: enable && scope === 'project' ? projectId : undefined,
        }),
      });
      if (res.ok) {
        daemonState = await res.json();
      }
    } catch (e) {
      console.error('Error toggling daemon:', e);
    } finally {
      isToggling = false;
    }
  }

  async function resetBreaker() {
    try {
      const res = await fetch('/api/daemon/reset_breaker', { method: 'POST' });
      if (res.ok) {
        daemonState = await res.json();
        loadDaemonStatus();
      }
    } catch (e) {
      console.error('Error resetting circuit breaker:', e);
    }
  }

  let elapsedSeconds = $state(0);
  let localTimerStart = $state<number | null>(null);

  let isActiveRun = $derived(
    Boolean(
      daemonState.active_runs > 0 ||
      daemonState.active_agent_name ||
      daemonState.active_task_title
    )
  );

  $effect(() => {
    if (isActiveRun) {
      if (!localTimerStart) {
        localTimerStart = Date.now();
      }
      const updateTimer = () => {
        try {
          if (daemonState.active_started_at) {
            const raw = daemonState.active_started_at;
            const utcStr = raw.includes('Z') || raw.includes('+') ? raw : raw.replace(' ', 'T') + 'Z';
            const started = new Date(utcStr).getTime();
            if (!isNaN(started) && started > 0) {
              elapsedSeconds = Math.max(0, Math.floor((Date.now() - started) / 1000));
              return;
            }
          }
          if (localTimerStart) {
            elapsedSeconds = Math.max(0, Math.floor((Date.now() - localTimerStart) / 1000));
          }
        } catch {
          elapsedSeconds = 0;
        }
      };
      updateTimer();
      const interval = setInterval(updateTimer, 1000);
      return () => clearInterval(interval);
    } else {
      elapsedSeconds = 0;
      localTimerStart = null;
    }
  });

  function formatDuration(secs: number): string {
    const m = Math.floor(secs / 60);
    const s = secs % 60;
    return `${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}`;
  }

  function formatLocalTime(ts: string): string {
    if (!ts) return '';
    try {
      const utcStr = ts.includes('Z') || ts.includes('+') ? ts : ts.replace(' ', 'T') + 'Z';
      const d = new Date(utcStr);
      return isNaN(d.getTime()) ? ts : d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });
    } catch {
      return ts;
    }
  }

  onMount(() => {
    loadDaemonStatus();

    const sse = subscribe();

    sse.addEventListener('daemon_state_changed', (e: MessageEvent) => {
      try {
        const payload = JSON.parse(e.data).payload || {};
        if (payload.is_enabled !== undefined) daemonState.is_enabled = payload.is_enabled;
        if (payload.autonomy_scope !== undefined) daemonState.autonomy_scope = payload.autonomy_scope;
        if (payload.target_project_id !== undefined) daemonState.target_project_id = payload.target_project_id;
        if (payload.circuit_breaker_tripped !== undefined) daemonState.circuit_breaker_tripped = payload.circuit_breaker_tripped;
        if (payload.trip_reason !== undefined) daemonState.trip_reason = payload.trip_reason;

        if (payload.active_runs === 0 || payload.active_agent_name === null) {
          daemonState.active_runs = 0;
          daemonState.active_agent_name = null;
          daemonState.active_story_title = null;
          daemonState.active_task_title = null;
          daemonState.active_working_dir = null;
          daemonState.active_started_at = null;
        } else {
          if (payload.active_runs !== undefined) daemonState.active_runs = payload.active_runs;
          if (payload.active_agent_name !== undefined) daemonState.active_agent_name = payload.active_agent_name;
          if (payload.active_story_title !== undefined) daemonState.active_story_title = payload.active_story_title;
          if (payload.active_task_title !== undefined) daemonState.active_task_title = payload.active_task_title;
          if (payload.active_working_dir !== undefined) daemonState.active_working_dir = payload.active_working_dir;
          if (payload.active_started_at !== undefined) daemonState.active_started_at = payload.active_started_at;
        }
      } catch {}
    });

    sse.addEventListener('daemon_activity', (e: MessageEvent) => {
      try {
        const newLog = JSON.parse(e.data).payload;
        logs = [newLog, ...logs.slice(0, 49)];
      } catch {}
    });

    const poll = setInterval(() => {
      if (document.visibilityState === 'visible') {
        loadDaemonStatus();
      }
    }, 4000);

    return () => {
      sse.close();
      clearInterval(poll);
    };
  });
</script>

<div class="flex items-center gap-2">
  <!-- Autonomy Toggle Pill -->
  {#if daemonState.circuit_breaker_tripped}
    <button
      onclick={() => (isConsoleOpen = true)}
      class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-red-500/20 text-red-400 border border-red-500/40 text-xs font-bold hover:bg-red-500/30 transition-all cursor-pointer shadow-xs animate-pulse"
      title={daemonState.trip_reason || 'Circuit Breaker activado por seguridad FinOps'}
    >
      <AlertTriangle size={14} class="shrink-0 text-red-400" />
      <span>Breaker Tripped</span>
    </button>
  {:else}
    <div class="flex items-center rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-card)] p-0.5 shadow-xs">
      <button
        onclick={handleToggleClick}
        disabled={isToggling}
        class="flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs font-semibold transition-all cursor-pointer {
          daemonState.circuit_breaker_tripped
            ? 'bg-rose-500/20 text-rose-700 dark:text-rose-300 font-bold border border-rose-500/40 shadow-xs'
            : daemonState.is_enabled
              ? 'bg-emerald-500/15 text-emerald-800 dark:text-emerald-300 font-bold border border-emerald-500/30 dark:border-emerald-500/40 shadow-xs'
              : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
        }"
        title={daemonState.circuit_breaker_tripped ? 'Circuit Breaker disparado: ejecución bloqueada' : daemonState.is_enabled ? 'Desactivar modo autónomo desatendido' : 'Activar ejecución autónoma desatendida'}
      >
        <span class="w-2 h-2 rounded-full {daemonState.circuit_breaker_tripped ? 'bg-rose-400 animate-pulse' : daemonState.is_enabled ? 'bg-emerald-500 animate-ping' : 'bg-zinc-600'}"></span>
        <Bot size={13} class={daemonState.circuit_breaker_tripped ? 'text-rose-500 dark:text-rose-400' : daemonState.is_enabled ? 'text-emerald-700 dark:text-emerald-400' : 'text-[var(--text-muted)]'} />
        <span>Autonomía:</span>
        <span class="uppercase tracking-wider text-[10px] font-bold">
          {#if daemonState.circuit_breaker_tripped}
            BLOQUEADO
          {:else if daemonState.is_enabled}
            {#if daemonState.autonomy_scope === 'project'}
              ON • {currentTargetProjectName || currentProject?.name || 'PROYECTO'}
            {:else}
              ON • GLOBAL
            {/if}
          {:else}
            OFF
          {/if}
        </span>
        {#if isActiveRun && daemonState.is_enabled}
          <span
            class="text-[9px] font-bold px-2 py-0.5 rounded-full inline-flex items-center gap-1.5 shadow-sm border transition-colors hidden sm:inline-flex bg-zinc-950 text-white border-zinc-700 dark:bg-black dark:text-zinc-100 dark:border-zinc-700"
            title="Turno Activo: {daemonState.active_agent_name || 'Agente'} — {formatDuration(elapsedSeconds)}"
          >
            <span class="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse shrink-0"></span>
            <span class="font-mono text-[9px] text-zinc-200 dark:text-zinc-200 font-semibold">{formatDuration(elapsedSeconds)}</span>
          </span>
        {/if}
      </button>

      <button
        onclick={() => (isConsoleOpen = true)}
        class="p-1 px-1.5 text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] rounded transition-colors cursor-pointer"
        title="Abrir Consola y Monitor del Runner Autónomo"
      >
        <Terminal size={13} />
      </button>
    </div>
  {/if}
</div>

<!-- Modal / Drawer: Consola del Runner Autónomo -->
{#if isConsoleOpen}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-4 bg-black/60 backdrop-blur-xs">
    <div class="relative w-full max-w-4xl max-h-[90vh] flex flex-col rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-card)] shadow-2xl overflow-hidden animate-in fade-in zoom-in-95 duration-150">
      
      <!-- Header -->
      <div class="flex items-center justify-between px-5 py-4 border-b border-[var(--border-subtle)] bg-[var(--bg-subtle)]">
        <div class="flex items-center gap-2.5">
          <div class="w-8 h-8 rounded-xl bg-[var(--accent-cyan-bg)] flex items-center justify-center text-[var(--card-id-color)]">
            <Bot size={18} />
          </div>
          <div>
            <h2 class="text-sm font-bold text-[var(--text-primary)] flex items-center gap-2">
              <span>OrqestrAI Autonomous Runner Daemon</span>
              {#if daemonState.is_enabled}
                <span class="text-[10px] font-bold px-2 py-0.5 rounded-full bg-emerald-500/20 text-emerald-400 border border-emerald-500/30">ACTIVO</span>
              {:else if daemonState.circuit_breaker_tripped}
                <span class="text-[10px] font-bold px-2 py-0.5 rounded-full bg-rose-500/20 text-rose-400 border border-rose-500/30">BLOQUEADO</span>
              {:else}
                <span class="text-[10px] font-bold px-2 py-0.5 rounded-full bg-zinc-800 text-zinc-400 border border-zinc-700">PAUSADO</span>
              {/if}
            </h2>
            <p class="text-[11px] text-[var(--text-secondary)]">Supervisor reactivo desatendido, loop de eventos en SQLite y protección FinOps</p>
          </div>
        </div>

        <button
          onclick={() => (isConsoleOpen = false)}
          class="w-8 h-8 rounded-lg flex items-center justify-center text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-card)] transition-colors cursor-pointer"
        >
          <X size={18} />
        </button>
      </div>

      <!-- Metrics bar -->
      <div class="grid grid-cols-2 sm:grid-cols-4 gap-3 p-4 border-b border-[var(--border-subtle)] bg-[var(--bg-app)]">
        <div class="p-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)]">
          <div class="text-[10px] font-bold text-[var(--text-muted)] uppercase tracking-wider mb-1 flex items-center gap-1.5">
            <Activity size={12} class="text-[var(--accent-cyan)]" /> Corridas Exitosas
          </div>
          <div class="text-lg font-black text-[var(--text-primary)]">{daemonState.total_runs_completed}</div>
        </div>

        <div class="p-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)]">
          <div class="text-[10px] font-bold text-[var(--text-muted)] uppercase tracking-wider mb-1 flex items-center gap-1.5">
            <Cpu size={12} class="text-blue-400" /> Tokens Totales
          </div>
          <div class="text-lg font-black text-[var(--text-primary)]">{daemonState.total_tokens_consumed.toLocaleString()}</div>
        </div>

        <div class="p-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)]">
          <div class="text-[10px] font-bold text-[var(--text-muted)] uppercase tracking-wider mb-1 flex items-center gap-1.5">
            <Coins size={12} class="text-amber-400" /> Costo FinOps
          </div>
          <div class="text-lg font-black text-[var(--text-primary)]">${daemonState.total_cost_usd.toFixed(4)} USD</div>
        </div>

        <div class="p-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] flex flex-col justify-center">
          {#if daemonState.circuit_breaker_tripped}
            <button
              use:requires={'admin'} onclick={resetBreaker}
              class="w-full py-1.5 px-2.5 rounded-lg bg-red-500/20 hover:bg-red-500/30 text-red-300 border border-red-500/40 text-xs font-bold transition-all cursor-pointer flex items-center justify-center gap-1.5"
            >
              <RotateCcw size={13} /> Restablecer Breaker
            </button>
          {:else}
            <button
              onclick={handleToggleClick}
              class="w-full py-1.5 px-2.5 rounded-lg text-xs font-bold transition-all cursor-pointer flex items-center justify-center gap-1.5 {
                daemonState.is_enabled
                  ? 'bg-amber-500/20 text-amber-300 border border-amber-500/30 hover:bg-amber-500/30'
                  : 'bg-emerald-500/20 text-emerald-300 border border-emerald-500/30 hover:bg-emerald-500/30'
              }"
            >
              {#if daemonState.is_enabled}
                <Pause size={13} /> Pausar Autonomía
              {:else}
                <Play size={13} /> Iniciar Autonomía
              {/if}
            </button>
          {/if}
        </div>
      </div>

      <!-- Warning if Breaker Tripped -->
      {#if daemonState.circuit_breaker_tripped}
        <div class="m-4 p-3.5 rounded-xl border border-red-500/40 bg-red-500/10 flex items-start gap-3">
          <ShieldAlert size={20} class="text-red-400 shrink-0 mt-0.5" />
          <div class="text-xs">
            <div class="font-bold text-red-300">Circuit Breaker Disparado — Parada Automática de Protección</div>
            <div class="text-red-200/80 mt-0.5">{daemonState.trip_reason}</div>
          </div>
        </div>
      {/if}

      <!-- Panel de 'Turno Activo en Curso' en la Consola del Daemon (OAI-S1507 T2) -->
      {#if isActiveRun}
        <div class="mx-4 mt-4 p-4 rounded-xl border border-cyan-500/50 bg-gradient-to-r from-cyan-950/60 via-blue-950/40 to-zinc-900/80 shadow-lg relative overflow-hidden animate-in fade-in duration-200">
          <div class="flex items-center justify-between mb-3 pb-2.5 border-b border-cyan-500/20">
            <div class="flex items-center gap-2">
              <span class="relative flex h-2.5 w-2.5">
                <span class="animate-ping absolute inline-flex h-full w-full rounded-full bg-cyan-400 opacity-75"></span>
                <span class="relative inline-flex rounded-full h-2.5 w-2.5 bg-cyan-500"></span>
              </span>
              <span class="text-xs font-bold text-cyan-300 uppercase tracking-wider">Turno Activo en Curso</span>
              <span class="text-[9px] font-bold px-2 py-0.5 rounded-full bg-cyan-500/20 text-cyan-300 border border-cyan-500/40 animate-pulse flex items-center gap-1 shadow-xs">
                <Loader2 size={10} class="animate-spin text-cyan-400 shrink-0" />
                <span>EN EJECUCIÓN</span>
              </span>
            </div>
            <div class="flex items-center gap-1.5 text-xs font-mono font-bold text-cyan-300 bg-cyan-950/90 px-2.5 py-1 rounded-md border border-cyan-600/50 shadow-inner">
              <Clock size={13} class="animate-spin text-cyan-400 shrink-0" />
              <span>{formatDuration(elapsedSeconds)}</span>
            </div>
          </div>

          <div class="grid grid-cols-1 md:grid-cols-2 gap-3 text-xs">
            <div class="flex items-center gap-2 min-w-0">
              <span class="text-[var(--text-muted)] text-[11px] w-28 shrink-0 font-medium">Nombre del Agente:</span>
              <span class="font-bold text-[var(--text-primary)] flex items-center gap-1.5 truncate">
                <Bot size={14} class="text-cyan-400 shrink-0" />
                <span class="text-cyan-200 font-semibold truncate">{daemonState.active_agent_name || 'Agente Autónomo'}</span>
              </span>
            </div>

            <div class="flex items-center gap-2 min-w-0">
              <span class="text-[var(--text-muted)] text-[11px] w-28 shrink-0 font-medium">Historia:</span>
              <span class="text-zinc-200 font-medium truncate" title={daemonState.active_story_title || 'En curso'}>
                {daemonState.active_story_title || 'Historia en curso'}
              </span>
            </div>

            <div class="flex items-center gap-2 min-w-0">
              <span class="text-[var(--text-muted)] text-[11px] w-28 shrink-0 font-medium">Subtarea activa:</span>
              <span class="text-cyan-200 font-semibold truncate bg-cyan-500/15 px-2 py-0.5 rounded border border-cyan-500/30 text-[11px]" title={daemonState.active_task_title || 'Subtarea activa'}>
                {daemonState.active_task_title || 'Subtarea activa'}
              </span>
            </div>

            <div class="flex items-center gap-2 min-w-0">
              <span class="text-[var(--text-muted)] text-[11px] w-28 shrink-0 font-medium">Repositorio local:</span>
              <span class="font-mono text-[11px] text-zinc-300 truncate flex items-center gap-1" title={daemonState.active_working_dir || '.'}>
                <FolderGit2 size={13} class="text-cyan-400 shrink-0" />
                <span class="truncate">{daemonState.active_working_dir || '.'}</span>
              </span>
            </div>
          </div>
        </div>
      {:else}
        <!-- Transición limpia a estado libre (idle) -->
        <div class="mx-4 mt-4 p-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-app)]/50 flex items-center justify-between text-xs animate-in fade-in duration-150">
          <div class="flex items-center gap-2 text-[var(--text-secondary)]">
            <span class="w-2 h-2 rounded-full bg-emerald-500"></span>
            <span>Estado del Runner: <span class="font-semibold text-emerald-400">Libre (Idle)</span></span>
            <span class="text-[var(--text-muted)] hidden sm:inline">— Sin turnos activos en curso</span>
          </div>
          <div class="text-[11px] font-mono text-[var(--text-muted)] flex items-center gap-1.5">
            <CheckCircle2 size={12} class="text-emerald-500/70" />
            <span>Listo para despachar</span>
          </div>
        </div>
      {/if}

      <!-- Realtime Log Terminal -->
      <div class="flex-1 overflow-hidden flex flex-col p-4">
        <div class="text-[11px] font-bold text-[var(--text-muted)] uppercase tracking-wider mb-2 flex items-center justify-between">
          <span>Registro de Eventos y Despacho en Vivo</span>
          <span class="text-[10px] font-mono text-[var(--text-muted)]">{logs.length} eventos registrados</span>
        </div>

        <div class="flex-1 overflow-y-auto rounded-xl border border-[var(--border-subtle)] bg-black/40 p-3 font-mono text-xs space-y-2">
          {#if logs.length === 0}
            <div class="text-zinc-500 text-center py-8">
              No hay eventos recientes del daemon. Activa la autonomía para comenzar la ejecución desatendida.
            </div>
          {:else}
            {#each logs as log (log.id)}
              <div class="p-2 rounded-lg bg-zinc-900/60 border border-zinc-800 flex items-start justify-between gap-3">
                <div class="space-y-1">
                  <div class="flex items-center gap-2">
                    <span class="text-[10px] font-bold px-1.5 py-0.5 rounded uppercase tracking-wider {
                      log.event_type === 'task_failed' || log.event_type === 'circuit_breaker_tripped' || log.status === 'tripped' || log.status === 'error' || log.status === 'failed' ? 'bg-rose-500/20 text-rose-400 border border-rose-500/40 font-bold' :
                      log.status === 'done' || log.status === 'success' || log.status === 'resumed' || log.event_type === 'autonomy_resumed' || log.event_type === 'circuit_breaker_reset' ? 'bg-emerald-500/20 text-emerald-400 border border-emerald-500/30 font-bold' :
                      log.status === 'paused' || log.event_type === 'autonomy_paused' ? 'bg-amber-500/20 text-amber-400 border border-amber-500/30 font-bold' :
                      log.status === 'in_progress' ? 'bg-blue-500/20 text-blue-400 border border-blue-500/30' :
                      'bg-zinc-800 text-zinc-300'
                    }">
                      {log.event_type}
                    </span>
                    {#if log.role}
                      <span class="text-[10px] text-zinc-400 font-bold">[{log.role}]</span>
                    {/if}
                    {#if log.story_id}
                      <span class="text-[10px] text-[var(--card-id-color)] font-mono">{log.story_id}</span>
                    {/if}
                  </div>
                  <div class="text-zinc-200 text-[11px]">{log.message}</div>
                </div>

                <div class="text-right shrink-0 text-[10px] text-zinc-500">
                  {#if log.tokens_used > 0}
                    <div>{log.tokens_used} tok (${log.cost_usd.toFixed(4)})</div>
                  {/if}
                  <div>{formatLocalTime(log.created_at)}</div>
                </div>
              </div>
            {/each}
          {/if}
        </div>
      </div>

    </div>
  </div>
{/if}

<!-- Scope Selection Modal -->
{#if showScopeModal}
  <div class="fixed inset-0 z-50 bg-black/60 backdrop-blur-xs flex items-center justify-center p-4">
    <div class="bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-2xl w-full max-w-md shadow-2xl p-6 space-y-5 animate-in fade-in zoom-in-95 duration-150">
      <div class="flex items-center justify-between">
        <div class="flex items-center gap-2.5">
          <div class="p-2 rounded-xl bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
            <Bot size={20} />
          </div>
          <div>
            <h3 class="font-bold text-sm text-[var(--text-primary)]">Activar Autonomía</h3>
            <p class="text-xs text-[var(--text-muted)]">Elige el alcance de ejecución</p>
          </div>
        </div>
        <button
          onclick={() => (showScopeModal = false)}
          class="p-1 rounded-lg hover:bg-[var(--bg-subtle)] text-[var(--text-muted)] cursor-pointer"
        >
          <X size={16} />
        </button>
      </div>

      <div class="text-xs text-[var(--text-secondary)] leading-relaxed">
        Tienes <span class="font-bold text-[var(--text-primary)]">{projects.length} proyectos</span> registrados en el Hub. Puedes limitar la autonomía para que solo trabaje en el proyecto actual y no toque proyectos pausados.
      </div>

      <div class="space-y-3">
        <!-- Option 1: Solo este proyecto -->
        <button
          use:requires={'admin'} onclick={() => executeToggle(true, 'project', currentProject?.id)}
          class="w-full text-left p-3.5 rounded-xl border border-emerald-500/30 bg-emerald-500/5 hover:bg-emerald-500/10 transition-all cursor-pointer group flex items-start gap-3"
        >
          <div class="p-1.5 rounded-lg bg-emerald-500/20 text-emerald-400 shrink-0 mt-0.5">
            <Sparkles size={16} />
          </div>
          <div class="flex-1 min-w-0">
            <div class="font-bold text-xs text-emerald-400 group-hover:text-emerald-300 flex items-center justify-between">
              <span>Solo este proyecto ({currentProject?.name || 'Actual'})</span>
              <span class="text-[10px] font-mono uppercase px-1.5 py-0.5 rounded bg-emerald-500/20 border border-emerald-500/30">Recomendado</span>
            </div>
            <p class="text-[11px] text-[var(--text-muted)] mt-1">
              Solo se despacharán historias y agentes de <strong class="text-[var(--text-primary)]">{currentProject?.name || 'este proyecto'}</strong>. Los demás proyectos quedan protegidos y en pausa.
            </p>
          </div>
        </button>

        <!-- Option 2: Todos los proyectos -->
        <button
          use:requires={'admin'} onclick={() => executeToggle(true, 'global', null)}
          class="w-full text-left p-3.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)] hover:border-[var(--border-bright)] hover:bg-[var(--bg-card)] transition-all cursor-pointer group flex items-start gap-3"
        >
          <div class="p-1.5 rounded-lg bg-cyan-500/15 text-cyan-400 shrink-0 mt-0.5">
            <Cpu size={16} />
          </div>
          <div class="flex-1 min-w-0">
            <div class="font-bold text-xs text-[var(--text-primary)] group-hover:text-cyan-300">
              Todos los proyectos ({projects.length} proyectos)
            </div>
            <p class="text-[11px] text-[var(--text-muted)] mt-1">
              El daemon buscará y ejecutará historias en paralelo en todos los proyectos que tengan sprints activos.
            </p>
          </div>
        </button>
      </div>

      <div class="pt-2 flex justify-end">
        <button
          onclick={() => (showScopeModal = false)}
          class="px-4 py-2 text-xs font-semibold rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--border-subtle)] text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
        >
          Cancelar
        </button>
      </div>
    </div>
  </div>
{/if}
