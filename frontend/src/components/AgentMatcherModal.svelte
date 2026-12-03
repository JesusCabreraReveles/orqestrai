<script lang="ts">
  import type { MatchCandidate, MatchResponse } from '../types';
  import {
    X,
    Sparkles,
    Target,
    Shield,
    CheckCircle2,
    DollarSign,
    Layers,
    Filter,
    Bot,
    UserCheck,
    Cpu,
    ArrowRight
  } from 'lucide-svelte';

  interface Props {
    isOpen: boolean;
    initialDescription?: string;
    initialTags?: string[];
    projectId?: string;
    onClose: () => void;
    onSelectAgent: (agentId: string, agentName: string) => void;
  }

  let {
    isOpen,
    initialDescription = '',
    initialTags = [],
    projectId,
    onClose,
    onSelectAgent
  }: Props = $props();

  // Search parameters
  let taskDescription = $state('');
  let requiredCapabilities = $state<string[]>([]);
  let optionalCapabilities = $state<string[]>([]);
  let targetRole = $state<string>('');
  let maxCost = $state<number | null>(null);
  let excludedProviders = $state<string[]>([]);

  // Input helpers
  let newReqCapInput = $state('');

  // Execution state
  let isSearching = $state(false);
  let searchError = $state<string | null>(null);
  let matchResult = $state<MatchResponse | null>(null);

  // Sync initial state on modal open
  $effect(() => {
    if (isOpen) {
      taskDescription = initialDescription;
      requiredCapabilities = [...initialTags.map(t => t.toLowerCase().replace(/\s+/g, '_'))];
      optionalCapabilities = [];
      targetRole = '';
      maxCost = null;
      excludedProviders = [];
      matchResult = null;
      searchError = null;

      // Automatically run matching on open if description exists
      if (taskDescription.trim().length > 3) {
        runMatcher();
      }
    }
  });

  function addRequiredCapability() {
    const trimmed = newReqCapInput.trim().toLowerCase().replace(/\s+/g, '_');
    if (trimmed && !requiredCapabilities.includes(trimmed)) {
      requiredCapabilities = [...requiredCapabilities, trimmed];
      newReqCapInput = '';
    }
  }

  function removeRequiredCapability(cap: string) {
    requiredCapabilities = requiredCapabilities.filter(c => c !== cap);
  }

  function toggleExcludedProvider(provider: string) {
    if (excludedProviders.includes(provider)) {
      excludedProviders = excludedProviders.filter(p => p !== provider);
    } else {
      excludedProviders = [...excludedProviders, provider];
    }
  }

  async function runMatcher() {
    if (!taskDescription.trim()) {
      searchError = 'Ingresa una descripción de la tarea para calcular afinidad.';
      return;
    }

    isSearching = true;
    searchError = null;

    try {
      const payload = {
        task_description: taskDescription,
        required_capabilities: requiredCapabilities,
        optional_capabilities: optionalCapabilities,
        target_role: targetRole.trim() ? targetRole.trim() : undefined,
        max_cost_usd_per_1k_tokens: maxCost !== null && maxCost > 0 ? maxCost : undefined,
        excluded_providers: excludedProviders,
        project_id: projectId
      };

      const res = await fetch('/api/agents/match', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload)
      });

      if (!res.ok) {
        const err = await res.json().catch(() => ({ error: 'Error al ejecutar el recomendador' }));
        searchError = err.error || 'Error al consultar el Capability Matcher';
        return;
      }

      matchResult = await res.json();
    } catch (e: any) {
      searchError = `Error de conexión: ${e.message}`;
    } finally {
      isSearching = false;
    }
  }

  function handleAssign(candidate: MatchCandidate) {
    onSelectAgent(candidate.agent_id, candidate.name);
    onClose();
  }
</script>

