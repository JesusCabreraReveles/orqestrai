<script lang="ts">
  import { owner } from '../owner.svelte';
  import type { Epic, Agent } from '../types';
  import { X, Plus, Sparkles, Layers, UserCheck, Bot, Target } from 'lucide-svelte';
  import AgentMatcherModal from './AgentMatcherModal.svelte';

  interface Props {
    isOpen: boolean;
    projectId: string;
    sprintId?: string;
    epics?: Epic[];
    agents?: Agent[];
    projectTags?: string[];
    initialEpicId?: string;
    onClose: () => void;
    onSubmit: (data: {
      title: string;
      story_points: number;
      estimated_tokens: number;
      tags: string;
      epic_id?: string;
      assigned_agent_id?: string;
      project_id: string;
      sprint_id?: string;
    }) => void;
  }

  let { isOpen, projectId, sprintId, epics = [], agents = [], projectTags = [], initialEpicId = '', onClose, onSubmit }: Props = $props();

  let humanActors = $derived(
    (() => {
      const humans = agents.filter(a => a.provider === 'human' || a.id.startsWith('user-') || a.role?.toLowerCase().includes('humano'));
      if (!humans.some(h => h.id === owner.id)) {
        humans.unshift({ ...owner });
      }
      return humans;
    })()
  );
  let aiAgents = $derived(
    agents.filter(a => a.provider !== 'human' && !a.id.startsWith('user-') && !a.role?.toLowerCase().includes('humano'))
  );

  let title = $state('');
  let storyPoints = $state(3);
  let estimatedTokens = $state(25000);
  let tags = $state('');
  let selectedEpicId = $state('');
  let assignedAgentId = $state('');
  let customTagInput = $state('');
  let showMatcherModal = $state(false);

  $effect(() => {
    if (isOpen && !assignedAgentId) {
      const devAgent = agents.find(a => a.role === 'developer' || a.role?.toLowerCase().includes('dev'));
      assignedAgentId = devAgent?.id || agents[0]?.id || 'agent-dev-1';
    }
  });

  function handleMatcherSelect(agentId: string, _agentName: string) {
    assignedAgentId = agentId;
  }

  function onStoryPointsChange(val: number) {
    storyPoints = val;
    // Calibración FinOps realista de tokens (~7.5k por SP)
    estimatedTokens = Math.max(10000, val * 7500);
  }

  $effect(() => {
    if (isOpen) {
      selectedEpicId = initialEpicId || '';
    }
  });

  function toggleProjectTag(tag: string) {
    const list = tags.split(',').map(t => t.trim()).filter(Boolean);
    if (list.includes(tag)) {
      tags = list.filter(t => t !== tag).join(',');
    } else {
      tags = [...list, tag].join(',');
    }
  }

  function addCustomTag() {
    const trimmed = customTagInput.trim();
    if (!trimmed) return;
    const list = tags.split(',').map(t => t.trim()).filter(Boolean);
    if (!list.includes(trimmed)) {
      tags = [...list, trimmed].join(',');
    }
    customTagInput = '';
  }

  function handleFormSubmit(e: Event) {
    e.preventDefault();
    if (!title.trim()) return;
    onSubmit({
      title,
      story_points: storyPoints,
      estimated_tokens: estimatedTokens,
      tags,
      epic_id: selectedEpicId || undefined,
      assigned_agent_id: assignedAgentId || undefined,
      project_id: projectId,
      sprint_id: sprintId,
    });
    title = '';
    tags = '';
    selectedEpicId = '';
    assignedAgentId = '';
    onClose();
  }
</script>

