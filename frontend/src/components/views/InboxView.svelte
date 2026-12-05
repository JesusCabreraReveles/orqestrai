<script lang="ts">
  // Bandeja "Esperando por ti": todo lo que espera una acción del Product Owner, agrupado por tipo.
  import { inbox, loadInbox, type InboxItem } from '../../inbox.svelte';
  import type { Story } from '../../types';
  import {
    Inbox,
    CheckSquare,
    Ban,
    ShieldQuestion,
    ListChecks,
    UserRound,
    MessagesSquare,
    Shield,
    Lightbulb,
    OctagonAlert,
    ArrowRight,
    RefreshCw,
    PartyPopper,
  } from 'lucide-svelte';

  interface Props {
    projectId: string;
    stories?: Story[];
    onNavigate?: (view: string) => void;
    onStoryClick?: (story: Story) => void;
  }

  let { projectId, stories = [], onNavigate = () => {}, onStoryClick }: Props = $props();

  let refreshing = $state(false);

  $effect(() => {
    if (projectId && inbox.projectId !== projectId) loadInbox(projectId);
  });

  async function refresh() {
    refreshing = true;
    await loadInbox(projectId);
    refreshing = false;
  }

  const GROUPS: { kind: InboxItem['kind']; label: string; icon: any; color: string }[] = [
    { kind: 'circuit_breaker', label: 'Runner detenido', icon: OctagonAlert, color: 'var(--accent-rose)' },
    { kind: 'review', label: 'Historias para aceptar', icon: CheckSquare, color: 'var(--accent-purple)' },
    { kind: 'blocked', label: 'Historias bloqueadas', icon: Ban, color: 'var(--accent-rose)' },
    { kind: 'approval', label: 'Historias por aprobar', icon: ShieldQuestion, color: 'var(--accent-amber)' },
    { kind: 'plan_review', label: 'Planes por revisar', icon: ListChecks, color: 'var(--accent-amber)' },
    { kind: 'assigned_to_you', label: 'Asignadas a personas', icon: UserRound, color: 'var(--accent-cyan)' },
    { kind: 'refinement_draft', label: 'Borradores de refinamiento', icon: MessagesSquare, color: 'var(--accent-cyan)' },
    { kind: 'invariant_draft', label: 'Invariantes propuestas', icon: Shield, color: 'var(--accent-green)' },
    { kind: 'decision', label: 'Ideas y decisiones pendientes', icon: Lightbulb, color: 'var(--accent-green)' },
  ];

  const VIEW_LABEL: Record<string, string> = {
    board: 'Sprint Board',
    reviews: 'Sprint Review',
    planning: 'Sprint Planning',
    refinement: 'Refinement Studio',
    decisions: 'Decisions / ADRs',
  };

  let groups = $derived(
    GROUPS.map(g => ({ ...g, items: inbox.items.filter(i => i.kind === g.kind) })).filter(g => g.items.length > 0)
  );

  function parseDate(s: string | null): Date | null {
    if (!s) return null;
    // SQLite guarda CURRENT_TIMESTAMP en UTC sin zona ("2026-12-05 06:00:00")
    const iso = /[zZ]|[+-]\d\d:?\d\d$/.test(s) ? s : s.replace(' ', 'T') + 'Z';
    const d = new Date(iso);
    return isNaN(d.getTime()) ? null : d;
  }

  function since(s: string | null): string {
    const d = parseDate(s);
    if (!d) return '';
    const mins = Math.floor((Date.now() - d.getTime()) / 60000);
    if (mins < 1) return 'ahora';
    if (mins < 60) return `hace ${mins} min`;
    const hours = Math.floor(mins / 60);
    if (hours < 24) return `hace ${hours} h`;
    const days = Math.floor(hours / 24);
    return days === 1 ? 'hace 1 día' : `hace ${days} días`;
  }

  function open(item: InboxItem) {
    const story = item.story_id ? stories.find(s => s.id === item.story_id) : undefined;
    if (story && onStoryClick && (item.kind === 'blocked' || item.kind === 'assigned_to_you')) {
      onStoryClick(story);
      return;
    }
    onNavigate(item.view);
  }
</script>

<div class="flex-1 flex flex-col min-h-0 overflow-y-auto pr-1 space-y-4">
  <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)] gap-3">
    <div>
      <div class="flex items-center gap-2">
        <Inbox size={20} class="text-[var(--accent-cyan)]" />
        <h2 class="text-base font-bold text-[var(--text-primary)]">Esperando por ti</h2>
        {#if inbox.items.length > 0}
          <span class="text-[11px] font-bold px-2 py-0.5 rounded-full bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] border border-[var(--border-subtle)]">
            {inbox.items.length}
          </span>
        {/if}
      </div>
      <p class="text-[11px] text-[var(--text-muted)] mt-1">
        Todo lo que hoy necesita una decisión del Product Owner. Se actualiza solo cuando algo cambia.
      </p>
    </div>
    <button
      type="button"
      onclick={refresh}
      class="flex items-center gap-1.5 text-[11px] font-semibold px-2.5 py-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] text-[var(--text-secondary)] cursor-pointer"
    >
      <RefreshCw size={13} class={refreshing ? 'animate-spin' : ''} />
      Actualizar
    </button>
  </div>

  {#if inbox.loaded && groups.length === 0}
    <div class="flex-1 flex flex-col items-center justify-center text-center py-16 gap-2">
      <PartyPopper size={32} class="text-[var(--accent-cyan)]" />
      <p class="text-sm font-semibold text-[var(--text-primary)]">Nada espera por ti</p>
      <p class="text-[11px] text-[var(--text-muted)] max-w-sm">
        Cuando una historia termine, se bloquee o un agente proponga algo que requiera tu decisión, aparecerá aquí.
      </p>
    </div>
  {:else}
    {#each groups as group (group.kind)}
      {@const Icon = group.icon}
      <section class="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)]">
        <header class="flex items-center gap-2 px-4 py-2.5 border-b border-[var(--border-subtle)]">
          <Icon size={15} style="color: {group.color}" />
          <h3 class="text-xs font-bold text-[var(--text-primary)]">{group.label}</h3>
          <span class="text-[10px] font-bold text-[var(--text-muted)]">{group.items.length}</span>
        </header>
        <ul class="divide-y divide-[var(--border-subtle)]">
          {#each group.items as item (item.kind + (item.ref_id ?? item.title))}
            <li>
              <button
                type="button"
                onclick={() => open(item)}
                class="w-full flex items-center gap-3 px-4 py-2.5 text-left hover:bg-[var(--bg-card-hover)] cursor-pointer"
              >
                <div class="min-w-0 flex-1">
                  <div class="text-xs font-semibold text-[var(--text-primary)] truncate">{item.title}</div>
                  <div class="text-[11px] text-[var(--text-muted)] truncate">
                    {item.action}{#if item.detail}<span>&nbsp;· {item.detail}</span>{/if}
                  </div>
                </div>
                {#if item.since}
                  <span class="text-[10px] text-[var(--text-muted)] whitespace-nowrap">{since(item.since)}</span>
                {/if}
                <span class="flex items-center gap-1 text-[10px] font-semibold text-[var(--card-id-color)] whitespace-nowrap">
                  {VIEW_LABEL[item.view] ?? 'Abrir'}
                  <ArrowRight size={12} />
                </span>
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  {/if}
</div>