{#if isOpen}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-5 bg-black/80 backdrop-blur-xs select-none">
    <div class="bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-2xl w-full max-w-4xl max-h-[90vh] flex flex-col shadow-2xl overflow-hidden animate-in fade-in zoom-in-95 duration-150">
      
      <!-- Modal Header -->
      <div class="p-4 border-b border-[var(--border-subtle)] flex items-center justify-between gap-3 bg-[var(--bg-subtle)]/50">
        <div class="flex items-center gap-2.5">
          <div class="w-9 h-9 rounded-xl bg-[var(--accent-cyan-bg)] text-[var(--accent-cyan)] border border-[var(--accent-cyan)]/30 flex items-center justify-center flex-shrink-0 shadow-xs">
            <Target size={20} />
          </div>
          <div>
            <h3 class="text-sm font-bold text-[var(--text-primary)] flex items-center gap-2">
              <span>Capability Matcher: Recomendador de Especialistas</span>
              <span class="text-[10px] font-mono px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-400 border border-emerald-500/30">
                Fase 1 + Fase 2
              </span>
            </h3>
            <p class="text-xs text-[var(--text-muted)]">
              Filtros deterministas de seguridad y ranking ponderado explicable (sin LLM por defecto).
            </p>
          </div>
        </div>

        <button
          type="button"
          onclick={onClose}
          class="p-1.5 rounded-lg hover:bg-[var(--bg-subtle)] text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
        >
          <X size={18} />
        </button>
      </div>

      <!-- Modal Body -->
      <div class="p-4 overflow-y-auto flex-1 space-y-4">
        
        <!-- Search Criteria Form -->
        <div class="p-3.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/30 space-y-3">
          <div>
            <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">
              Descripción de la Tarea / Historia
            </label>
            <div class="flex gap-2">
              <input
                type="text"
                bind:value={taskDescription}
                placeholder="Ej. Implementar endpoint de matching con tests unitarios y alta concurrencia"
                class="flex-1 px-3 py-1.5 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
              />
              <button
                type="button"
                onclick={runMatcher}
                disabled={isSearching}
                class="px-4 py-1.5 rounded-lg btn-primary font-bold text-xs flex items-center gap-1.5 cursor-pointer shadow-xs whitespace-nowrap"
              >
                <Sparkles size={13} class={isSearching ? 'animate-spin' : ''} />
                <span>{isSearching ? 'Evaluando...' : 'Recomendar'}</span>
              </button>
            </div>
          </div>

          <!-- Advanced Filters Row -->
          <div class="grid grid-cols-1 sm:grid-cols-3 gap-3 pt-1">
            <div>
              <label class="block text-[11px] font-semibold text-[var(--text-muted)] mb-1">
                Rol Objetivo (opcional)
              </label>
              <input
                type="text"
                bind:value={targetRole}
                placeholder="Ej. Backend Architect, QA"
                class="w-full px-2.5 py-1.5 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] text-xs text-[var(--text-primary)]"
              />
            </div>

            <div>
              <label class="block text-[11px] font-semibold text-[var(--text-muted)] mb-1">
                Costo Máximo ($ / 1k tokens)
              </label>
              <input
                type="number"
                step="0.001"
                bind:value={maxCost}
                placeholder="Ej. 0.005"
                class="w-full px-2.5 py-1.5 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] text-xs text-[var(--text-primary)]"
              />
            </div>

            <div>
              <label class="block text-[11px] font-semibold text-[var(--text-muted)] mb-1">
                Excluir Proveedores
              </label>
              <div class="flex items-center gap-1.5 flex-wrap">
                {#each ['google', 'anthropic', 'openai', 'local'] as prov}
                  <button
                    type="button"
                    onclick={() => toggleExcludedProvider(prov)}
                    class="px-2 py-0.5 rounded text-[10px] font-mono cursor-pointer border transition-colors {excludedProviders.includes(prov)
                      ? 'bg-rose-500/15 text-rose-400 border-rose-500/30 line-through'
                      : 'bg-[var(--bg-card)] text-[var(--text-secondary)] border-[var(--border-subtle)]'}"
                  >
                    {prov}
                  </button>
                {/each}
              </div>
            </div>
          </div>

          <!-- Required Capabilities Chips -->
          <div>
            <label class="block text-[11px] font-semibold text-[var(--text-muted)] mb-1">
              Capacidades Obligatorias (Filtro Duro de Fase 1)
            </label>
            <div class="flex items-center gap-2 flex-wrap mb-1.5">
              {#each requiredCapabilities as cap}
                <span class="inline-flex items-center gap-1 px-2 py-0.5 rounded text-[11px] font-mono bg-cyan-500/15 text-cyan-400 border border-cyan-500/30">
                  <span>{cap}</span>
                  <button
                    type="button"
                    onclick={() => removeRequiredCapability(cap)}
                    class="hover:text-rose-400 cursor-pointer ml-1"
                  >
                    ×
                  </button>
                </span>
              {/each}
            </div>
            <div class="flex gap-2">
              <input
                type="text"
                bind:value={newReqCapInput}
                onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); addRequiredCapability(); } }}
                placeholder="Añadir capacidad obligatoria (ej. rust, sql, svelte)..."
                class="flex-1 px-2.5 py-1 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] text-xs text-[var(--text-primary)]"
              />
              <button
                type="button"
                onclick={addRequiredCapability}
                class="px-2.5 py-1 rounded-lg bg-[var(--bg-subtle)] text-xs font-semibold text-[var(--text-secondary)] border border-[var(--border-subtle)] cursor-pointer"
              >
                + Añadir
              </button>
            </div>
          </div>
        </div>

        <!-- Feedback & Errors -->
        {#if searchError}
          <div class="p-3 rounded-xl bg-rose-500/10 border border-rose-500/30 text-rose-400 text-xs">
            {searchError}
          </div>
        {/if}

        <!-- Match Results Section -->
        {#if matchResult}
          <div class="space-y-3">
            
            <!-- Summary Banner -->
            <div class="p-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/40 flex items-center justify-between gap-3 flex-wrap text-xs">
              <div class="flex items-center gap-2">
                <CheckCircle2 size={16} class="text-emerald-400" />
                <span class="font-bold text-[var(--text-primary)]">
                  {matchResult.qualifying_candidates_count} de {matchResult.total_candidates_evaluated} candidatos superaron los filtros duros
                </span>
              </div>

              <!-- Filter Discard Stats -->
              <div class="flex items-center gap-1.5 flex-wrap text-[11px] text-[var(--text-muted)]">
                {#if matchResult.filter_summary.rejected_missing_capabilities > 0}
                  <span class="px-1.5 py-0.5 rounded bg-rose-500/10 text-rose-400 border border-rose-500/20">
                    {matchResult.filter_summary.rejected_missing_capabilities} sin competencias requeridas
                  </span>
                {/if}
                {#if matchResult.filter_summary.rejected_cost_limit > 0}
                  <span class="px-1.5 py-0.5 rounded bg-amber-500/10 text-amber-400 border border-amber-500/20">
                    {matchResult.filter_summary.rejected_cost_limit} excedió costo
                  </span>
                {/if}
                {#if matchResult.filter_summary.rejected_excluded_provider > 0}
                  <span class="px-1.5 py-0.5 rounded bg-slate-500/10 text-slate-400 border border-slate-500/20">
                    {matchResult.filter_summary.rejected_excluded_provider} proveedor excluido
                  </span>
                {/if}
              </div>
            </div>

            <!-- Candidate Cards List -->
            <div class="space-y-2.5">
              {#each matchResult.candidates as cand}
                <div class="p-3.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] hover:border-[var(--border-bright)] transition-all flex items-start justify-between gap-3 flex-wrap">
                  
                  <div class="flex items-start gap-3 flex-1 min-w-[280px]">
                    <!-- Score Badge -->
                    <div class="w-12 h-12 rounded-xl flex flex-col items-center justify-center flex-shrink-0 border {cand.score >= 80 ? 'bg-emerald-500/15 text-emerald-400 border-emerald-500/30' : cand.score >= 60 ? 'bg-amber-500/15 text-amber-400 border-amber-500/30' : 'bg-rose-500/15 text-rose-400 border-rose-500/30'}">
                      <span class="text-sm font-bold leading-none">{cand.score}</span>
                      <span class="text-[8px] opacity-80 uppercase tracking-tighter mt-0.5">Score</span>
                    </div>

                    <!-- Candidate Details -->
                    <div class="space-y-1.5 flex-1">
                      <div class="flex items-center gap-2 flex-wrap">
                        <span class="text-xs font-bold text-[var(--text-primary)]">{cand.name}</span>
                        <span class="text-[10px] font-mono px-1.5 py-0.2 rounded border bg-emerald-500/10 text-emerald-400 border-emerald-500/30">
                          v{cand.version}
                        </span>
                        <span class="text-[11px] text-[var(--text-muted)]">• {cand.role}</span>
                        <span class="text-[10px] font-mono text-[var(--card-id-color)]">• {cand.provider}/{cand.model_name}</span>
                      </div>

                      <!-- Sub-scores breakdown -->
                      <div class="flex items-center gap-3 text-[10px] text-[var(--text-muted)] font-mono flex-wrap">
                        <span>Skills: {cand.skill_match_score}%</span>
                        <span>•</span>
                        <span>Rol: {cand.role_fit_score}%</span>
                        <span>•</span>
                        <span>Costo: {cand.cost_fit_score}%</span>
                        <span>•</span>
                        <span>Confiabilidad: {cand.reliability_score}%</span>
                      </div>

                      <!-- Matched Capabilities -->
                      {#if cand.matched_capabilities.length > 0}
                        <div class="flex items-center gap-1.5 flex-wrap pt-0.5">
                          {#each cand.matched_capabilities as cap}
                            <span class="text-[10px] font-mono px-2 py-0.5 rounded bg-cyan-500/10 text-cyan-400 border border-cyan-500/20">
                              ✓ {cap}
                            </span>
                          {/each}
                        </div>
                      {/if}

                      <!-- Explanations List -->
                      <div class="pt-1 space-y-0.5">
                        {#each cand.explanations as exp}
                          <div class="text-[11px] text-[var(--text-secondary)] flex items-center gap-1.5">
                            <span class="text-emerald-400 text-xs">›</span>
                            <span>{exp}</span>
                          </div>
                        {/each}
                      </div>
                    </div>
                  </div>

                  <!-- Action Button -->
                  <div class="flex items-center self-center sm:self-start pt-1">
                    <button
                      type="button"
                      onclick={() => handleAssign(cand)}
                      class="px-3.5 py-1.5 rounded-lg btn-primary font-bold text-xs flex items-center gap-1.5 cursor-pointer shadow-xs hover:scale-102 transition-transform whitespace-nowrap"
                    >
                      <UserCheck size={13} />
                      <span>Asignar a Historia</span>
                    </button>
                  </div>
                </div>
              {/each}

              {#if matchResult.candidates.length === 0}
                <div class="p-8 text-center text-xs text-[var(--text-muted)] border border-dashed border-[var(--border-subtle)] rounded-xl space-y-1.5">
                  <p class="font-semibold text-[var(--text-secondary)]">No se encontraron especialistas que superen todos los filtros obligatorios.</p>
                  <p class="text-[11px]">Prueba relajando las capacidades obligatorias, el rol o el límite de costo.</p>
                </div>
              {/if}
            </div>

          </div>
        {/if}

      </div>

    </div>
  </div>
{/if}
