<script lang="ts">
  import { requires } from '../auth.svelte';
  import type { Agent, Decision, Story } from '../types';
  import {
    Bot,
    CheckCircle2,
    Brain,
    PanelRightClose,
    PanelRightOpen,
    Sparkles,
    Shield,
    Plus,
    Loader2
  } from 'lucide-svelte';

  interface Props {
    agents?: Agent[];
    decisions?: Decision[];
    /** Historias del sprint activo (para mostrar las que esperan revisión del PO) */
    stories?: Story[];
    sprintName?: string;
    isOpen?: boolean;
    activeAgentName?: string | null;
    onToggle?: () => void;
    onReviewClick?: () => void;
    onAddAgentClick?: () => void;
  }

  let {
    stories = [],
    sprintName = '',
    agents = [],
    decisions = [],
    isOpen = true,
    activeAgentName = null,
    onToggle,
    onReviewClick,
    onAddAgentClick
  }: Props = $props();

  const inReview = $derived(stories.filter((st) => st.status === 'review'));
  const doneCount = $derived(stories.filter((st) => st.status === 'done').length);

  function isAgentActive(agent: Agent): boolean {
    if (activeAgentName) {
      const active = activeAgentName.trim().toLowerCase();
      const name = (agent.name || '').trim().toLowerCase();
      const id = (agent.id || '').trim().toLowerCase();
      const slug = (agent.slug || '').trim().toLowerCase();
      if (active === name || active === id || active === slug) {
        return true;
      }
      if (active.length > 2 && (name.includes(active) || active.includes(name))) {
        return true;
      }
    }
    return agent.status === 'working' || agent.status === 'busy';
  }

  function getStatusColor(status: Agent['status']) {
    switch (status) {
      case 'active':
        return 'bg-emerald-500';
      case 'working':
        return 'bg-cyan-400 animate-pulse';
      case 'blocked':
        return 'bg-rose-500';
      case 'paused':
        return 'bg-amber-400';
      default:
        return 'bg-slate-400';
    }
  }

  function getProviderBadge(provider: string, model: string) {
    if (provider.toLowerCase().includes('anthropic')) return 'Claude 3.5';
    if (provider.toLowerCase().includes('openai')) return model.includes('mini') ? 'gpt-4o-mini' : 'gpt-4o';
    if (provider.toLowerCase().includes('google')) return 'Gemini 1.5';
    return model;
  }
</script>