{#if isOpen}
  <div class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4 select-none">
    <div class="w-full max-w-md rounded-2xl bg-[var(--bg-card)] border border-[var(--border-bright)] shadow-2xl p-6 relative">
      <button
        onclick={onClose}
        class="absolute top-4 right-4 text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
      >
        <X size={18} />
      </button>

      <div class="flex items-center gap-2 mb-1">
        <Sparkles size={16} class="text-[var(--accent-cyan)]" />
        <h3 class="text-sm font-bold text-[var(--text-primary)]">Crear Nueva Historia</h3>
      </div>
      <p class="text-xs text-[var(--text-muted)] mb-4">Añade una historia o tarea al sprint activo.</p>

      <form onsubmit={handleFormSubmit} class="space-y-3.5">
        <div>
          <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Título de la Historia</label>
          <input
            type="text"
            bind:value={title}
            placeholder="ej: Implementar endpoint REST de métricas FinOps"
            required
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
          />
        </div>

        <div class="grid grid-cols-2 sm:grid-cols-4 gap-2.5">
          <div>
            <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Story Points</label>
            <input
              type="number"
              value={storyPoints}
              oninput={(e) => onStoryPointsChange(Math.max(1, parseInt(e.currentTarget.value) || 1))}
              min="1"
              max="21"
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
            />
          </div>
          <div>
            <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Est. Tokens</label>
            <input
              type="number"
              bind:value={estimatedTokens}
              step="5000"
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
            />
          </div>
          <div>
            <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Épica</label>
            <select
              bind:value={selectedEpicId}
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] cursor-pointer"
            >
              <option value="">Sin épica</option>
              {#each epics as epic}
                <option value={epic.id}>{epic.title}</option>
              {/each}
            </select>
          </div>
          <div>
            <div class="flex items-center justify-between mb-1">
              <label class="block text-xs font-semibold text-[var(--text-secondary)]">Responsable</label>
              <button
                type="button"
                onclick={() => (showMatcherModal = true)}
                class="text-[10px] text-[var(--accent-cyan)] hover:underline flex items-center gap-1 cursor-pointer font-bold"
                title="Recomendar especialista con Capability Matcher"
              >
                <Target size={10} />
                <span>Recomendar</span>
              </button>
            </div>
            <select
              bind:value={assignedAgentId}
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] cursor-pointer"
            >
              <option value="">🚫 Sin asignar</option>
              <optgroup label="👤 Colaboradores Humanos">
                {#each humanActors as h}
                  <option value={h.id}>👤 {h.name} ({h.role})</option>
                {/each}
              </optgroup>
              <optgroup label="🤖 Agentes IA Autónomos">
                {#each aiAgents as ag}
                  <option value={ag.id}>🤖 {ag.name} ({ag.role})</option>
                {/each}
              </optgroup>
            </select>
          </div>
        </div>

        <!-- Project Reusable Tags Picker -->
        <div>
          <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">
            Tags de este Proyecto (Clic para seleccionar)
          </label>
          <div class="flex flex-wrap gap-1.5 mb-2 max-h-24 overflow-y-auto">
            {#each projectTags as tag}
              {@const isSelected = tags.split(',').map(t => t.trim()).includes(tag)}
              <button
                type="button"
                onclick={() => toggleProjectTag(tag)}
                class="px-2 py-0.5 rounded-md text-[10px] font-semibold border transition-all cursor-pointer {isSelected
                  ? 'bg-[var(--accent-cyan-bg)] border-[var(--accent-cyan)] text-[var(--card-id-color)]'
                  : 'bg-[var(--bg-subtle)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:border-[var(--border-bright)]'}"
              >
                {isSelected ? '✓ ' : '+ '}{tag}
              </button>
            {/each}
          </div>

          <div class="flex gap-1.5">
            <input
              type="text"
              bind:value={customTagInput}
              placeholder="Escribe nuevo tag..."
              class="flex-1 bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
              onkeydown={(e) => e.key === 'Enter' && (e.preventDefault(), addCustomTag())}
            />
            <button
              type="button"
              onclick={addCustomTag}
              class="px-2.5 py-1 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-xs font-semibold text-[var(--text-primary)] cursor-pointer"
            >
              + Tag
            </button>
          </div>
        </div>

        <div class="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
          <button
            type="button"
            onclick={onClose}
            class="px-3.5 py-2 rounded-lg text-xs font-semibold text-[var(--text-muted)] hover:bg-[var(--bg-subtle)] transition-colors cursor-pointer"
          >
            Cancelar
          </button>
          <button
            type="submit"
            class="flex items-center gap-1.5 px-4 py-2 rounded-lg btn-primary font-semibold text-xs cursor-pointer active:scale-98"
          >
            <Plus size={14} />
            <span>Crear Historia</span>
          </button>
        </div>
      </form>
    </div>
  </div>

  <!-- Interactive Capability Matcher Modal -->
  {#if showMatcherModal}
    <AgentMatcherModal
      isOpen={showMatcherModal}
      initialDescription={title}
      initialTags={tags ? tags.split(',').map(t => t.trim()) : []}
      {projectId}
      onClose={() => (showMatcherModal = false)}
      onSelectAgent={handleMatcherSelect}
    />
  {/if}
{/if}
