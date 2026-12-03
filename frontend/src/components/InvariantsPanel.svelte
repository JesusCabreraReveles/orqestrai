<script lang="ts">
  import { requires } from '../auth.svelte';
  // Invariantes del proyecto: reglas que los agentes nunca deben romper.
  // El PO crea, activa y retira; el agente Architect solo propone (llegan como 'draft').
  import { ShieldAlert, Plus, Check, X, Archive } from 'lucide-svelte';
  import { onEvent } from '../events';

  interface Invariant {
    id: string;
    project_id: string;
    domain: string;
    title: string;
    description: string;
    severity: 'critical' | 'error' | 'warning' | 'advisory';
    authority: string;
    scope: string;
    condition: string;
    status: 'draft' | 'active' | 'deprecated' | 'superseded';
    created_at?: string | null;
  }

  let { projectId = '' }: { projectId?: string } = $props();

  let invariants = $state<Invariant[]>([]);
  let error = $state<string | null>(null);
  let busyId = $state<string | null>(null);
  let showForm = $state(false);
  let showRetired = $state(false);

  let fTitle = $state('');
  let fCondition = $state('');
  let fDescription = $state('');
  let fSeverity = $state<Invariant['severity']>('critical');
  let fDomain = $state('');
  let fScope = $state('*');

  const drafts = $derived(invariants.filter(i => i.status === 'draft'));
  const active = $derived(invariants.filter(i => i.status === 'active'));
  const retired = $derived(invariants.filter(i => i.status === 'deprecated' || i.status === 'superseded'));

  const SEVERITY_STYLE: Record<string, string> = {
    critical: 'bg-rose-500/15 text-rose-300 border-rose-500/40',
    error: 'bg-amber-500/15 text-amber-300 border-amber-500/40',
    warning: 'bg-yellow-500/10 text-yellow-300 border-yellow-500/30',
    advisory: 'bg-zinc-500/10 text-zinc-300 border-zinc-500/30',
  };

  async function load() {
    if (!projectId) return;
    try {
      const res = await fetch(`/api/projects/${encodeURIComponent(projectId)}/invariants`);
      invariants = res.ok ? await res.json() : [];
    } catch {
      error = 'No se pudieron cargar los invariantes.';
    }
  }

  $effect(() => {
    if (projectId) load();
  });

  $effect(() => onEvent('invariant_changed', (e: MessageEvent) => {
    try {
      const p = JSON.parse(e.data).payload;
      if (!p?.project_id || p.project_id === projectId) load();
    } catch {
      load();
    }
  }));

  async function setStatus(inv: Invariant, status: Invariant['status']) {
    busyId = inv.id;
    error = null;
    try {
      const res = await fetch(`/api/projects/${encodeURIComponent(projectId)}/invariants/${encodeURIComponent(inv.id)}`, {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ status }),
      });
      if (!res.ok) throw new Error((await res.json().catch(() => ({}))).error || `HTTP ${res.status}`);
      await load();
    } catch (e) {
      error = `No se pudo actualizar: ${e instanceof Error ? e.message : e}`;
    } finally {
      busyId = null;
    }
  }

  async function create(e: Event) {
    e.preventDefault();
    if (!fTitle.trim() || !fCondition.trim()) return;
    error = null;
    try {
      const res = await fetch(`/api/projects/${encodeURIComponent(projectId)}/invariants`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          title: fTitle.trim(),
          condition: fCondition.trim(),
          description: fDescription.trim(),
          severity: fSeverity,
          domain: fDomain.trim() || 'general',
          scope: fScope.trim() || '*',
        }),
      });
      if (!res.ok) throw new Error((await res.json().catch(() => ({}))).error || `HTTP ${res.status}`);
      fTitle = fCondition = fDescription = fDomain = '';
      fScope = '*';
      fSeverity = 'critical';
      showForm = false;
      await load();
    } catch (e) {
      error = `No se pudo crear: ${e instanceof Error ? e.message : e}`;
    }
  }
</script>