{#if isOpen}
  <aside class="w-76 flex-shrink-0 flex flex-col gap-3 border-l border-[var(--border-subtle)] bg-[var(--bg-sidebar)] p-3 overflow-y-auto select-none transition-all duration-200">
    <!-- Header with minimize button -->
    <div class="flex items-center justify-between pb-1 px-1">
      <span class="text-[11px] font-bold text-[var(--text-muted)] uppercase tracking-wider">Paneles Auxiliares</span>
      <button
        onclick={onToggle}
        class="text-[var(--text-muted)] hover:text-[var(--text-primary)] p-1 rounded-md hover:bg-[var(--bg-card)] transition-colors cursor-pointer"
        title="Minimizar panel derecho"
      >
        <PanelRightClose size={16} />
      </button>
    </div>

    <!-- 1. AI Engineering Team -->
    <div class="p-3 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] shadow-xs">
      <div class="flex items-center justify-between pb-2 mb-2 border-b border-[var(--border-subtle)]">
        <div class="flex items-center gap-1.5">
          <Bot size={15} class="text-cyan-500" />
          <span class="font-bold text-xs text-[var(--text-primary)]">AI Engineering Team</span>
        </div>
        <div class="flex items-center gap-1.5">
          <span class="text-[10px] font-semibold text-[var(--text-muted)]">{agents.length} agentes</span>
          {#if onAddAgentClick}
            <button
              use:requires={'admin'} onclick={onAddAgentClick}
              class="text-xs font-bold text-[var(--text-secondary)] hover:text-[var(--text-primary)] p-0.5 rounded cursor-pointer leading-none"
              title="Registrar nuevo agente real"
            >
              +
            </button>
          {/if}
        </div>
      </div>

      {#if agents.length === 0}
        <div class="p-3 rounded-lg border border-dashed border-[var(--border-subtle)] text-center flex flex-col items-center justify-center gap-1.5 my-1 bg-[var(--bg-subtle)]/30">
          <div class="w-7 h-7 rounded-full bg-[var(--bg-card)] border border-[var(--border-subtle)] flex items-center justify-center text-[var(--text-muted)]">
            <Bot size={15} />
          </div>
          <span class="text-xs font-semibold text-[var(--text-primary)]">Sin agentes conectados</span>
          <p class="text-[10px] text-[var(--text-muted)] leading-tight max-w-[200px]">
            Conecta agentes vía MCP stdio (<code class="bg-[var(--bg-card)] px-1.5 py-0.5 rounded border border-[var(--border-subtle)] text-[var(--text-primary)] font-mono">orqestrai mcp</code>) o registra uno nuevo.
          </p>
          {#if onAddAgentClick}
            <button
              use:requires={'admin'} onclick={onAddAgentClick}
              class="mt-1 px-2.5 py-1 rounded-lg text-[10px] font-semibold bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] text-[var(--text-primary)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] transition-all cursor-pointer flex items-center gap-1 shadow-xs"
            >
              <Plus size={11} class="text-[var(--accent-cyan)]" />
              <span>Registrar Agente</span>
            </button>
          {/if}
        </div>
      {:else}
        <div class="space-y-1.5">
          {#each agents as agent}
            {@const isActive = isAgentActive(agent)}
            <div class="p-1.5 rounded-lg border transition-all {
              isActive
                ? 'bg-cyan-950/30 border-cyan-500/60 shadow-xs ring-1 ring-cyan-500/30'
                : 'bg-[var(--bg-subtle)]/70 hover:bg-[var(--bg-card-hover)] border-[var(--border-subtle)]'
            }">
              <div class="flex items-center justify-between gap-1.5">
                <div class="flex items-center gap-1.5 min-w-0">
                  {#if isActive}
                    <Loader2 size={11} class="animate-spin text-cyan-400 shrink-0" />
                  {:else}
                    <span class="w-2 h-2 rounded-full {getStatusColor(agent.status)} flex-shrink-0"></span>
                  {/if}
                  <span class="text-xs font-bold truncate {isActive ? 'text-cyan-300' : 'text-[var(--text-primary)]'}">{agent.name}</span>
                </div>

                {#if isActive}
                  <span class="text-[9px] font-bold px-1.5 py-0.2 rounded-full bg-cyan-500/20 text-cyan-300 border border-cyan-500/40 animate-pulse whitespace-nowrap flex-shrink-0">
                    En Ejecución
                  </span>
                {:else}
                  <span class="text-[9px] font-mono text-[var(--text-muted)] bg-[var(--bg-card)] px-1.5 py-0.2 rounded border border-[var(--border-subtle)] whitespace-nowrap flex-shrink-0">
                    {getProviderBadge(agent.provider, agent.model_name)}
                  </span>
                {/if}
              </div>

              <p class="text-[10px] text-[var(--text-muted)] leading-tight pl-3.5 mt-0.5 truncate">
                {agent.system_prompt || agent.role}
              </p>
            </div>
          {/each}
        </div>
      {/if}
    </div>

    <!-- 2. Decision & Review -->
    <div class="p-3 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] shadow-xs">
      <div class="flex items-center justify-between pb-2 mb-2 border-b border-[var(--border-subtle)]">
        <div class="flex items-center gap-1.5">
          <CheckCircle2 size={15} class="text-emerald-500" />
          <span class="font-bold text-xs text-[var(--text-primary)]">Decision & Review</span>
        </div>
        <button onclick={onReviewClick} class="text-[10px] font-semibold text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:underline cursor-pointer">Ver todo</button>
      </div>

      <!-- Historias que esperan la revisión del PO -->
      <div class="p-2 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-subtle)] mb-2">
        <div class="flex items-center justify-between text-[10px] mb-1">
          <span class="font-bold text-emerald-500 flex items-center gap-1">
            <CheckCircle2 size={11} /> PO Review
          </span>
          <span class="text-[var(--text-muted)] font-medium truncate max-w-[60%]">{sprintName.split(':')[0]}</span>
        </div>
        <p class="text-[11px] text-[var(--text-secondary)] leading-relaxed">
          {#if inReview.length === 0}
            Nada pendiente de tu revisión en este sprint.
          {:else}
            {inReview.length} {inReview.length === 1 ? 'historia espera' : 'historias esperan'} tu validación · {doneCount} {doneCount === 1 ? 'hecha' : 'hechas'}
          {/if}
        </p>
      </div>

      {#if inReview.length > 0}
        <div class="space-y-1 text-[11px]">
          <div class="text-[10px] font-bold text-[var(--text-muted)] uppercase tracking-wider mb-0.5">En revisión</div>
          {#each inReview.slice(0, 4) as st (st.id)}
            <button onclick={onReviewClick} class="w-full flex items-center justify-between gap-2 py-1 px-1.5 rounded hover:bg-[var(--bg-subtle)] text-left">
              <span class="text-[var(--text-secondary)] truncate">{st.title}</span>
              <span class="shrink-0 font-semibold text-[10px] text-[var(--text-secondary)] bg-[var(--bg-card)] px-1.5 py-0.5 rounded border border-[var(--border-subtle)]">{st.story_points ?? 0} SP</span>
            </button>
          {/each}
        </div>
      {/if}
    </div>

    <!-- 3. Memory & Experience (ADRs & Insights) -->
    <div class="p-3 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] shadow-xs">
      <div class="flex items-center justify-between pb-2 mb-2 border-b border-[var(--border-subtle)]">
        <div class="flex items-center gap-1.5">
          <Brain size={15} class="text-[var(--accent-purple)]" />
          <span class="font-bold text-xs text-[var(--text-primary)]">Memory & Experience</span>
        </div>
        <span class="text-[10px] font-semibold text-[var(--text-muted)]">ADRs</span>
      </div>

      <div class="space-y-1.5 text-[11px]">
        {#each decisions as dec}
          <div class="p-2 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
            <div class="flex items-center justify-between text-[10px] font-bold text-[var(--text-primary)] mb-0.5">
              <span class="font-mono text-[var(--accent-purple)]">📄 {dec.id}</span>
              <span class="text-[var(--text-muted)] font-normal text-[9px]">Aceptado</span>
            </div>
            <div class="font-semibold text-[var(--text-primary)] mb-0.5 truncate">{dec.title}</div>
            <p class="text-[10px] text-[var(--text-muted)] leading-tight line-clamp-2">{dec.decision}</p>
          </div>
        {/each}
      </div>
    </div>
  </aside>
{:else}
  <!-- Collapsed Slim Vertical Rail -->
  <aside class="w-12 flex-shrink-0 flex flex-col items-center justify-between border-l border-[var(--border-subtle)] bg-[var(--bg-sidebar)] py-3 px-1 select-none transition-all duration-200">
    <button
      onclick={onToggle}
      class="text-[var(--text-muted)] hover:text-[var(--text-primary)] p-1.5 rounded-lg hover:bg-[var(--bg-card)] transition-colors cursor-pointer mb-4"
      title="Expandir panel derecho"
    >
      <PanelRightOpen size={17} />
    </button>

    <div class="space-y-3 flex flex-col items-center">
      <button onclick={onToggle} class="p-1.5 rounded-lg text-cyan-500 hover:bg-[var(--bg-card)] cursor-pointer" title="AI Engineering Team">
        <Bot size={17} />
      </button>
      <button onclick={onToggle} class="p-1.5 rounded-lg text-emerald-500 hover:bg-[var(--bg-card)] cursor-pointer" title="Decision & Review">
        <CheckCircle2 size={17} />
      </button>
      <button onclick={onToggle} class="p-1.5 rounded-lg text-purple-500 hover:bg-[var(--bg-card)] cursor-pointer" title="Memory & ADRs">
        <Brain size={17} />
      </button>
    </div>

    <div class="text-[10px] font-bold font-mono text-[var(--text-muted)] tracking-wider rotate-90 my-4">
      TEAM
    </div>
  </aside>
{/if}
