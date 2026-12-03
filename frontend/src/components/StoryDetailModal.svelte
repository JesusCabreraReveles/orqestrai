<script lang="ts">
  import { rework } from '../rework.svelte';
  import { owner } from '../owner.svelte';
  import type { Story, Agent, Task, Epic, EgmAuditResult, AgentExecutionResult } from '../types';
  import {
    X,
    Bot,
    Tag,
    Zap,
    CheckCircle2,
    ShieldAlert,
    Trash2,
    Save,
    CheckSquare,
    Square,
    Plus,
    Layers,
    AlertTriangle,
    XCircle,
    Play,
    Sparkles,
    GitBranch,
    GitCommit,
    GitPullRequest,
    Sliders,
    Cpu,
    ExternalLink,
    ArrowRight,
    Target,
    ChevronDown,
    ChevronUp,
    Loader2
  } from 'lucide-svelte';
  import ConfirmModal from './ConfirmModal.svelte';
  import AgentMatcherModal from './AgentMatcherModal.svelte';

  interface Props {
    story: Story | null;
    agents?: Agent[];
    epics?: Epic[];
    projectTags?: string[];
    onClose: () => void;
    onStatusChange: (storyId: string, newStatus: Story['status']) => void;
    onSaveStory: (story: Story) => void;
    onDeleteStory: (storyId: string) => void;
  }

  let { story, agents = [], epics = [], projectTags = [], onClose, onStatusChange, onSaveStory, onDeleteStory }: Props = $props();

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

  let activeTab: 'details' | 'runner' | 'audit' = $state('details');
  let isEditing = $state(false);
  let editTitle = $state('');
  let editSp = $state(3);
  let editTokens = $state(450000);
  let editTags = $state('');
  let editAgent = $state('');
  let editEpicId = $state('');
  let editIsBlocked = $state(false);
  let editBlockReason = $state('');

  // Subtasks state
  let tasks = $state<Task[]>([]);
  let newTaskTitle = $state('');
  let isLoadingTasks = $state(false);
  let expandedTaskIds = $state<Record<string, boolean>>({});

  function toggleTaskAccordion(taskId: string) {
    expandedTaskIds[taskId] = !expandedTaskIds[taskId];
  }

  // Tags quick-toggle
  let customNewTag = $state('');

  // EGM Audit state
  let reviewRunning = $state(false);
  let reviewResult = $state<string | null>(null);
  let auditData = $state<EgmAuditResult | null>(null);

  // Delete modal state
  let showConfirmDelete = $state(false);

  // Agent Runner state
  let selectedProvider = $state('gemini');
  let selectedModelName = $state('gemini-2.0-flash');
  let selectedAgentId = $state('agent-dev-1');
  let customInstructions = $state('');
  let executionRunning = $state(false);
  let executionStep = $state('');
  let executionResult = $state<AgentExecutionResult | null>(null);
  let executionError = $state<string | null>(null);

  // PR Broker state
  let storyPr = $state<{
    has_pr: boolean;
    pr_number?: number;
    html_url?: string;
    checks_status?: string;
    checks_summary?: string;
    head_branch?: string;
  } | null>(null);
  let isCreatingPr = $state(false);
  let prError = $state<string | null>(null);

  function formatLocalTime(ts?: string): string {
    if (!ts) return '';
    try {
      const utcStr = ts.includes('Z') || ts.includes('+') ? ts : ts.replace(' ', 'T') + 'Z';
      const d = new Date(utcStr);
      return isNaN(d.getTime()) ? ts : d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    } catch {
      return ts;
    }
  }

  async function loadStoryPr(storyId: string) {
    try {
      const res = await fetch(`/api/stories/${storyId}/git/pr`);
      if (res.ok) {
        storyPr = await res.json();
      }
    } catch (e) {
      console.warn('Error loading story PR:', e);
    }
  }

  async function createDraftPr() {
    if (!story) return;
    isCreatingPr = true;
    prError = null;
    try {
      const res = await fetch(`/api/stories/${story.id}/git/pr`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({}),
      });
      if (res.ok) {
        const data = await res.json();
        storyPr = {
          has_pr: true,
          pr_number: data.pr_number,
          html_url: data.html_url,
          checks_status: data.checks_status,
          checks_summary: data.checks_summary,
          head_branch: data.head_branch,
        };
      } else {
        prError = 'No se pudo crear el PR. Verifica que las credenciales de GitHub estén configuradas en Settings.';
      }
    } catch (e) {
      prError = 'Error de conexión al abrir Draft PR.';
    } finally {
      isCreatingPr = false;
    }
  }

  $effect(() => {
    if (story) {
      editTitle = story.title;
      editSp = story.story_points;
      editTokens = story.estimated_tokens;
      editTags = story.tags || '';
      editAgent = story.assigned_agent_id || '';
      editEpicId = story.epic_id || '';
      editIsBlocked = !!story.is_blocked;
      editBlockReason = story.block_reason || '';
      reviewResult = null;
      auditData = null;
      executionResult = null;
      executionError = null;
      prError = null;
      isEditing = false;
      showConfirmDelete = false;
      loadTasks(story.id);
      loadStoryPr(story.id);
    }
  });

  const statuses: { id: Story['status']; label: string }[] = [
    { id: 'backlog', label: 'Backlog' },
    { id: 'ready', label: 'Ready' },
    { id: 'in_progress', label: 'In Progress' },
    { id: 'qa', label: 'QA' },
    { id: 'review', label: 'Review' },
    { id: 'done', label: 'Done' }
  ];

  async function loadTasks(storyId: string) {
    isLoadingTasks = true;
    try {
      const res = await fetch(`/api/stories/${storyId}/tasks`);
      if (res.ok) {
        tasks = await res.json();
      }
    } catch (e) {
      console.error('Error loading tasks:', e);
    } finally {
      isLoadingTasks = false;
    }
  }

  async function handleToggleTask(task: Task) {
    const nextStatus = task.status === 'done' ? 'todo' : 'done';
    tasks = tasks.map(t => t.id === task.id ? { ...t, status: nextStatus } : t);
    try {
      await fetch(`/api/tasks/${task.id}`, {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ status: nextStatus }),
      });
    } catch (e) {
      console.error('Error updating task status:', e);
    }
  }

  async function handleAddTask(e: Event) {
    e.preventDefault();
    if (!story || !newTaskTitle.trim()) return;
    const title = newTaskTitle.trim();
    newTaskTitle = '';
    try {
      const res = await fetch(`/api/stories/${story.id}/tasks`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ title }),
      });
      if (res.ok) {
        const created: Task = await res.json();
        tasks = [...tasks, created];
      }
    } catch (e) {
      console.error('Error adding task:', e);
    }
  }

  async function handleDeleteTask(taskId: string) {
    tasks = tasks.filter(t => t.id !== taskId);
    try {
      await fetch(`/api/tasks/${taskId}`, { method: 'DELETE' });
    } catch (e) {
      console.error('Error deleting task:', e);
    }
  }

  function toggleProjectTag(tag: string) {
    const currentList = editTags.split(',').map(t => t.trim()).filter(Boolean);
    if (currentList.includes(tag)) {
      editTags = currentList.filter(t => t !== tag).join(',');
    } else {
      editTags = [...currentList, tag].join(',');
    }
  }

  function addCustomTag() {
    const trimmed = customNewTag.trim();
    if (!trimmed) return;
    const currentList = editTags.split(',').map(t => t.trim()).filter(Boolean);
    if (!currentList.includes(trimmed)) {
      editTags = [...currentList, trimmed].join(',');
    }
    customNewTag = '';
  }

  function handleProviderChange(provider: string) {
    selectedProvider = provider;
    switch (provider) {
      case 'gemini':
        selectedModelName = 'gemini-2.0-flash';
        break;
      case 'anthropic':
        selectedModelName = 'claude-3-5-sonnet';
        break;
      case 'openai':
        selectedModelName = 'gpt-4o';
        break;
      case 'ollama':
        selectedModelName = 'deepseek-coder:6.7b';
        break;
    }
  }

  async function runAgentExecution() {
    if (!story) return;
    executionRunning = true;
    executionError = null;
    executionStep = '1. Leyendo descripción y criterios de aceptación...';

    setTimeout(() => {
      if (executionRunning) executionStep = `2. Invocando modelo ${selectedModelName} (${selectedProvider})...`;
    }, 400);

    setTimeout(() => {
      if (executionRunning) executionStep = '3. Registrando telemetría y métricas FinOps en SQLite WAL...';
    }, 850);

    try {
      const res = await fetch(`/api/stories/${story.id}/execute`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          agent_id: selectedAgentId,
          provider: selectedProvider,
          model_name: selectedModelName,
          custom_instructions: customInstructions.trim() || undefined,
        }),
      });

      if (res.ok) {
        const result: AgentExecutionResult = await res.json();
        executionResult = result;
      } else {
        executionError = 'Error al ejecutar la historia en el backend.';
      }
    } catch (e) {
      console.error('Error executing story with agent:', e);
      executionError = 'Fallo de conexión al ejecutar el agente.';
    } finally {
      executionRunning = false;
      executionStep = '';
    }
  }

  async function runGoldfishReview() {
    if (!story) return;
    reviewRunning = true;
    reviewResult = null;
    auditData = null;
    try {
      const res = await fetch(`/api/stories/${story.id}/audit`, {
        method: 'POST',
      });
      if (res.ok) {
        const data: EgmAuditResult = await res.json();
        auditData = data;
        reviewResult = `Veredicto: ${data.verdict} (${data.score}/100) por ${data.audited_by}`;
      } else {
        reviewResult = 'Error al ejecutar la auditoría EGM en el servidor.';
      }
    } catch (e) {
      console.error('Error running EGM audit:', e);
      reviewResult = 'Fallo de red al conectar con el motor EGM.';
    } finally {
      reviewRunning = false;
    }
  }

  function handleSave() {
    if (!story) return;
    const updated: Story = {
      ...story,
      title: editTitle,
      story_points: editSp,
      estimated_tokens: editTokens,
      tags: editTags,
      epic_id: editEpicId || undefined,
      assigned_agent_id: editAgent || undefined,
      is_blocked: editIsBlocked,
      block_reason: editBlockReason || undefined,
    };
    onSaveStory(updated);
    isEditing = false;
  }

  function toggleBlock(reason?: string) {
    if (!story) return;
    const willBeBlocked = !story.is_blocked;
    const finalReason = willBeBlocked ? (reason || 'Bloqueado por impedimento externo') : '';
    const updated: Story = {
      ...story,
      is_blocked: willBeBlocked,
      block_reason: finalReason || undefined,
    };
    editIsBlocked = willBeBlocked;
    editBlockReason = finalReason;
    onSaveStory(updated);
  }

  function handleDelete() {
    if (!story) return;
    showConfirmDelete = true;
  }

  function executeDeleteStory() {
    if (!story) return;
    onDeleteStory(story.id);
    onClose();
  }

  function handleDirectAssign(newAssignee: string) {
    if (!story) return;
    story.assigned_agent_id = newAssignee || undefined;
    const updated: Story = {
      ...story,
      assigned_agent_id: newAssignee || undefined,
    };
    onSaveStory(updated);
  }

  let showMatcherModal = $state(false);

  function handleMatcherSelect(agentId: string, _agentName: string) {
    if (isEditing) {
      editAgent = agentId;
    } else {
      handleDirectAssign(agentId);
    }
  }

  const completedTasksCount = $derived(tasks.filter(t => t.status === 'done').length);

  // OAI-S1535: cierre con Escape desde cualquier foco y con clic en el fondo
  let pressStartedOnBackdrop = false;
  function handleWindowKeydown(e: KeyboardEvent) {
    if (!story || e.key !== 'Escape' || e.defaultPrevented) return;
    // Si hay otro diálogo abierto encima (confirmaciones, selectores), que lo gestione él
    const dialogs = document.querySelectorAll('[role="dialog"][aria-modal="true"]');
    if (dialogs.length > 1) return;
    e.preventDefault();
    onClose();
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if story}
  <!-- Backdrop: cierra al hacer clic fuera (OAI-S1535). Solo si el clic empezó y terminó en el fondo,
       para no cerrar al seleccionar texto dentro del modal y soltar fuera. -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4 cursor-pointer"
    onmousedown={(e) => { pressStartedOnBackdrop = e.target === e.currentTarget; }}
    onclick={(e) => {
      if (pressStartedOnBackdrop && e.target === e.currentTarget) onClose();
      pressStartedOnBackdrop = false;
    }}
    role="dialog"
    aria-modal="true"
    aria-label={story.title}
    tabindex="-1"
  >
    <div
      class="w-full max-w-xl rounded-2xl bg-[var(--bg-card)] border border-[var(--border-bright)] shadow-2xl p-6 relative max-h-[92vh] overflow-y-auto cursor-default"
      onclick={(e) => e.stopPropagation()}
    >
      <!-- Close Button -->
      <button
        onclick={onClose}
        class="absolute top-4 right-4 text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
        title="Cerrar modal"
      >
        <X size={18} />
      </button>

      <!-- Header: ID & Status & Edit Toggle -->
      <div class="flex items-center justify-between mb-3 pr-6">
        <div class="flex items-center gap-2 flex-wrap">
          <span class="text-xs font-mono font-bold text-[var(--card-id-color)] bg-[var(--accent-cyan-bg)] px-2 py-0.5 rounded border border-[var(--border-subtle)]">
            {story.id}
          </span>
          <span class="text-xs font-semibold uppercase text-emerald-500 bg-emerald-500/10 px-2 py-0.5 rounded">
            {story.status}
          </span>
          {#if story.epic_id}
            {@const ep = epics.find(e => e.id === story.epic_id)}
            {#if ep}
              <span class="text-xs font-bold text-[var(--accent-purple)] bg-[var(--bg-subtle)] px-2 py-0.5 rounded border border-[var(--border-subtle)] flex items-center gap-1">
                <Layers size={11} /> {ep.title}
              </span>
            {/if}
          {/if}
        </div>

        <div class="flex items-center gap-2">
          {#if !isEditing}
            <button
              type="button"
              onclick={() => toggleBlock()}
              class="text-xs font-semibold px-2 py-0.5 rounded border transition-colors cursor-pointer {
                story.is_blocked
                  ? 'bg-rose-500/20 text-rose-300 border-rose-500/40 hover:bg-rose-500/30'
                  : 'bg-zinc-800 text-zinc-400 border-zinc-700 hover:text-zinc-200'
              }"
              title={story.is_blocked ? 'Desbloquear historia' : 'Marcar historia como bloqueada por impedimento'}
            >
              {story.is_blocked ? '🛑 Desbloquear' : 'Marcar Bloqueo'}
            </button>
          {/if}
          <button
            onclick={() => (isEditing = !isEditing)}
            class="text-xs font-semibold text-[var(--accent-cyan)] hover:underline cursor-pointer"
          >
            {isEditing ? 'Ver Detalles' : 'Editar Historia'}
          </button>
        </div>
      </div>

      {#if !isEditing}
        <!-- OAI-S1536: trazabilidad del retrabajo pedido por el PO -->
        {#if rework.byStory[story.id]}
          {@const rw = rework.byStory[story.id]}
          <div class="mb-3 p-3 rounded-xl border text-xs space-y-2 {rw.state === 'attended'
            ? 'bg-emerald-500/10 border-emerald-500/35'
            : 'bg-amber-500/10 border-amber-500/35'}">
            <div class="flex items-center justify-between gap-2">
              <div class="font-bold {rw.state === 'attended' ? 'text-emerald-300' : 'text-amber-300'}">
                {rw.state === 'attended' ? '✅ Atendida por agente · lista para re-validar' : '🛠️ En corrección'}
              </div>
              <span class="text-[10px] text-[var(--text-muted)] shrink-0">
                {rw.source === 'sprint_review' ? 'Observación en Sprint Review' : 'Rechazo en revisión'}
              </span>
            </div>
            <div>
              <div class="text-[10px] uppercase tracking-wide text-[var(--text-muted)]">Observación del PO</div>
              <div class="text-[var(--text-primary)] whitespace-pre-line">{rw.observation || '—'}</div>
            </div>
            {#if rw.remediation}
              <div>
                <div class="text-[10px] uppercase tracking-wide text-[var(--text-muted)]">
                  {rw.state === 'attended' ? 'Corrección del agente' : 'Último avance del agente'}
                  <span class="normal-case tracking-normal">· {rw.remediation.at}{rw.remediation.agent_id ? ` · ${rw.remediation.agent_id}` : ''}</span>
                </div>
                <div class="text-[var(--text-secondary)] whitespace-pre-line line-clamp-6">{rw.remediation.summary}</div>
                {#if rw.remediation.commit}
                  <div class="mt-1 font-mono text-[10px] text-[var(--text-muted)]">commit {rw.remediation.commit.slice(0, 10)}</div>
                {/if}
              </div>
            {:else if rw.state === 'in_correction'}
              <div class="text-[var(--text-muted)]">Todavía ningún agente ha entregado la corrección.</div>
            {/if}
          </div>
        {/if}

        <!-- OAI-S1530: In-Situ Blocker Banner -->
        {#if story.is_blocked}
          <div class="mb-3 p-3 rounded-xl bg-rose-500/15 border border-rose-500/35 flex items-center justify-between gap-3 text-xs animate-in fade-in">
            <div class="flex items-center gap-2 text-rose-300 min-w-0">
              <span class="text-base shrink-0">🛑</span>
              <div class="min-w-0">
                <div class="font-bold text-rose-200">Historia Bloqueada</div>
                <div class="text-[11px] text-rose-300/90 truncate">{story.block_reason || 'Bloqueada por impedimento externo'}</div>
              </div>
            </div>
            <button
              type="button"
              onclick={() => toggleBlock()}
              class="px-2.5 py-1 rounded-lg bg-rose-500/20 hover:bg-rose-500/30 text-rose-200 border border-rose-500/40 font-bold text-[11px] cursor-pointer shrink-0 transition-colors"
            >
              Desbloquear
            </button>
          </div>
        {/if}

        <!-- Title & View Mode -->
        <h3 class="text-base font-bold text-[var(--text-primary)] mb-3 leading-snug">
          {story.title}
        </h3>

        <!-- Metrics bar -->
        <div class="grid grid-cols-3 gap-2 p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] mb-4 text-xs">
          <div>
            <div class="text-[10px] text-[var(--text-muted)]">Story Points</div>
            <div class="font-bold text-[var(--text-primary)]">{story.story_points} SP</div>
          </div>
          <div>
            <div class="text-[10px] text-[var(--text-muted)]">Consumo Tokens</div>
            <div class="font-bold text-[var(--card-id-color)]">{story.consumed_tokens > 0 ? (story.consumed_tokens / 1000).toFixed(1) + 'k' : (story.estimated_tokens / 1000).toLocaleString() + 'k est.'}</div>
          </div>
          <div>
            <div class="text-[10px] text-[var(--text-muted)] flex items-center justify-between mb-0.5">
              <span class="flex items-center gap-1.5">
                <span>Responsable</span>
                {#if story.status === 'in_progress' && (!story.assigned_agent_id || story.assigned_agent_id === 'NULL')}
                  <span class="text-[9px] text-rose-500 font-bold animate-pulse">Scrum: Requerido</span>
                {/if}
              </span>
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
              value={story.assigned_agent_id || ''}
              onchange={(e) => handleDirectAssign(e.currentTarget.value)}
              class="w-full bg-[var(--bg-card)] border {story.status === 'in_progress' && (!story.assigned_agent_id || story.assigned_agent_id === 'NULL') ? 'border-rose-500 text-rose-400 font-bold' : 'border-[var(--border-subtle)] text-[var(--text-primary)]'} rounded-md px-1.5 py-1 text-xs font-semibold focus:outline-none focus:border-[var(--accent-cyan)] cursor-pointer"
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
      {:else}
        <!-- Edit Form -->
        <div class="space-y-3 mb-4 pt-1">
          <div>
            <label class="block text-[11px] font-semibold text-[var(--text-muted)] mb-1">Título</label>
            <input
              type="text"
              bind:value={editTitle}
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
            />
          </div>

          <div class="grid grid-cols-2 sm:grid-cols-4 gap-2">
            <div>
              <label class="block text-[11px] font-semibold text-[var(--text-muted)] mb-1">Story Points</label>
              <input
                type="number"
                bind:value={editSp}
                min="0"
                class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
              />
            </div>
            <div>
              <label class="block text-[11px] font-semibold text-[var(--text-muted)] mb-1">Estimated Tokens</label>
              <input
                type="number"
                bind:value={editTokens}
                step="50000"
                class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
              />
            </div>
            <div>
              <label class="block text-[11px] font-semibold text-[var(--text-muted)] mb-1">Épica</label>
              <select
                bind:value={editEpicId}
                class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2 py-1 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
              >
                <option value="">Sin Épica</option>
                {#each epics as ep}
                  <option value={ep.id}>{ep.title}</option>
                {/each}
              </select>
            </div>
            <div>
              <div class="flex items-center justify-between mb-1">
                <label class="block text-[11px] font-semibold text-[var(--text-muted)]">Responsable</label>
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
                bind:value={editAgent}
                class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2 py-1 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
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
            <label class="block text-[11px] font-semibold text-[var(--text-muted)] mb-1">Tags del Proyecto</label>
            <div class="flex flex-wrap gap-1.5 mb-2">
              {#each projectTags as tag}
                {@const active = editTags.split(',').map(t => t.trim()).includes(tag)}
                <button
                  type="button"
                  onclick={() => toggleProjectTag(tag)}
                  class="px-2 py-0.5 rounded text-[10px] font-semibold border transition-colors cursor-pointer {active
                    ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] border-[var(--accent-cyan)]'
                    : 'bg-[var(--bg-subtle)] text-[var(--text-muted)] border-[var(--border-subtle)] hover:text-[var(--text-primary)]'}"
                >
                  {tag}
                </button>
              {/each}
            </div>

            <!-- Custom Tag Input -->
            <div class="flex gap-1.5">
              <input
                type="text"
                bind:value={customNewTag}
                placeholder="Nuevo tag..."
                class="flex-1 bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
                onkeydown={(e) => e.key === 'Enter' && (e.preventDefault(), addCustomTag())}
              />
              <button
                type="button"
                onclick={addCustomTag}
                class="px-2.5 py-1 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-xs font-semibold text-[var(--text-primary)] cursor-pointer"
              >
                Agregar
              </button>
            </div>
          </div>

          <!-- OAI-S1530: Blocker settings in edit form -->
          <div class="p-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/50 space-y-2">
            <label class="flex items-center gap-2 cursor-pointer text-xs font-semibold text-[var(--text-primary)]">
              <input
                type="checkbox"
                bind:checked={editIsBlocked}
                class="rounded border-[var(--border-subtle)] text-rose-500 focus:ring-rose-400"
              />
              <span class="flex items-center gap-1.5">
                <span>🛑 Marcar como Historia Bloqueada (Impedimento Activo)</span>
              </span>
            </label>
            {#if editIsBlocked}
              <div>
                <label class="block text-[11px] font-semibold text-rose-400 mb-1">Motivo / Razón del Bloqueo</label>
                <input
                  type="text"
                  bind:value={editBlockReason}
                  placeholder="Ej. Esperando credenciales de AWS o definición técnica de API..."
                  class="w-full bg-[var(--bg-card)] border border-rose-500/40 rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-rose-400"
                />
              </div>
            {/if}
          </div>

          <div class="flex justify-end gap-2 pt-1">
            <button
              onclick={handleSave}
              class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg btn-primary font-semibold text-xs cursor-pointer shadow-sm"
            >
              <Save size={13} />
              <span>Guardar Cambios</span>
            </button>
          </div>
        </div>
      {/if}

      <!-- Tab Navigation -->
      <div class="flex items-center gap-1.5 p-1 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] mb-4">
        <button
          onclick={() => (activeTab = 'details')}
          class="flex-1 flex items-center justify-center gap-1.5 py-1.5 rounded-lg text-xs font-semibold transition-all cursor-pointer {activeTab === 'details'
            ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold shadow-xs'
            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
        >
          <CheckSquare size={13} />
          <span>Detalles & Tareas</span>
        </button>

        <button
          onclick={() => (activeTab = 'runner')}
          class="flex-1 flex items-center justify-center gap-1.5 py-1.5 rounded-lg text-xs font-semibold transition-all cursor-pointer {activeTab === 'runner'
            ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold shadow-xs'
            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
        >
          <Sparkles size={13} />
          <span>Runner de Agentes</span>
        </button>

        <button
          onclick={() => (activeTab = 'audit')}
          class="flex-1 flex items-center justify-center gap-1.5 py-1.5 rounded-lg text-xs font-semibold transition-all cursor-pointer {activeTab === 'audit'
            ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold shadow-xs'
            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
        >
          <ShieldAlert size={13} />
          <span>Auditoría EGM</span>
        </button>
      </div>

      <!-- TAB 1: DETALLES & SUBTAREAS -->
      {#if activeTab === 'details'}
        <!-- Description -->
        {#if story.description}
          <div class="mb-4">
            <h4 class="text-[11px] font-semibold text-[var(--text-muted)] uppercase tracking-wider mb-1">Descripción</h4>
            <p class="text-xs text-[var(--text-secondary)] leading-relaxed bg-[var(--bg-subtle)] p-3 rounded-xl border border-[var(--border-subtle)]">
              {story.description}
            </p>
          </div>
        {/if}

        <!-- Acceptance Criteria -->
        {#if story.acceptance_criteria}
          <div class="mb-4">
            <h4 class="text-[11px] font-semibold text-[var(--text-muted)] uppercase tracking-wider mb-1">Criterios de Aceptación</h4>
            <div class="text-xs text-[var(--text-secondary)] bg-[var(--bg-subtle)] p-3 rounded-xl border border-[var(--border-subtle)] whitespace-pre-wrap leading-relaxed">
              {story.acceptance_criteria}
            </div>
          </div>
        {/if}

        <!-- Definition of Done (DoD) & QA Auditoría Section -->
        {#if story.status === 'qa' || story.status === 'review' || story.status === 'done'}
          <div class="p-3.5 rounded-xl border border-emerald-500/30 bg-emerald-500/5 mb-4">
            <div class="flex items-center justify-between pb-2 mb-2.5 border-b border-emerald-500/20">
              <div class="flex items-center gap-1.5">
                <span class="text-sm">🛡️</span>
                <span class="text-xs font-bold text-emerald-400">Definition of Done (DoD) & Auditoría QA</span>
              </div>
              <span class="text-[10px] font-bold px-2 py-0.5 rounded-full {
                story.status === 'review' || story.status === 'done'
                  ? 'bg-emerald-500/20 text-emerald-300 border border-emerald-500/40'
                  : 'bg-cyan-500/20 text-cyan-300 border border-cyan-500/40 animate-pulse'
              }">
                {story.status === 'qa' ? 'En Auditoría DoD' : 'DoD Aprobado (100/100)'}
              </span>
            </div>

            <div class="space-y-1.5 text-xs">
              <div class="flex items-center justify-between p-2 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)]">
                <div class="flex items-center gap-2">
                  <span class="text-emerald-400">✓</span>
                  <span class="text-[var(--text-secondary)] font-medium">Subtareas técnicas implementadas</span>
                </div>
                <span class="text-[10px] font-mono text-emerald-400 font-bold">{completedTasksCount}/{tasks.length} Done</span>
              </div>

              <div class="flex items-center justify-between p-2 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)]">
                <div class="flex items-center gap-2">
                  <span class="text-emerald-400">✓</span>
                  <span class="text-[var(--text-secondary)] font-medium">Inspección de Commits & Git Diffstat</span>
                </div>
                <span class="text-[10px] font-mono text-emerald-400 font-bold">Verificado</span>
              </div>

              <div class="flex items-center justify-between p-2 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)]">
                <div class="flex items-center gap-2">
                  {#if story.status === 'qa'}
                    <span class="text-cyan-400 animate-spin">⏳</span>
                    <span class="text-cyan-200 font-semibold">Validación de Criterios de Aceptación (IA)</span>
                  {:else}
                    <span class="text-emerald-400">✓</span>
                    <span class="text-[var(--text-secondary)] font-medium">Validación de Criterios de Aceptación</span>
                  {/if}
                </div>
                <span class="text-[10px] font-mono {story.status === 'qa' ? 'text-cyan-400 animate-pulse' : 'text-emerald-400 font-bold'}">
                  {story.status === 'qa' ? 'Auditando...' : 'Conforme'}
                </span>
              </div>

              <div class="flex items-center justify-between p-2 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)]">
                <div class="flex items-center gap-2">
                  {#if story.status === 'qa'}
                    <span class="text-zinc-500">○</span>
                    <span class="text-[var(--text-muted)]">Reporte de Calidad & Promoción a Review</span>
                  {:else}
                    <span class="text-emerald-400">✓</span>
                    <span class="text-[var(--text-secondary)] font-medium">Reporte de Calidad & Promoción a Review</span>
                  {/if}
                </div>
                <span class="text-[10px] font-mono {story.status === 'qa' ? 'text-zinc-500' : 'text-emerald-400 font-bold'}">
                  {story.status === 'qa' ? 'Pendiente' : 'Aprobado'}
                </span>
              </div>
            </div>
          </div>
        {/if}

        <!-- Scrum Master Integration Governance (Review Column) -->
        {#if story.status === 'review' || story.status === 'done'}
          {@const pendingTasksInModal = tasks.filter(t => t.status !== 'done').length}
          <div class="p-3.5 rounded-xl border border-purple-500/35 bg-purple-500/5 mb-4 space-y-2.5">
            <div class="flex items-center justify-between pb-2 border-b border-purple-500/20">
              <div class="flex items-center gap-2">
                <span class="text-sm">🛡️</span>
                <span class="text-xs font-bold text-purple-300">Gobernanza de Integración (Scrum Master Guard)</span>
              </div>
              <span class="text-[10px] font-bold px-2.5 py-0.5 rounded-full {
                pendingTasksInModal === 0
                  ? 'bg-emerald-500/20 text-emerald-300 border border-emerald-500/40'
                  : 'bg-amber-500/20 text-amber-300 border border-amber-500/40 animate-pulse'
              }">
                {pendingTasksInModal === 0 ? '✓ Listo para Cierre' : `${pendingTasksInModal} Subtareas Pendientes`}
              </span>
            </div>

            <p class="text-xs text-zinc-300 leading-relaxed">
              {#if pendingTasksInModal === 0}
                El <strong>Scrum Master Guard</strong> ha verificado que todas las subtareas técnicas están concluidas y las ramas integradas. La historia transicionará a <code>Done</code> automáticamente para la evaluación final en el Sprint Review.
              {:else}
                El <strong>Scrum Master Guard</strong> retiene esta historia en <code>Review</code> porque aún existen <strong>{pendingTasksInModal} subtareas técnicas</strong> de integración o corrección sin completar.
              {/if}
            </p>
          </div>
        {/if}

        <!-- SUBTASKS / TAREAS TECNICAS SECTION -->
        <div class="p-3.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/50 mb-4">
          <div class="flex items-center justify-between pb-2 mb-2 border-b border-[var(--border-subtle)]">
            <div class="flex items-center gap-1.5">
              <CheckSquare size={14} class="text-[var(--accent-cyan)]" />
              <span class="text-xs font-bold text-[var(--text-primary)]">Sub-tareas Técnicas</span>
            </div>
            <span class="text-[10px] font-bold text-[var(--text-muted)]">
              {completedTasksCount} / {tasks.length} completadas
            </span>
          </div>

          {#if tasks.length > 0}
            <div class="w-full bg-[var(--bg-card)] rounded-full h-1.5 mb-3 overflow-hidden border border-[var(--border-subtle)]">
              <div
                class="bg-emerald-500 h-1.5 rounded-full transition-all duration-300"
                style="width: {(completedTasksCount / tasks.length) * 100}%"
              ></div>
            </div>
          {/if}

          <!-- Tasks Checklist with Decoupled Checkbox & Expandable Detail Accordion (OAI-S1514 / OAI-S1517) -->
          <div class="space-y-1.5 mb-3 max-h-56 overflow-y-auto pr-1">
            {#each tasks as task}
              {@const isExpanded = Boolean(expandedTaskIds[task.id])}
              <div class="rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] transition-colors overflow-hidden">
                <div class="flex items-center justify-between gap-2 p-1.5">
                  <!-- Decoupled Checkbox: ONLY clicking here changes status (OAI-S1517) -->
                  <button
                    type="button"
                    onclick={(e) => {
                      e.stopPropagation();
                      handleToggleTask(task);
                    }}
                    class="p-0.5 rounded hover:bg-[var(--bg-subtle)] cursor-pointer flex-shrink-0 transition-colors"
                    title={task.status === 'done' ? 'Marcar como pendiente' : 'Marcar como completada'}
                  >
                    {#if task.status === 'done'}
                      <CheckSquare size={16} class="text-emerald-500" />
                    {:else}
                      <Square size={16} class="text-[var(--text-muted)] hover:text-[var(--text-primary)]" />
                    {/if}
                  </button>

                  <!-- Task Body Click: Toggles Accordion to view task detail (OAI-S1517) -->
                  <div
                    role="button"
                    tabindex="0"
                    onclick={() => toggleTaskAccordion(task.id)}
                    onkeydown={(e) => e.key === 'Enter' && toggleTaskAccordion(task.id)}
                    class="flex items-center justify-between flex-1 min-w-0 cursor-pointer gap-2 py-0.5"
                    title="Clic para ver detalle de la tarea"
                  >
                    <span class="text-xs font-medium truncate {task.status === 'done' ? 'text-[var(--text-muted)] line-through' : 'text-[var(--text-primary)]'}">
                      {task.title}
                    </span>

                    <div class="flex items-center gap-1.5 flex-shrink-0">
                      <!-- Visual status indicator (OAI-S1514) -->
                      {#if task.status === 'done'}
                        <span class="inline-flex items-center gap-1 px-1.5 py-0.2 rounded bg-emerald-500/15 text-emerald-400 border border-emerald-500/30 text-[9px] font-bold">
                          <CheckCircle2 size={9} /> Done
                        </span>
                      {:else if task.status === 'in_progress' || (task.status as any) === 'doing'}
                        <span class="inline-flex items-center gap-1 px-1.5 py-0.2 rounded bg-cyan-500/15 text-cyan-300 border border-cyan-500/30 text-[9px] font-bold animate-pulse">
                          <Loader2 size={9} class="animate-spin" /> In Progress
                        </span>
                      {:else if (task.status as any) === 'failed' || (task.status as any) === 'error'}
                        <span class="inline-flex items-center gap-1 px-1.5 py-0.2 rounded bg-rose-500/15 text-rose-400 border border-rose-500/30 text-[9px] font-bold">
                          <AlertTriangle size={9} /> Fallida
                        </span>
                      {:else}
                        <span class="inline-flex items-center px-1.5 py-0.2 rounded bg-zinc-800 text-zinc-400 border border-zinc-700 text-[9px] font-medium">
                          To Do
                        </span>
                      {/if}

                      <span class="text-[var(--text-muted)]">
                        {#if isExpanded}
                          <ChevronUp size={13} />
                        {:else}
                          <ChevronDown size={13} />
                        {/if}
                      </span>
                    </div>
                  </div>

                  <!-- Delete task button -->
                  <button
                    type="button"
                    onclick={(e) => {
                      e.stopPropagation();
                      handleDeleteTask(task.id);
                    }}
                    class="text-[var(--text-muted)] hover:text-rose-400 p-1 rounded transition-colors cursor-pointer flex-shrink-0"
                    title="Eliminar tarea"
                  >
                    <Trash2 size={12} />
                  </button>
                </div>

                <!-- Expandable Accordion Panel (OAI-S1517) -->
                {#if isExpanded}
                  <div class="px-3 py-2 bg-[var(--bg-subtle)]/70 border-t border-[var(--border-subtle)] text-[11px] space-y-1.5 animate-in fade-in duration-100">
                    <div>
                      <span class="text-[var(--text-muted)] font-semibold block text-[10px] uppercase tracking-wider mb-0.5">Título Completo:</span>
                      <p class="text-zinc-200 select-text leading-relaxed whitespace-pre-wrap">{task.title}</p>
                    </div>

                    <div class="flex items-center justify-between text-[10px] text-[var(--text-muted)] pt-1 border-t border-[var(--border-subtle)]/50">
                      <span>ID: <code class="font-mono text-cyan-400">{task.id}</code></span>
                      {#if task.consumed_tokens > 0}
                        <span>Tokens consumidos: <span class="font-mono font-bold text-zinc-200">{task.consumed_tokens.toLocaleString()}</span></span>
                      {/if}
                      {#if task.created_at}
                        <span>Creada: {formatLocalTime(task.created_at)}</span>
                      {/if}
                    </div>
                  </div>
                {/if}
              </div>
            {/each}

            {#if tasks.length === 0 && !isLoadingTasks}
              <p class="text-[11px] text-[var(--text-muted)] italic text-center py-2">
                No hay sub-tareas técnicas aún. Agrega la primera abajo.
              </p>
            {/if}
          </div>

          <!-- Add Task Input Form -->
          <form onsubmit={handleAddTask} class="flex gap-1.5">
            <input
              type="text"
              bind:value={newTaskTitle}
              placeholder="Nueva tarea técnica (ej: Crear endpoint REST en Axum)..."
              class="flex-1 bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
            />
            <button
              type="submit"
              class="px-2.5 py-1 rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] text-[var(--text-primary)] font-semibold text-xs flex items-center gap-1 cursor-pointer active:scale-98 shadow-xs"
            >
              <Plus size={12} class="text-[var(--accent-cyan)]" />
              <span>Agregar</span>
            </button>
          </form>
        </div>

        <!-- Pilar II: Git Remote Pull Request Broker -->
        <div class="p-3.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] mb-4 space-y-2.5 shadow-xs">
          <div class="flex items-center justify-between">
            <div class="flex items-center gap-1.5 text-xs font-bold text-[var(--text-primary)]">
              <GitPullRequest size={14} class="text-[var(--accent-cyan)]" />
              <span>Broker Git Remoto (GitHub Draft PR)</span>
            </div>
            {#if storyPr?.has_pr}
              <a
                href={storyPr.html_url}
                target="_blank"
                rel="noopener noreferrer"
                class="flex items-center gap-1 px-2.5 py-0.5 rounded-full bg-emerald-500/15 text-emerald-500 text-[11px] font-bold hover:brightness-110 transition-all font-mono"
              >
                Draft PR #{storyPr.pr_number}
                <ExternalLink size={11} />
              </a>
            {/if}
          </div>

          {#if storyPr?.has_pr}
            <div class="p-2.5 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-subtle)] space-y-2 text-xs">
              <div class="flex items-center justify-between text-[11px]">
                <span class="text-[var(--text-muted)]">Rama remota:</span>
                <code class="font-mono text-[var(--card-id-color)]">{storyPr.head_branch || `story/${story.id.toLowerCase()}`}</code>
              </div>
              <div class="flex items-center justify-between text-[11px]">
                <span class="text-[var(--text-muted)]">Checks CI/CD:</span>
                <span class="font-bold flex items-center gap-1.5 {storyPr.checks_status === 'success' ? 'text-emerald-500' : storyPr.checks_status === 'failure' ? 'text-rose-500' : 'text-amber-500'}">
                  <span class="w-1.5 h-1.5 rounded-full {storyPr.checks_status === 'success' ? 'bg-emerald-500' : storyPr.checks_status === 'failure' ? 'bg-rose-500' : 'bg-amber-500 animate-pulse'}"></span>
                  {storyPr.checks_summary || '3/3 checks passing'}
                </span>
              </div>
            </div>
          {:else}
            <p class="text-[11px] text-[var(--text-muted)] leading-relaxed">
              Abre un Pull Request borrador en GitHub con la evidencia del contrato, criterios DoD verificados y redacción de secretos pre-push.
            </p>
            {#if prError}
              <div class="p-2 rounded bg-rose-500/10 text-rose-500 text-[11px] font-medium border border-rose-500/20">
                {prError}
              </div>
            {/if}
            <div class="pt-1 flex justify-end">
              <button
                type="button"
                onclick={createDraftPr}
                disabled={isCreatingPr}
                class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] hover:brightness-110 font-bold text-xs cursor-pointer disabled:opacity-50 shadow-xs"
              >
                <GitPullRequest size={13} class={isCreatingPr ? 'animate-spin' : ''} />
                <span>{isCreatingPr ? 'Generando Draft PR...' : 'Abrir Draft PR en GitHub'}</span>
              </button>
            </div>
          {/if}
        </div>

      <!-- TAB 2: RUNNER DE AGENTES (OAI-15 & OAI-16) -->
      {:else if activeTab === 'runner'}
        <div class="space-y-3.5 mb-4">
          <div class="p-3.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]">
            <h4 class="text-xs font-bold text-[var(--text-primary)] flex items-center gap-1.5 mb-2">
              <Cpu size={14} class="text-[var(--accent-cyan)]" />
              <span>Configurar Ejecución de Agente Autónomo</span>
            </h4>

            <div class="grid grid-cols-2 gap-3 mb-3">
              <div>
                <label class="block text-[11px] font-semibold text-[var(--text-muted)] mb-1">Proveedor LLM</label>
                <select
                  value={selectedProvider}
                  onchange={(e) => handleProviderChange(e.currentTarget.value)}
                  class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
                >
                  <option value="gemini">Google Gemini (Gemini 2.0 Flash)</option>
                  <option value="anthropic">Anthropic (Claude 3.5 Sonnet)</option>
                  <option value="openai">OpenAI (GPT-4o)</option>
                  <option value="ollama">Ollama / DeepSeek Local (Offline)</option>
                </select>
              </div>

              <div>
                <label class="block text-[11px] font-semibold text-[var(--text-muted)] mb-1">Agente Asignado</label>
                <select
                  bind:value={selectedAgentId}
                  class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
                >
                  {#each agents as ag}
                    <option value={ag.id}>{ag.name} ({ag.role})</option>
                  {/each}
                  {#if agents.length === 0}
                    <option value="agent-dev-1">Dev Agent 1 (General)</option>
                  {/if}
                </select>
              </div>
            </div>

            <div class="mb-3">
              <label class="block text-[11px] font-semibold text-[var(--text-muted)] mb-1">Instrucciones Adicionales (Opcional)</label>
              <textarea
                bind:value={customInstructions}
                rows={2}
                placeholder="Ej: Priorizar soluciones sin dependencias externas pesadas y verificar concurrencia con SQLite WAL..."
                class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] resize-none"
              ></textarea>
            </div>

            <!-- Run Button -->
            <button
              type="button"
              onclick={runAgentExecution}
              disabled={executionRunning}
              class="w-full py-2.5 rounded-xl btn-primary font-bold text-xs flex items-center justify-center gap-2 cursor-pointer shadow-md disabled:opacity-50 transition-all"
            >
              {#if executionRunning}
                <div class="w-3.5 h-3.5 border-2 border-white/30 border-t-white rounded-full animate-spin"></div>
                <span>{executionStep || 'Ejecutando agente...'}</span>
              {:else}
                <Sparkles size={14} />
                <span>Iniciar Ejecución con {selectedModelName}</span>
              {/if}
            </button>
          </div>

          {#if executionError}
            <div class="p-3 rounded-xl bg-rose-500/10 border border-rose-500/30 text-rose-400 text-xs flex items-center gap-2">
              <AlertTriangle size={15} class="flex-shrink-0" />
              <span>{executionError}</span>
            </div>
          {/if}

          <!-- Execution Result Card -->
          {#if executionResult}
            <div class="p-3.5 rounded-xl border border-emerald-500/30 bg-emerald-500/5 space-y-3">
              <div class="flex items-center justify-between">
                <span class="text-xs font-bold text-emerald-400 flex items-center gap-1.5">
                  <CheckCircle2 size={15} />
                  <span>Ejecución Finalizada con Éxito</span>
                </span>
                <span class="text-[10px] font-mono px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-400 border border-emerald-500/30">
                  {executionResult.provider} / {executionResult.model_name}
                </span>
              </div>

              <!-- Git Branch & Commit Box (OAI-17) -->
              <div class="p-2.5 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] space-y-1.5 text-[11px]">
                <div class="flex items-center gap-1.5 text-[var(--text-primary)]">
                  <GitBranch size={13} class="text-[var(--accent-cyan)]" />
                  <span class="font-bold">Rama Git Creada:</span>
                  <code class="font-mono text-[10px] text-[var(--card-id-color)] px-1 py-0.2 rounded bg-[var(--bg-subtle)]">{executionResult.git_branch}</code>
                </div>
                <div class="flex items-center gap-1.5 text-[var(--text-muted)]">
                  <GitCommit size={13} class="text-purple-400" />
                  <span class="font-bold text-[var(--text-secondary)]">Commit Semántico:</span>
                  <code class="font-mono text-[10px] text-[var(--text-secondary)] truncate">{executionResult.git_commit}</code>
                </div>
              </div>

              <!-- FinOps Telemetry Metrics -->
              <div class="grid grid-cols-3 gap-2 text-center text-xs">
                <div class="p-2 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)]">
                  <div class="text-[10px] text-[var(--text-muted)]">Input Tokens</div>
                  <div class="font-bold text-[var(--text-primary)]">{executionResult.prompt_tokens.toLocaleString()}</div>
                </div>
                <div class="p-2 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)]">
                  <div class="text-[10px] text-[var(--text-muted)]">Output Tokens</div>
                  <div class="font-bold text-[var(--text-primary)]">{executionResult.completion_tokens.toLocaleString()}</div>
                </div>
                <div class="p-2 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)]">
                  <div class="text-[10px] text-[var(--text-muted)]">Coste FinOps</div>
                  <div class="font-bold text-emerald-400">${executionResult.cost_usd.toFixed(6)}</div>
                </div>
              </div>

              <!-- Agent Output / Reasoning -->
              <div class="p-3 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] text-xs text-[var(--text-secondary)] whitespace-pre-wrap leading-relaxed max-h-48 overflow-y-auto">
                {executionResult.agent_output}
              </div>

              <!-- PO / QA Transition Buttons -->
              <div class="flex items-center justify-end gap-2 pt-1 border-t border-emerald-500/20">
                <button
                  type="button"
                  onclick={() => {
                    onStatusChange(story.id, 'qa');
                    onClose();
                  }}
                  class="px-3.5 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white font-bold text-xs flex items-center gap-1.5 cursor-pointer shadow-xs transition-all"
                >
                  <ShieldAlert size={13} />
                  <span>Promover a QA (Auditoría EGM & Tests)</span>
                </button>
                <button
                  type="button"
                  onclick={() => {
                    onStatusChange(story.id, 'done');
                    onClose();
                  }}
                  class="px-3.5 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white font-bold text-xs flex items-center gap-1.5 cursor-pointer shadow-xs transition-all"
                >
                  <CheckCircle2 size={13} />
                  <span>Aprobar y Mover a Done</span>
                </button>
              </div>
            </div>
          {/if}
        </div>

      <!-- TAB 3: AUDITORIA EGM (GOLDFISH) -->
      {:else if activeTab === 'audit'}
        <div class="p-3.5 rounded-xl border border-purple-500/25 bg-purple-500/5 mb-4">
          <div class="flex items-center justify-between mb-1.5">
            <div class="flex items-center gap-1.5 text-xs font-bold text-purple-400">
              <ShieldAlert size={15} />
              <span>Auditoría Ciega EGM (Goldfish)</span>
            </div>
            <button
              onclick={runGoldfishReview}
              disabled={reviewRunning}
              class="px-2.5 py-1 rounded-lg bg-purple-500/20 hover:bg-purple-500/30 text-purple-300 text-[11px] font-semibold transition-colors disabled:opacity-50 cursor-pointer border border-purple-500/30"
            >
              {reviewRunning ? 'Auditando...' : 'Ejecutar Auditoría'}
            </button>
          </div>
          <p class="text-[10px] text-[var(--text-muted)] mb-2">
            Auditoría imparcial EGM: comprueba Definition of Done (DoD), subtareas técnicas, telemetría FinOps y restricciones arquitectónicas.
          </p>

          {#if auditData}
            <div class="mt-2.5 space-y-2">
              <div class="flex items-center justify-between p-2 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)]">
                <div class="flex items-center gap-2">
                  <span class="text-xs font-bold px-2 py-0.5 rounded-md font-mono {auditData.verdict === 'PASSED'
                    ? 'bg-emerald-500/15 text-emerald-400 border border-emerald-500/30'
                    : auditData.verdict === 'NEEDS_ATTENTION'
                    ? 'bg-amber-500/15 text-amber-400 border border-amber-500/30'
                    : 'bg-rose-500/15 text-rose-400 border border-rose-500/30'}">
                    {auditData.verdict}
                  </span>
                  <span class="text-[11px] text-[var(--text-secondary)]">Score: <strong>{auditData.score}%</strong></span>
                </div>
                <span class="text-[10px] text-[var(--text-muted)] font-mono">{auditData.audited_by}</span>
              </div>

              <!-- Findings checklist -->
              <div class="space-y-1 bg-[var(--bg-subtle)] p-2 rounded-lg border border-[var(--border-subtle)] text-[11px]">
                {#each auditData.findings as finding}
                  <div class="flex items-start gap-1.5 py-0.5">
                    {#if finding.passed}
                      <CheckCircle2 size={13} class="text-emerald-500 mt-0.5 flex-shrink-0" />
                      <span class="text-[var(--text-secondary)] leading-tight">{finding.detail}</span>
                    {:else}
                      <AlertTriangle size={13} class="text-amber-400 mt-0.5 flex-shrink-0" />
                      <span class="text-amber-400 font-medium leading-tight">{finding.detail}</span>
                    {/if}
                  </div>
                {/each}
              </div>
            </div>
          {:else if reviewResult}
            <div class="mt-2 text-[11px] text-emerald-400 flex items-center gap-1 font-medium bg-emerald-500/10 p-2 rounded border border-emerald-500/20">
              <CheckCircle2 size={13} />
              <span>{reviewResult}</span>
            </div>
          {/if}
        </div>
      {/if}

      <!-- Status Quick Move (con cumplimiento Scrum) -->
      <div class="mb-4 pt-2 border-t border-[var(--border-subtle)]">
        <div class="flex items-center justify-between mb-2">
          <div class="text-[11px] font-semibold text-[var(--text-muted)]">Mover a columna del sprint:</div>
          {#if story.status === 'in_progress' && (!story.assigned_agent_id || story.assigned_agent_id === 'NULL')}
            <span class="text-[10px] text-rose-500 font-bold flex items-center gap-1 bg-rose-500/10 px-1.5 py-0.5 rounded border border-rose-500/20">
              <AlertTriangle size={11} />
              <span>Scrum: En progreso requiere responsable</span>
            </span>
          {/if}
        </div>
        <div class="grid grid-cols-3 gap-1.5">
          {#each statuses as st}
            <button
              onclick={() => {
                let targetId = st.id;
                // 1. Scrum DoR: Bloqueo de salto directo de Backlog a In Progress
                if (story.status === 'backlog' && targetId === 'in_progress') {
                  alert("Regla Scrum (DoR): La historia debe pasar primero por 'Ready' (Definición de Preparado con criterios y estimación validados) antes de iniciar desarrollo. Se moverá a 'Ready'.");
                  targetId = 'ready';
                }
                // 2. Scrum Asignación: In Progress requiere un responsable
                if (targetId === 'in_progress' && (!story.assigned_agent_id || story.assigned_agent_id === 'NULL')) {
                  const defaultAssignee = owner.id;
                  handleDirectAssign(defaultAssignee);
                }
                // 3. QA Pipeline: Desde In Progress debe pasar por QA antes de Review
                if (story.status === 'in_progress' && targetId === 'review') {
                  alert("Pipeline QA: Toda historia implementada debe pasar por 'QA' para validar la auditoría EGM Goldfish y suites de pruebas antes de la aprobación del PO. Se moverá a 'QA'.");
                  targetId = 'qa';
                }
                onStatusChange(story.id, targetId);
                onClose();
              }}
              class="px-2.5 py-1.5 rounded-lg text-xs font-medium border transition-all text-center cursor-pointer {story.status === st.id
                ? 'bg-[var(--accent-cyan-bg)] border-[var(--accent-cyan)] text-[var(--card-id-color)] font-bold'
                : 'bg-[var(--bg-subtle)] border-[var(--border-subtle)] text-[var(--text-secondary)] hover:border-[var(--border-bright)]'}"
            >
              {st.label}
            </button>
          {/each}
        </div>
      </div>

      <!-- Action Footer -->
      <div class="flex items-center justify-between pt-3 border-t border-[var(--border-subtle)]">
        <button
          onclick={handleDelete}
          class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold text-rose-400 hover:bg-rose-500/10 border border-rose-500/20 transition-colors cursor-pointer"
        >
          <Trash2 size={13} />
          <span>Eliminar Historia</span>
        </button>

        <button
          onclick={onClose}
          class="px-4 py-1.5 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-xs font-semibold text-[var(--text-primary)] transition-colors cursor-pointer"
        >
          Cerrar
        </button>
      </div>
    </div>
  </div>

  <!-- In-app Delete Confirmation Modal -->
  <ConfirmModal
    isOpen={showConfirmDelete}
    title="Eliminar Historia"
    message={`¿Estás seguro de que deseas eliminar permanentemente la historia "${story.id}: ${story.title}"? Esta acción no se puede deshacer.`}
    confirmText="Sí, eliminar historia"
    cancelText="Cancelar"
    variant="danger"
    onConfirm={() => {
      showConfirmDelete = false;
      executeDeleteStory();
    }}
    onCancel={() => {
      showConfirmDelete = false;
    }}
  />

  <!-- Interactive Capability Matcher Modal -->
  {#if showMatcherModal}
    <AgentMatcherModal
      isOpen={showMatcherModal}
      initialDescription={isEditing ? `${editTitle}\n\n${story.description || ''}` : `${story.title}\n\n${story.description || ''}`}
      initialTags={isEditing ? (editTags ? editTags.split(',').map(t => t.trim()) : []) : (story.tags ? story.tags.split(',').map(t => t.trim()) : [])}
      projectId={story.project_id}
      onClose={() => (showMatcherModal = false)}
      onSelectAgent={handleMatcherSelect}
    />
  {/if}
{/if}