<section class="p-4 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] space-y-3 select-text">
  <div class="flex items-start justify-between gap-3 flex-wrap">
    <div>
      <h3 class="text-sm font-bold text-[var(--text-primary)] flex items-center gap-2">
        <ShieldAlert size={16} class="text-rose-400" /> Invariantes del proyecto
        <span class="text-[10px] font-mono px-1.5 py-0.5 rounded bg-[var(--bg-subtle)] text-[var(--text-secondary)]">{active.length} activos</span>
      </h3>
      <p class="text-[11px] text-[var(--text-muted)] mt-0.5 max-w-2xl">
        Reglas que los agentes nunca deben romper. Los activos se incluyen en el prompt del desarrollador y en la auditoría de QA, que rechaza la historia si se incumple uno <em>critical</em> o <em>error</em>. El Architect solo puede proponerlos; tú decides cuáles se activan.
      </p>
    </div>
    <button
      type="button"
      onclick={() => (showForm = !showForm)}
      class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg btn-primary font-semibold text-xs cursor-pointer"
    >
      <Plus size={14} /> Nuevo invariante
    </button>
  </div>

  {#if error}
    <p class="text-xs text-rose-300" role="alert">{error}</p>
  {/if}

  {#if showForm}
    use:requires={'product_owner'} <form onsubmit={create} class="grid gap-2.5 md:grid-cols-2 p-3 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-xs">
      <label class="space-y-1 md:col-span-2">
        <span class="font-semibold text-[var(--text-secondary)]">Título</span>
        <input bind:value={fTitle} required placeholder="Ej. Nunca force-push" class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-md px-2.5 py-1.5 text-[var(--text-primary)]" />
      </label>
      <label class="space-y-1 md:col-span-2">
        <span class="font-semibold text-[var(--text-secondary)]">Regla (verificable contra un diff)</span>
        <textarea bind:value={fCondition} required rows="2" placeholder="Ej. Ningún comando ni script usa git push --force ni git stash." class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-md px-2.5 py-1.5 text-[var(--text-primary)]"></textarea>
      </label>
      <label class="space-y-1 md:col-span-2">
        <span class="font-semibold text-[var(--text-secondary)]">Por qué (opcional)</span>
        <input bind:value={fDescription} placeholder="Motivo, incidente o ADR" class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-md px-2.5 py-1.5 text-[var(--text-primary)]" />
      </label>
      <label class="space-y-1">
        <span class="font-semibold text-[var(--text-secondary)]">Severidad</span>
        <select bind:value={fSeverity} class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-md px-2 py-1.5 text-[var(--text-primary)]">
          <option value="critical">critical: QA rechaza</option>
          <option value="error">error: QA rechaza</option>
          <option value="warning">warning: QA lo señala</option>
          <option value="advisory">advisory: orientativo</option>
        </select>
      </label>
      <div class="grid grid-cols-2 gap-2">
        <label class="space-y-1">
          <span class="font-semibold text-[var(--text-secondary)]">Dominio</span>
          <input bind:value={fDomain} placeholder="git, seguridad, datos…" class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-md px-2.5 py-1.5 text-[var(--text-primary)]" />
        </label>
        <label class="space-y-1">
          <span class="font-semibold text-[var(--text-secondary)]">Ámbito</span>
          <input bind:value={fScope} placeholder="* o repo/ruta" class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-md px-2.5 py-1.5 text-[var(--text-primary)]" />
        </label>
      </div>
      <div class="md:col-span-2 flex justify-end gap-2">
        <button type="button" onclick={() => (showForm = false)} class="px-3 py-1.5 rounded-md border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer">Cancelar</button>
        <button type="submit" class="px-3 py-1.5 rounded-md btn-primary font-semibold cursor-pointer">Crear y activar</button>
      </div>
    </form>
  {/if}

  {#if drafts.length > 0}
    <div class="space-y-2">
      <div class="text-[11px] font-bold uppercase tracking-wide text-amber-300">Propuestas pendientes de tu aprobación ({drafts.length})</div>
      {#each drafts as inv (inv.id)}
        <div class="p-3 rounded-lg border border-amber-500/35 bg-amber-500/5 text-xs space-y-1.5">
          <div class="flex items-start justify-between gap-3 flex-wrap">
            <div class="min-w-0">
              <span class="font-bold text-[var(--text-primary)]">{inv.title}</span>
              <span class="ml-1.5 text-[10px] px-1.5 py-0.5 rounded border {SEVERITY_STYLE[inv.severity]}">{inv.severity}</span>
              <span class="ml-1 text-[10px] text-[var(--text-muted)] font-mono">{inv.id} · {inv.domain} · {inv.scope}</span>
            </div>
            <div class="flex gap-1.5 shrink-0">
              <button type="button" disabled={busyId === inv.id} use:requires={'product_owner'} onclick={() => setStatus(inv, 'active')}
                class="flex items-center gap-1 px-2.5 py-1 rounded-md bg-emerald-600 hover:bg-emerald-500 text-white font-semibold cursor-pointer disabled:opacity-50">
                <Check size={12} /> Activar
              </button>
              <button type="button" disabled={busyId === inv.id} use:requires={'product_owner'} onclick={() => setStatus(inv, 'deprecated')}
                class="flex items-center gap-1 px-2.5 py-1 rounded-md border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer disabled:opacity-50">
                <X size={12} /> Descartar
              </button>
            </div>
          </div>
          <div class="text-[var(--text-primary)]">{inv.condition}</div>
          {#if inv.description}<div class="text-[var(--text-muted)]">{inv.description}</div>{/if}
          <div class="text-[10px] text-[var(--text-muted)]">{inv.authority}</div>
        </div>
      {/each}
    </div>
  {/if}

  {#if active.length > 0}
    <div class="divide-y divide-[var(--border-subtle)] rounded-lg border border-[var(--border-subtle)]">
      {#each active as inv (inv.id)}
        <div class="p-3 text-xs flex items-start justify-between gap-3">
          <div class="min-w-0 space-y-1">
            <div>
              <span class="font-bold text-[var(--text-primary)]">{inv.title}</span>
              <span class="ml-1.5 text-[10px] px-1.5 py-0.5 rounded border {SEVERITY_STYLE[inv.severity]}">{inv.severity}</span>
              <span class="ml-1 text-[10px] text-[var(--text-muted)] font-mono">{inv.id} · {inv.domain} · {inv.scope}</span>
            </div>
            <div class="text-[var(--text-secondary)]">{inv.condition}</div>
          </div>
          <button type="button" disabled={busyId === inv.id} use:requires={'product_owner'} onclick={() => setStatus(inv, 'deprecated')} title="Retirar"
            class="shrink-0 flex items-center gap-1 px-2 py-1 rounded-md border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer disabled:opacity-50">
            <Archive size={12} /> Retirar
          </button>
        </div>
      {/each}
    </div>
  {:else if drafts.length === 0}
    <p class="text-xs text-[var(--text-muted)] py-2">
      Este proyecto no tiene invariantes. Empieza por los críticos: qué no puede tocar nunca un agente (producción, credenciales, historia de git…).
    </p>
  {/if}

  {#if retired.length > 0}
    <button type="button" onclick={() => (showRetired = !showRetired)} class="text-[11px] text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer">
      {showRetired ? 'Ocultar' : 'Ver'} retirados ({retired.length})
    </button>
    {#if showRetired}
      <div class="space-y-1">
        {#each retired as inv (inv.id)}
          <div class="flex items-center justify-between gap-2 text-[11px] text-[var(--text-muted)]">
            <span class="truncate"><span class="line-through">{inv.title}</span> · {inv.condition}</span>
            <button type="button" disabled={busyId === inv.id} use:requires={'product_owner'} onclick={() => setStatus(inv, 'active')} class="shrink-0 underline cursor-pointer">Reactivar</button>
          </div>
        {/each}
      </div>
    {/if}
  {/if}
</section>
