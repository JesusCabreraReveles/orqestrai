<script lang="ts">
  import InvariantsPanel from '../InvariantsPanel.svelte';
  import type { Decision, MemoryItem } from '../../types';
  import { FileText, Plus, CheckCircle2, Shield, Search, Database, BookOpen, Layers, Sparkles, Filter, AlertCircle, Bookmark } from 'lucide-svelte';

  interface Props {
    decisions?: Decision[];
    projectId?: string;
    onNewDecision?: (data: {
      title: string;
      category: string;
      context: string;
      decision: string;
      consequences?: string;
    }) => void;
  }

  let { decisions = [], projectId = 'proj-orqestrai', onNewDecision }: Props = $props();

  let memoryItems = $state<MemoryItem[]>([]);
  let searchQuery = $state('');
  let selectedCategoryFilter = $state<'all' | 'normative' | 'episodic' | 'semantic'>('all');
  let isAdding = $state(false);
  let isSearchingFts = $state(false);

  // Form State
  let newTitle = $state('');
  let newCategory = $state<'normative' | 'episodic' | 'semantic'>('normative');
  let newRuleKey = $state('');
  let newSummaryL0 = $state('');
  let newContentL1 = $state('');
  let newEvidenceL2 = $state('');
  let newStoryId = $state('');

  $effect(() => {
    if (projectId) {
      loadMemories();
    }
  });

  async function loadMemories() {
    try {
      const url = selectedCategoryFilter === 'all'
        ? `/api/projects/${projectId}/memory`
        : `/api/projects/${projectId}/memory?category=${selectedCategoryFilter}`;
      const res = await fetch(url);
      if (res.ok) {
        memoryItems = await res.json();
      }
    } catch (e) {
      console.error('Error loading memory items:', e);
    }
  }

  async function handleFtsSearch() {
    if (!searchQuery.trim()) {
      await loadMemories();
      return;
    }

    isSearchingFts = true;
    try {
      const catParam = selectedCategoryFilter !== 'all' ? `&category=${selectedCategoryFilter}` : '';
      const res = await fetch(`/api/projects/${projectId}/memory/search?q=${encodeURIComponent(searchQuery.trim())}${catParam}`);
      if (res.ok) {
        const results: { item: MemoryItem; lexical_score: number }[] = await res.json();
        memoryItems = results.map(r => r.item);
      }
    } catch (e) {
      console.error('Error executing FTS search:', e);
    } finally {
      isSearchingFts = false;
    }
  }

  async function handleSubmit(e: Event) {
    e.preventDefault();
    if (!newTitle.trim() || !newSummaryL0.trim() || !newContentL1.trim()) return;

    try {
      const res = await fetch(`/api/projects/${projectId}/memory`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          category: newCategory,
          title: newTitle.trim(),
          summary_l0: newSummaryL0.trim(),
          content_l1: newContentL1.trim(),
          evidence_l2: newEvidenceL2.trim() || undefined,
          rule_key: newRuleKey.trim() || undefined,
          story_id: newStoryId.trim() || undefined,
        }),
      });

      if (res.ok) {
        const created: MemoryItem = await res.json();
        memoryItems = [created, ...memoryItems];
        if (onNewDecision) {
          onNewDecision({
            title: created.title,
            category: created.category === 'normative' ? 'adr' : (created.category === 'episodic' ? 'po_feedback' : 'ux_decision'),
            context: created.summary_l0,
            decision: created.content_l1,
            consequences: created.evidence_l2,
          });
        }
        newTitle = '';
        newRuleKey = '';
        newSummaryL0 = '';
        newContentL1 = '';
        newEvidenceL2 = '';
        newStoryId = '';
        isAdding = false;
      }
    } catch (e) {
      console.error('Error creating memory item:', e);
    }
  }

  function getCategoryBadge(category: string) {
    switch (category) {
      case 'normative':
        return {
          label: '🏛️ Normativa (ADR)',
          classes: 'bg-purple-500/15 text-purple-400 border-purple-500/30',
        };
      case 'episodic':
        return {
          label: '📌 Episódica (Feedback)',
          classes: 'bg-amber-500/15 text-amber-400 border-amber-500/30',
        };
      case 'semantic':
        return {
          label: '💡 Semántica (Lección)',
          classes: 'bg-cyan-500/15 text-cyan-400 border-cyan-500/30',
        };
      default:
        return {
          label: category,
          classes: 'bg-slate-500/15 text-slate-400 border-slate-500/30',
        };
    }
  }
