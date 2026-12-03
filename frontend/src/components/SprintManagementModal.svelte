<script lang="ts">
  import { requires } from '../auth.svelte';
  import type { Sprint } from '../types';
  import { X, CheckCircle2, Play, Calendar, Zap, Layers, Plus, History, AlertCircle, ArrowRight, Pencil, Save, Check } from 'lucide-svelte';
  import ConfirmModal from './ConfirmModal.svelte';

  interface Props {
    projectId: string;
    currentSprint?: Sprint;
    isOpen: boolean;
    onClose: () => void;
    onSprintUpdated: (newActiveSprint: Sprint) => void;
  }

  let {
    projectId,
    currentSprint,
    isOpen,
    onClose,
    onSprintUpdated,
  }: Props = $props();

  let activeTab: 'active' | 'create' | 'history' = $state('active');
  let allSprints = $state<Sprint[]>([]);
  let isLoading = $state(false);
  let displayedSprint = $state<Sprint | undefined>(currentSprint);

  function formatTokens(tokens: number): string {
    if (!tokens || tokens === 0) return '0';
    if (tokens >= 1_000_000) {
      const val = tokens / 1_000_000;
      return val % 1 === 0 ? `${val}M` : `${val.toFixed(2).replace(/\.?0+$/, '')}M`;
    }
    if (tokens >= 1_000) {
      const val = tokens / 1_000;
      return val % 1 === 0 ? `${val}k` : `${val.toFixed(1).replace(/\.?0+$/, '')}k`;
    }
    return tokens.toLocaleString();
  }

  $effect(() => {
    if (currentSprint) {
      displayedSprint = currentSprint;
    }
  });

  // Form state for creating a new sprint
  let newName = $state('');
  let newGoal = $state('');
  let newCapacity = $state(30);
  let newTokensBudget = $state(250000);
  let activateImmediately = $state(true);

  // Close confirmation state
  let isClosing = $state(false);
  let showConfirmClose = $state(false);
  let closeMessage = $state<string | null>(null);

  // Edit sprint state
  let isEditing = $state(false);
  let editSprintId = $state<string | null>(null);
  let editName = $state('');
  let editGoal = $state('');
  let editCapacity = $state(30);
  let editTokensBudget = $state(250000);
  let isSavingEdit = $state(false);
  let editSuccessMessage = $state<string | null>(null);

  $effect(() => {
    if (isOpen && projectId) {
      loadAllSprints();
      activeTab = 'active';
      closeMessage = null;
      showConfirmClose = false;
      isEditing = false;
      editSuccessMessage = null;
    }
  });

  async function loadAllSprints() {
    isLoading = true;
    try {
      const res = await fetch(`/api/projects/${projectId}/sprints`);
      if (res.ok) {
        allSprints = await res.json();
        // Priority 1: an active sprint
        const activeOne = allSprints.find(s => s.status === 'active');
        if (activeOne) {
          displayedSprint = activeOne;
        } else if (displayedSprint) {
          const fresh = allSprints.find(s => s.id === displayedSprint.id);
          if (fresh) {
            displayedSprint = fresh;
          } else if (allSprints.length > 0) {
            displayedSprint = allSprints[0];
          }
        } else if (allSprints.length > 0) {
          displayedSprint = allSprints[0];
        }
      }
    } catch (e) {
      console.error('Error loading sprints:', e);
    } finally {
      isLoading = false;
    }
  }

  function startEditingActiveSprint() {
    if (!displayedSprint) return;
    editSprintId = displayedSprint.id;
    editName = displayedSprint.name;
    editGoal = displayedSprint.goal || '';
    editCapacity = displayedSprint.capacity_sp;
    editTokensBudget = displayedSprint.max_tokens_budget;
    isEditing = true;
    editSuccessMessage = null;
    closeMessage = null;
  }

  function startEditingSprint(sp: Sprint) {
    editSprintId = sp.id;
    editName = sp.name;
    editGoal = sp.goal || '';
    editCapacity = sp.capacity_sp;
    editTokensBudget = sp.max_tokens_budget;
    isEditing = true;
    displayedSprint = sp;
    activeTab = 'active';
    editSuccessMessage = null;
    closeMessage = null;
  }

  async function handleSaveEditSprint(e: Event) {
    e.preventDefault();
    if (!editSprintId || !editName.trim()) return;

    isSavingEdit = true;
    editSuccessMessage = null;
    try {
      const res = await fetch(`/api/sprints/${editSprintId}`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          name: editName.trim(),
          goal: editGoal.trim() || undefined,
          capacity_sp: editCapacity,
          max_tokens_budget: editTokensBudget,
        }),
      });

      if (res.ok) {
        const updated: Sprint = await res.json();
        displayedSprint = updated;
        await loadAllSprints();
        onSprintUpdated(updated);
        isEditing = false;
        editSuccessMessage = `¡Sprint "${updated.name}" actualizado correctamente!`;
      }
    } catch (e) {
      console.error('Error updating sprint:', e);
    } finally {
      isSavingEdit = false;
    }
  }

  function requestCloseCurrentSprint() {
    if (!displayedSprint || displayedSprint.status !== 'active') return;
    showConfirmClose = true;
  }

  async function executeCloseSprint() {
    if (!displayedSprint || displayedSprint.status !== 'active') return;

    isClosing = true;
    closeMessage = null;
    try {
      const res = await fetch(`/api/sprints/${displayedSprint.id}/close`, {
        method: 'POST',
      });
      if (res.ok) {
        const closed: Sprint = await res.json();
        displayedSprint = closed;
        closeMessage = `¡Sprint "${closed.name}" cerrado con éxito! Velocidad registrada: ${closed.velocity_sp} SP.`;
        await loadAllSprints();
        onSprintUpdated(closed);
        // CRITICAL: We STAY on the active tab and NEVER redirect to 'create'!
      }
    } catch (e) {
      console.error('Error closing sprint:', e);
      closeMessage = 'Error al cerrar el sprint.';
    } finally {
      isClosing = false;
    }
  }

  async function handleCreateSprint(e: Event) {
    e.preventDefault();
    if (!newName.trim()) return;

    try {
      const res = await fetch(`/api/projects/${projectId}/sprints`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          name: newName.trim(),
          goal: newGoal.trim() || undefined,
          capacity_sp: newCapacity,
          max_tokens_budget: newTokensBudget,
          activate: activateImmediately,
        }),
      });

      if (res.ok) {
        const created: Sprint = await res.json();
        await loadAllSprints();
        displayedSprint = created;
        if (activateImmediately) {
          onSprintUpdated(created);
          onClose();
        } else {
          activeTab = 'history';
        }
      }
    } catch (e) {
      console.error('Error creating sprint:', e);
    }
  }

  async function handleActivateSprint(sprintId: string) {
    try {
      const res = await fetch(`/api/projects/${projectId}/sprints/${sprintId}/activate`, {
        method: 'POST',
      });
      if (res.ok) {
        const activated: Sprint = await res.json();
        displayedSprint = activated;
        onSprintUpdated(activated);
        await loadAllSprints();
        activeTab = 'active';
      }
    } catch (e) {
      console.error('Error activating sprint:', e);
    }
  }