</script>

<div class="flex-1 flex flex-col min-h-0 select-none overflow-y-auto pr-1 space-y-4">
  <!-- Header & Title -->
  <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)] flex-wrap gap-3">
    <div>
      <div class="flex items-center gap-2">
        <Database size={18} class="text-[var(--accent-cyan)]" />
        <h2 class="text-base font-bold text-[var(--text-primary)]">
          Memoria Arquitectónica & Base de Conocimiento L0/L1/L2
        </h2>
        <span class="text-[10px] font-mono px-2 py-0.5 rounded-full bg-cyan-500/10 text-cyan-400 border border-cyan-500/30 font-bold">
          SQLite FTS5 + BM25
        </span>
      </div>
      <p class="text-xs text-[var(--text-muted)] mt-0.5">
        Gobernanza de tres categorías: <strong>Normativa</strong> (ADRs vinculantes), <strong>Episódica</strong> (feedback situado por historia) y <strong>Semántica</strong> (lecciones reutilizables).
      </p>
    </div>

    <button
      onclick={() => (isAdding = !isAdding)}
      class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg btn-primary font-semibold text-xs cursor-pointer active:scale-98 shadow-xs"
    >
      <Plus size={14} />
      <span>Proponer Memoria / ADR</span>
    </button>
  </div>

  <!-- Invariantes del proyecto (gobernanza: el Architect propone, el PO activa) -->
  <InvariantsPanel {projectId} />

  <!-- Search and Categories Toolbar -->
  <div class="flex items-center justify-between gap-3 flex-wrap p-2.5 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
    <!-- Live FTS5 Search Box -->
    <div class="flex-1 min-w-[240px] relative">
      <Search size={14} class="absolute left-3 top-1/2 -translate-y-1/2 text-[var(--text-muted)]" />
      <input
        type="text"
        bind:value={searchQuery}
        oninput={handleFtsSearch}
        placeholder="Buscar con FTS5 BM25 (ej: 'sqlite wal', 'modal panel', 'rust tokio')..."
        class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg pl-9 pr-8 py-1.5 text-xs text-[var(--text-primary)] placeholder-[var(--text-muted)] focus:outline-none focus:border-[var(--accent-cyan)] transition-colors"
      />
      {#if isSearchingFts}
        <span class="absolute right-2.5 top-1/2 -translate-y-1/2 w-3.5 h-3.5 border-2 border-[var(--accent-cyan)] border-t-transparent rounded-full animate-spin"></span>
      {/if}
    </div>

    <!-- Category Filter Tabs -->
    <div class="flex items-center gap-1 bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg p-0.5 text-xs">
      <button
        onclick={() => { selectedCategoryFilter = 'all'; loadMemories(); }}
        class="px-2.5 py-1 rounded-md font-semibold transition-all cursor-pointer {selectedCategoryFilter === 'all'
          ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold shadow-xs'
          : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
      >
        Todas
      </button>
      <button
        onclick={() => { selectedCategoryFilter = 'normative'; loadMemories(); }}
        class="px-2.5 py-1 rounded-md font-semibold transition-all cursor-pointer {selectedCategoryFilter === 'normative'
          ? 'bg-purple-500/15 text-purple-400 font-bold border border-purple-500/30'
          : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
      >
        Normativa (ADRs)
      </button>
      <button
        onclick={() => { selectedCategoryFilter = 'episodic'; loadMemories(); }}
        class="px-2.5 py-1 rounded-md font-semibold transition-all cursor-pointer {selectedCategoryFilter === 'episodic'
          ? 'bg-amber-500/15 text-amber-400 font-bold border border-amber-500/30'
          : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
      >
        Episódica (Feedback)
      </button>
      <button
        onclick={() => { selectedCategoryFilter = 'semantic'; loadMemories(); }}
        class="px-2.5 py-1 rounded-md font-semibold transition-all cursor-pointer {selectedCategoryFilter === 'semantic'
          ? 'bg-cyan-500/15 text-cyan-400 font-bold border border-cyan-500/30'
          : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
      >
        Semántica (Lecciones)
      </button>
    </div>
  </div>

  <!-- Form: Propose Memory Item / ADR -->
  {#if isAdding}
    <div class="p-4 rounded-xl border border-[var(--border-bright)] bg-[var(--bg-card)] shadow-xl space-y-3.5 animate-in fade-in duration-150">
      <div class="flex items-center justify-between pb-2 border-b border-[var(--border-subtle)]">
        <div class="flex items-center gap-2">
          <Bookmark size={15} class="text-[var(--accent-cyan)]" />
          <h3 class="text-xs font-bold text-[var(--text-primary)] uppercase tracking-wider">
            Proponer Nueva Memoria Arquitectónica
          </h3>
        </div>
        <button
          type="button"
          onclick={() => (isAdding = false)}
          class="text-xs text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
        >
          Cancelar
        </button>
      </div>

      <form onsubmit={handleSubmit} class="space-y-3">
        <div class="grid grid-cols-1 md:grid-cols-4 gap-3">
          <div class="md:col-span-2">
            <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Título de la Memoria / Decisión</label>
            <input
              type="text"
              bind:value={newTitle}
              placeholder="ej: Adopción de Leases en Memoria Tokio para el Orquestador"
              required
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
            />
          </div>

          <div>
            <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Categoría</label>
            <select
              bind:value={newCategory}
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] cursor-pointer"
            >
              <option value="normative">🏛️ Normativa (ADR Vinculante)</option>
              <option value="episodic">📌 Episódica (Feedback Situado)</option>
              <option value="semantic">💡 Semántica (Lección Orientativa)</option>
            </select>
          </div>

          <div>
            <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Rule Key (opcional)</label>
            <input
              type="text"
              bind:value={newRuleKey}
              placeholder="ej: RULE-ARCH-LEASES"
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] font-mono"
            />
          </div>
        </div>

        {#if newCategory === 'episodic'}
          <div class="p-2.5 rounded-lg bg-amber-500/10 border border-amber-500/20 text-[11px] text-amber-300 flex items-center gap-2">
            <AlertCircle size={14} class="flex-shrink-0" />
            <span>
              <strong>Regla del Modal (Aprendizaje Selectivo):</strong> Esta memoria episódica solo aplicará al scope de la historia específica indicada, evitando que un feedback puntual contamine o restrinja componentes globales.
            </span>
          </div>
          <div>
            <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Story ID Asociada (para aislar el alcance)</label>
            <input
              type="text"
              bind:value={newStoryId}
              placeholder="ej: OAI-18"
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] font-mono"
            />
          </div>
        {/if}

        <div>
          <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">
            Resumen L0 (Instrucción Obligatoria / Contexto Conciso)
          </label>
          <textarea
            bind:value={newSummaryL0}
            rows="2"
            placeholder="Instrucción nuclear que debe inyectarse obligatoriamente al agente en L0..."
            required
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] resize-none"
          ></textarea>
        </div>

        <div>
          <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">
            Contenido L1 (Extracto de Justificación / Especificación Técnica)
          </label>
          <textarea
            bind:value={newContentL1}
            rows="2"
            placeholder="Detalles de diseño, resolución técnica aplicada y consideraciones de implementación..."
            required
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] resize-none"
          ></textarea>
        </div>

        <div>
          <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">
            Evidencia L2 (Citas, Diffs, ADR en Markdown o Enlaces)
          </label>
          <textarea
            bind:value={newEvidenceL2}
            rows="2"
            placeholder="Evidencia completa bajo demanda: citas de código, diffs o referencias..."
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] resize-none font-mono text-[11px]"
          ></textarea>
        </div>

        <div class="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
          <button
            type="button"
            onclick={() => (isAdding = false)}
            class="px-3.5 py-1.5 rounded-lg text-xs font-semibold text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            Cancelar
          </button>
          <button
            type="submit"
            class="px-4 py-1.5 rounded-lg btn-primary font-semibold text-xs cursor-pointer shadow-xs"
          >
            Aprobar y Registrar Memoria
          </button>
        </div>
      </form>
    </div>
  {/if}

  <!-- Memory Items List -->
  <div class="space-y-3">
    {#each memoryItems as item}
      {@const badge = getCategoryBadge(item.category)}
      <div class="p-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] hover:border-[var(--border-bright)] transition-colors shadow-xs">
        <div class="flex items-center justify-between mb-2 flex-wrap gap-2">
          <div class="flex items-center gap-2">
            <span class="text-xs font-mono font-bold text-[var(--card-id-color)] bg-[var(--accent-cyan-bg)] px-2 py-0.5 rounded border border-[var(--border-subtle)]">
              {item.family_id} (v{item.version})
            </span>
            <span class="text-[10px] font-bold uppercase tracking-wider px-2 py-0.5 rounded-full border {badge.classes}">
              {badge.label}
            </span>
            {#if item.rule_key}
              <span class="text-[10px] font-mono font-bold text-purple-400 bg-purple-500/10 px-2 py-0.5 rounded border border-purple-500/20">
                {item.rule_key}
              </span>
            {/if}
            <span class="text-sm font-bold text-[var(--text-primary)]">{item.title}</span>
          </div>

          <div class="flex items-center gap-2">
            {#if item.story_id}
              <span class="text-[10px] font-mono text-[var(--text-muted)] bg-[var(--bg-subtle)] px-2 py-0.5 rounded border border-[var(--border-subtle)]">
                Scope: {item.story_id}
              </span>
            {/if}
            <span class="text-[10px] font-bold text-emerald-400 bg-emerald-500/15 border border-emerald-500/30 px-2 py-0.5 rounded-full flex items-center gap-1">
              <CheckCircle2 size={10} /> {item.status.toUpperCase()}
            </span>
          </div>
        </div>

        <!-- Levels L0 / L1 / L2 Grid -->
        <div class="grid grid-cols-1 md:grid-cols-2 gap-3 text-xs mt-3 pt-3 border-t border-[var(--border-subtle)]">
          <div>
            <div class="flex items-center gap-1.5 text-[10px] font-bold uppercase text-[var(--text-muted)] tracking-wider mb-1">
              <span class="px-1.5 py-0.2 rounded bg-cyan-500/10 text-cyan-400 font-mono">L0</span>
              <span>Instrucción Obligatoria / Resumen</span>
            </div>
            <p class="text-[var(--text-secondary)] leading-relaxed">{item.summary_l0}</p>
          </div>

          <div>
            <div class="flex items-center gap-1.5 text-[10px] font-bold uppercase text-[var(--text-muted)] tracking-wider mb-1">
              <span class="px-1.5 py-0.2 rounded bg-purple-500/10 text-purple-400 font-mono">L1</span>
              <span>Extracto de Decisión & Justificación</span>
            </div>
            <p class="text-[var(--text-primary)] font-medium leading-relaxed">{item.content_l1}</p>
          </div>
        </div>

        {#if item.evidence_l2}
          <div class="mt-2.5 pt-2 border-t border-[var(--border-subtle)] text-[11px]">
            <div class="flex items-center gap-1.5 text-[10px] font-bold uppercase text-[var(--text-muted)] tracking-wider mb-1">
              <span class="px-1.5 py-0.2 rounded bg-amber-500/10 text-amber-400 font-mono">L2</span>
              <span>Evidencia / Referencias Bajo Demanda</span>
            </div>
            <pre class="bg-[var(--bg-subtle)] p-2 rounded-lg text-[10px] text-[var(--text-secondary)] font-mono overflow-x-auto whitespace-pre-wrap">{item.evidence_l2}</pre>
          </div>
        {/if}
      </div>
    {/each}

    {#if memoryItems.length === 0}
      <div class="p-8 text-center text-xs text-[var(--text-muted)] border border-dashed border-[var(--border-subtle)] rounded-xl space-y-2">
        <Database size={24} class="mx-auto text-[var(--text-muted)] opacity-50" />
        <p>No se encontraron memorias arquitectónicas bajo los criterios actuales.</p>
      </div>
    {/if}
  </div>
</div>