</script>

{#if isOpen}
  <div class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4 select-none">
    <div class="w-full max-w-xl rounded-2xl bg-[var(--bg-card)] border border-[var(--border-bright)] shadow-2xl p-6 relative max-h-[90vh] flex flex-col">
      <!-- Close button -->
      <button
        onclick={onClose}
        class="absolute top-4 right-4 text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
      >
        <X size={18} />
      </button>

      <!-- Header & Title -->
      <div class="mb-4 pr-6">
        <h3 class="text-base font-bold text-[var(--text-primary)] flex items-center gap-2">
          <Calendar size={18} class="text-[var(--accent-cyan)]" />
          <span>Gestión del Ciclo de Sprints</span>
        </h3>
        <p class="text-xs text-[var(--text-muted)] mt-0.5">
          Planifica, consulta métricas históricas y cierra sprints con cálculo de velocidad real.
        </p>
      </div>

      <!-- Navigation Tabs -->
      <div class="flex items-center gap-1.5 p-1 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] mb-4">
        <button
          onclick={() => (activeTab = 'active')}
          class="flex-1 flex items-center justify-center gap-1.5 py-1.5 rounded-lg text-xs font-semibold transition-all cursor-pointer {activeTab === 'active'
            ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold shadow-xs'
            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
        >
          <Zap size={13} />
          <span>
            {displayedSprint?.status === 'active' ? 'Sprint Activo' : (displayedSprint?.status === 'completed' ? 'Sprint Concluido' : 'Sprint Actual')}
          </span>
        </button>

        <button
          onclick={() => {
            newName = `Sprint ${allSprints.length + 1}: `;
            activeTab = 'create';
          }}
          class="flex-1 flex items-center justify-center gap-1.5 py-1.5 rounded-lg text-xs font-semibold transition-all cursor-pointer {activeTab === 'create'
            ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold shadow-xs'
            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
        >
          <Plus size={13} />
          <span>Crear Sprint</span>
        </button>

        <button
          onclick={() => (activeTab = 'history')}
          class="flex-1 flex items-center justify-center gap-1.5 py-1.5 rounded-lg text-xs font-semibold transition-all cursor-pointer {activeTab === 'history'
            ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold shadow-xs'
            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
        >
          <History size={13} />
          <span>Historial ({allSprints.length})</span>
        </button>
      </div>

      <!-- Tab Content Area -->
      <div class="flex-1 overflow-y-auto pr-1">
        <!-- 1. SPRINT ACTIVO / DETALLES -->
        {#if activeTab === 'active'}
          {#if isEditing && displayedSprint}
            <!-- Formulario de Edición de Sprint -->
            use:requires={'product_owner'} <form onsubmit={handleSaveEditSprint} class="space-y-3.5 p-4 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-bright)] animate-in fade-in duration-150">
              <div class="flex items-center justify-between mb-1 pb-2 border-b border-[var(--border-subtle)]">
                <div class="flex items-center gap-1.5">
                  <Pencil size={14} class="text-[var(--accent-cyan)]" />
                  <span class="text-xs font-bold text-[var(--text-primary)]">Editar Datos del Sprint:</span>
                  <span class="text-xs font-mono font-bold text-[var(--accent-cyan)]">{editSprintId}</span>
                </div>
                <button
                  type="button"
                  onclick={() => (isEditing = false)}
                  class="text-xs text-[var(--text-muted)] hover:text-[var(--text-primary)] px-2 py-0.5 rounded cursor-pointer"
                >
                  Cancelar
                </button>
              </div>

              <div>
                <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Nombre del Sprint</label>
                <input
                  type="text"
                  bind:value={editName}
                  placeholder="Ej: Sprint 2: Agile Planning & Runner..."
                  required
                  class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
                />
              </div>

              <div>
                <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Objetivo del Sprint (Goal)</label>
                <textarea
                  bind:value={editGoal}
                  rows={3}
                  placeholder="Describe los objetivos y valor que entregará este sprint..."
                  class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] resize-none"
                ></textarea>
              </div>

              <div class="grid grid-cols-2 gap-3">
                <div>
                  <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Capacidad Planificada (SP)</label>
                  <input
                    type="number"
                    bind:value={editCapacity}
                    min="1"
                    max="100"
                    class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-3 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
                  />
                </div>

                <div>
                  <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Presupuesto de Tokens</label>
                  <input
                    type="number"
                    bind:value={editTokensBudget}
                    step="500000"
                    min="500000"
                    class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-3 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
                  />
                </div>
              </div>

              <div class="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
                <button
                  type="button"
                  onclick={() => (isEditing = false)}
                  class="px-3.5 py-1.5 rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] text-xs font-semibold text-[var(--text-secondary)] transition-colors cursor-pointer"
                >
                  Cancelar
                </button>
                <button
                  type="submit"
                  disabled={isSavingEdit}
                  class="px-4 py-1.5 rounded-lg btn-primary font-semibold text-xs cursor-pointer shadow-xs flex items-center gap-1.5 disabled:opacity-50"
                >
                  <Save size={13} />
                  <span>{isSavingEdit ? 'Guardando...' : 'Guardar Cambios'}</span>
                </button>
              </div>
            </form>
          {:else if displayedSprint}
            <!-- Vista de Detalles y Métricas del Sprint Activo / Concluido -->
            <div class="space-y-4">
              {#if editSuccessMessage}
                <div class="p-3 rounded-xl bg-emerald-500/10 border border-emerald-500/30 text-emerald-400 text-xs flex items-center gap-2">
                  <CheckCircle2 size={16} class="flex-shrink-0" />
                  <span>{editSuccessMessage}</span>
                </div>
              {/if}

              {#if closeMessage}
                <div class="p-3.5 rounded-xl bg-emerald-500/10 border border-emerald-500/30 text-emerald-400 text-xs flex items-start gap-2.5">
                  <CheckCircle2 size={18} class="flex-shrink-0 mt-0.5" />
                  <div>
                    <div class="font-bold text-sm text-emerald-300">Sprint Cerrado con Éxito</div>
                    <div class="text-xs text-emerald-400/90 mt-0.5">{closeMessage}</div>
                  </div>
                </div>
              {/if}

              <!-- Sprint Main Info Card -->
              <div class="p-4 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
                <div class="flex items-center justify-between mb-2">
                  <span class="text-xs font-bold text-[var(--accent-cyan)] font-mono">{displayedSprint.id}</span>
                  <div class="flex items-center gap-2">
                    <span class="text-[10px] font-bold uppercase tracking-wider px-2 py-0.5 rounded-full border flex items-center gap-1.5 {
                      displayedSprint.status === 'active'
                        ? 'bg-emerald-500/15 text-emerald-400 border-emerald-500/30'
                        : displayedSprint.status === 'completed'
                        ? 'bg-blue-500/15 text-blue-400 border-blue-500/30'
                        : 'bg-amber-500/15 text-amber-400 border-amber-500/30'
                    }">
                      {#if displayedSprint.status === 'active'}
                        <span class="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
                      {:else if displayedSprint.status === 'completed'}
                        <Check size={11} class="text-blue-400" />
                      {/if}
                      <span>{displayedSprint.status}</span>
                    </span>
                    <button
                      type="button"
                      onclick={startEditingActiveSprint}
                      class="px-2.5 py-1 rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] text-xs font-semibold text-[var(--text-primary)] flex items-center gap-1 cursor-pointer transition-colors shadow-xs"
                      title="Editar nombre, objetivo y capacidad del sprint"
                    >
                      <Pencil size={11} class="text-[var(--accent-cyan)]" />
                      <span>Editar</span>
                    </button>
                  </div>
                </div>
                <h4 class="text-base font-bold text-[var(--text-primary)] mb-1">{displayedSprint.name}</h4>
                <p class="text-xs text-[var(--text-secondary)] leading-relaxed">
                  {displayedSprint.goal || 'Sin objetivo explícito definido.'}
                </p>
              </div>

              <!-- Metrics grid -->
              <div class="grid grid-cols-3 gap-2.5 text-xs">
                <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
                  <div class="text-[10px] text-[var(--text-muted)]">Capacidad Planificada</div>
                  <div class="text-base font-bold text-[var(--text-primary)] mt-0.5">{displayedSprint.capacity_sp} SP</div>
                </div>
                <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
                  <div class="text-[10px] text-[var(--text-muted)]">Presupuesto Tokens</div>
                  <div class="text-base font-bold text-[var(--card-id-color)] mt-0.5">{formatTokens(displayedSprint.max_tokens_budget)}</div>
                </div>
                <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
                  <div class="text-[10px] text-[var(--text-muted)]">
                    {displayedSprint.status === 'completed' ? 'Velocidad Lograda' : 'Velocidad Meta'}
                  </div>
                  <div class="text-base font-bold {displayedSprint.status === 'completed' ? 'text-blue-400' : 'text-emerald-400'} mt-0.5">
                    {displayedSprint.velocity_sp} SP
                  </div>
                </div>
              </div>

              <!-- Action Section based on sprint status -->
              {#if displayedSprint.status === 'active'}
                <!-- Close Sprint Action Section (Enabled only when sprint is active) -->
                <div class="p-4 rounded-xl border border-rose-500/25 bg-rose-500/5 mt-4">
                  <div class="flex items-start justify-between gap-3">
                    <div>
                      <h5 class="text-xs font-bold text-rose-400 mb-1">Cerrar este Sprint</h5>
                      <p class="text-[11px] text-[var(--text-muted)] leading-relaxed">
                        Al cerrar el sprint, se consolidará la velocidad real lograda, se calculará el consumo de FinOps final y concluirá el ciclo. No es obligatorio crear un nuevo sprint al terminar.
                      </p>
                    </div>
                    <button
                      type="button"
                      onclick={requestCloseCurrentSprint}
                      disabled={isClosing}
                      class="px-3.5 py-2 rounded-lg bg-rose-500/20 hover:bg-rose-500/30 border border-rose-500/30 text-rose-300 font-bold text-xs transition-all whitespace-nowrap cursor-pointer disabled:opacity-50"
                    >
                      {isClosing ? 'Cerrando...' : 'Cerrar Sprint'}
                    </button>
                  </div>
                </div>
              {:else if displayedSprint.status === 'completed'}
                <!-- Completion Card: Allows closing cleanly or planning another sprint -->
                <div class="p-4 rounded-xl border border-blue-500/25 bg-blue-500/5 mt-4">
                  <div class="flex items-start justify-between gap-3 flex-wrap sm:flex-nowrap">
                    <div>
                      <div class="flex items-center gap-1.5 text-xs font-bold text-blue-400 mb-1">
                        <CheckCircle2 size={15} />
                        <span>Sprint Finalizado y Concluido</span>
                      </div>
                      <p class="text-[11px] text-[var(--text-secondary)] leading-relaxed">
                        Este sprint ha concluido con éxito. Si este era el último sprint del proyecto, ¡has terminado el ciclo! Puedes cerrar esta ventana con el botón "Cerrar".
                      </p>
                    </div>
                    <div class="flex items-center gap-2 flex-shrink-0 pt-1">
                      <button
                        type="button"
                        onclick={() => (activeTab = 'history')}
                        class="px-3 py-1.5 rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] text-xs font-semibold text-[var(--text-primary)] transition-colors cursor-pointer shadow-xs"
                      >
                        Ver Historial
                      </button>
                      <button
                        type="button"
                        onclick={() => {
                          newName = `Sprint ${allSprints.length + 1}: `;
                          activeTab = 'create';
                        }}
                        class="px-3 py-1.5 rounded-lg bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] hover:bg-[var(--accent-cyan-bg)]/80 border border-[var(--border-bright)] text-xs font-bold transition-colors cursor-pointer shadow-xs"
                      >
                        + Planificar Otro Sprint
                      </button>
                    </div>
                  </div>
                </div>
              {/if}
            </div>
          {:else}
            <!-- Empty state if no sprints exist -->
            <div class="text-center py-8 text-xs text-[var(--text-muted)] space-y-3">
              <p>No hay sprints registrados todavía para este proyecto.</p>
              <button
                type="button"
                onclick={() => (activeTab = 'create')}
                class="px-3.5 py-1.5 rounded-lg btn-primary font-semibold text-xs cursor-pointer"
              >
                Crear Primer Sprint
              </button>
            </div>
          {/if}

        <!-- 2. CREAR NUEVO SPRINT -->
        {:else if activeTab === 'create'}
          use:requires={'product_owner'} <form onsubmit={handleCreateSprint} class="space-y-3.5">
            <div>
              <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Nombre del Sprint</label>
              <input
                type="text"
                bind:value={newName}
                placeholder="Ej: Sprint 3: Autonomous Swarm & GitHub Automation..."
                required
                class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
              />
            </div>

            <div>
              <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Objetivo del Sprint (Goal)</label>
              <textarea
                bind:value={newGoal}
                rows={2}
                placeholder="Qué valor o capacidades entregará el equipo de agentes y el PO al finalizar..."
                class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] resize-none"
              ></textarea>
            </div>

            <div class="grid grid-cols-2 gap-3">
              <div>
                <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Capacidad Planificada (SP)</label>
                <input
                  type="number"
                  bind:value={newCapacity}
                  min="1"
                  max="100"
                  class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
                />
              </div>

              <div>
                <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Presupuesto de Tokens</label>
                <input
                  type="number"
                  bind:value={newTokensBudget}
                  step="500000"
                  min="500000"
                  class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
                />
              </div>
            </div>

            <label class="flex items-center gap-2 p-2.5 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-subtle)] cursor-pointer">
              <input
                type="checkbox"
                bind:checked={activateImmediately}
                class="accent-[var(--accent-cyan)]"
              />
              <span class="text-xs font-medium text-[var(--text-primary)]">
                Activar inmediatamente este sprint (cerrará o pausará el sprint activo previo).
              </span>
            </label>

            <div class="flex justify-end gap-2 pt-2">
              <button
                type="button"
                onclick={() => (activeTab = 'active')}
                class="px-4 py-2 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-xs font-semibold text-[var(--text-secondary)] transition-colors cursor-pointer"
              >
                Cancelar
              </button>
              <button
                type="submit"
                class="px-4 py-2 rounded-lg btn-primary font-semibold text-xs cursor-pointer shadow-sm"
              >
                Crear e Iniciar Sprint
              </button>
            </div>
          </form>

        <!-- 3. HISTORIAL DE SPRINTS -->
        {:else if activeTab === 'history'}
          <div class="space-y-2">
            {#each allSprints as sp}
              <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] transition-colors flex items-center justify-between gap-3">
                <div class="min-w-0 flex-1">
                  <div class="flex items-center gap-2 mb-1">
                    <span class="text-xs font-bold text-[var(--text-primary)] truncate">{sp.name}</span>
                    <span class="text-[9px] font-mono font-bold uppercase px-1.5 py-0.5 rounded {sp.status === 'active'
                      ? 'bg-emerald-500/15 text-emerald-400 border border-emerald-500/30'
                      : sp.status === 'completed'
                      ? 'bg-blue-500/15 text-blue-400 border border-blue-500/30'
                      : 'bg-amber-500/15 text-amber-400 border border-amber-500/30'}">
                      {sp.status}
                    </span>
                  </div>
                  <div class="text-[11px] text-[var(--text-muted)] flex items-center gap-3">
                    <span>Capacidad: <strong>{sp.capacity_sp} SP</strong></span>
                    <span>Velocidad real: <strong>{sp.velocity_sp} SP</strong></span>
                    <span>Tokens: <strong>{formatTokens(sp.max_tokens_budget)}</strong></span>
                  </div>
                </div>

                <div class="flex items-center gap-1.5">
                  <button
                    type="button"
                    onclick={() => startEditingSprint(sp)}
                    class="px-2.5 py-1.5 rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] text-xs font-semibold text-[var(--text-primary)] flex items-center gap-1 cursor-pointer whitespace-nowrap shadow-xs"
                    title="Editar este sprint"
                  >
                    <Pencil size={11} class="text-[var(--accent-cyan)]" />
                    <span>Editar</span>
                  </button>

                  {#if sp.status !== 'active'}
                    <button
                      type="button"
                      use:requires={'product_owner'} onclick={() => handleActivateSprint(sp.id)}
                      class="px-2.5 py-1.5 rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] text-xs font-semibold text-[var(--text-primary)] flex items-center gap-1 cursor-pointer whitespace-nowrap shadow-xs"
                    >
                      <Play size={11} class="text-emerald-400" />
                      <span>Activar</span>
                    </button>
                  {/if}
                </div>
              </div>
            {/each}

            {#if allSprints.length === 0 && !isLoading}
              <div class="text-center py-6 text-xs text-[var(--text-muted)] italic">
                No hay sprints registrados todavía.
              </div>
            {/if}
          </div>
        {/if}
      </div>

      <!-- Footer: Always allows closing the modal cleanly -->
      <div class="flex justify-end pt-3 mt-3 border-t border-[var(--border-subtle)]">
        <button
          onclick={onClose}
          class="px-4 py-1.5 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-xs font-semibold text-[var(--text-primary)] transition-colors cursor-pointer"
        >
          Cerrar
        </button>
      </div>
    </div>
  </div>

  <!-- In-app Confirmation Modal (No browser alerts) -->
  <ConfirmModal
    isOpen={showConfirmClose}
    title="Cerrar Sprint Activo"
    message={`¿Estás seguro de cerrar el sprint "${displayedSprint?.name || ''}"? Se calculará la velocidad real alcanzada en base a las historias completadas. No es necesario crear un sprint nuevo si has finalizado tu proyecto.`}
    confirmText="Sí, cerrar sprint"
    cancelText="Cancelar"
    variant="danger"
    onConfirm={() => {
      showConfirmClose = false;
      executeCloseSprint();
    }}
    onCancel={() => {
      showConfirmClose = false;
    }}
  />
{/if}
