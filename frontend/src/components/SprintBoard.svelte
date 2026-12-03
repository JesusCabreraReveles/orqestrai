<script lang="ts">
  import { requires } from '../auth.svelte';
  import { rework } from '../rework.svelte';
  import { owner } from '../owner.svelte';
  import type { Story, Epic, Sprint, Agent, Task, Decision } from '../types';
  import { Kanban, List, BarChart3, Filter, ArrowUp, Plus, GripVertical, CheckSquare, Sparkles, Calendar, CheckCircle2, GitPullRequest, UserCheck, Bot, Loader2, AlertTriangle } from 'lucide-svelte';

  interface Props {
    stories: Story[];
    epics?: Epic[];
    agents?: Agent[];
    decisions?: Decision[];
    currentSprint?: Sprint;
    tasksByStory?: Record<string, Task[]>;
    activeStoryTitle?: string | null;
    activeTaskTitle?: string | null;
    activeAgentName?: string | null;
    onStoryClick: (story: Story) => void;
    onStatusChange: (storyId: string, newStatus: Story['status']) => void;
    onNewStoryClick: () => void;
    onNewEpicClick?: () => void;
    onManageSprintClick?: () => void;
  }

  let {
    stories,
    epics = [],
    agents = [],
    decisions = [],
    currentSprint,
    tasksByStory = {},
    activeStoryTitle = null,
    activeTaskTitle = null,
    activeAgentName = null,
    onStoryClick,
    onStatusChange,
    onNewStoryClick,
    onNewEpicClick,
    onManageSprintClick,
  }: Props = $props();

  let draggedStoryId = $state<string | null>(null);
  let dragOverColumn = $state<Story['status'] | null>(null);
  let selectedEpicFilter = $state<string>('all');
  let filterOnlyBlocked = $state<boolean>(false);
  let viewMode = $state<'board' | 'list'>('board');

  const columns: { id: Story['status']; label: string; varName: string }[] = [
    { id: 'backlog', label: 'Backlog', varName: '--col-backlog' },
    { id: 'ready', label: 'Ready', varName: '--col-ready' },
    { id: 'in_progress', label: 'In Progress', varName: '--col-in-progress' },
    { id: 'qa', label: 'QA', varName: '--col-qa' },
    { id: 'review', label: 'Review', varName: '--col-review' },
    { id: 'done', label: 'Done', varName: '--col-done' },
  ];

  const blockedCount = $derived(stories.filter(s => s.is_blocked).length);

  const filteredStories = $derived(
    stories.filter(s => {
      if (selectedEpicFilter !== 'all' && s.epic_id !== selectedEpicFilter) {
        return false;
      }
      if (filterOnlyBlocked && !s.is_blocked) {
        return false;
      }
      return true;
    })
  );

  function getStoriesForColumn(status: Story['status']) {
    return filteredStories.filter(s => {
      if (status === 'backlog') {
        return s.status === 'backlog' || s.status === ('todo' as any) || !s.status;
      }
      return s.status === status;
    });
  }

  function getColumnSp(status: Story['status']) {
    return getStoriesForColumn(status).reduce((acc, s) => acc + s.story_points, 0);
  }

  function formatTokens(tokens: number) {
    if (tokens >= 1_000_000) return `${(tokens / 1_000_000).toFixed(1)}M`;
    if (tokens >= 1_000) return `${Math.round(tokens / 1_000)}k`;
    return `${tokens}`;
  }

  // Sliding window: shows at most 4 active tasks.
  // When T_k completes, shows T_k (last done) + next 3. (OAI-S1516)
  function getSlidingWindowTasks(tasks: Task[] = []): Task[] {
    if (!tasks || tasks.length <= 4) return tasks || [];

    let lastDoneIndex = -1;
    for (let i = 0; i < tasks.length; i++) {
      if (tasks[i].status === 'done') {
        lastDoneIndex = i;
      }
    }

    if (lastDoneIndex <= 0) {
      return tasks.slice(0, 4);
    }

    const startIndex = lastDoneIndex;
    const endIndex = Math.min(tasks.length, startIndex + 4);
    return tasks.slice(startIndex, endIndex);
  }

  function isHumanActor(agentId?: string): boolean {
    if (!agentId || agentId === 'NULL') return false;
    if (agentId.startsWith('user-')) return true;
    const found = agents.find(a => a.id === agentId);
    return found?.provider === 'human' || found?.role?.toLowerCase().includes('humano') || false;
  }

  function isPOStory(story: Story): boolean {
    if (isHumanActor(story.assigned_agent_id)) return true;
    const id = (story.id || '').toUpperCase();
    const title = (story.title || '').toUpperCase();
    const tags = (story.tags || '').toLowerCase();
    return (
      id.includes('-PO') ||
      title.includes('[PO') ||
      title.includes('-PO:') ||
      title.includes('-PO-') ||
      title.includes('DESBLOQUEOS DEL PRODUCT OWNER') ||
      tags.includes('po-action')
    );
  }

  function getAgentLabel(agentId?: string) {
    if (!agentId || agentId === 'NULL') return 'Sin asignar';
    const found = agents.find(a => a.id === agentId);
    if (found) {
      if (isHumanActor(agentId)) {
        return `👤 ${found.name}`;
      }
      return `🤖 ${found.name}`;
    }
    if (agentId === owner.id) return `👤 ${owner.name}`;
    if (agentId.startsWith('user-')) return `👤 ${agentId.replace('user-', '')}`;
    return `🤖 ${agentId}`;
  }

  function getEpic(epicId?: string) {
    if (!epicId) return null;
    return epics.find(e => e.id === epicId);
  }

  function handleDragStart(e: DragEvent, story: Story) {
    draggedStoryId = story.id;
    if (e.dataTransfer) {
      e.dataTransfer.setData('text/plain', story.id);
      e.dataTransfer.effectAllowed = 'move';
    }
  }

  function handleDragOver(e: DragEvent, status: Story['status']) {
    e.preventDefault();
    dragOverColumn = status;
    if (e.dataTransfer) {
      e.dataTransfer.dropEffect = 'move';
    }
  }

  function handleDragLeave() {
    dragOverColumn = null;
  }

  function handleDrop(e: DragEvent, targetStatus: Story['status']) {
    e.preventDefault();
    dragOverColumn = null;
    if (draggedStoryId) {
      const story = stories.find(s => s.id === draggedStoryId);
      let finalStatus = targetStatus;

      // 1. Regla Scrum DoR: Bloqueo de salto directo de Backlog a In Progress
      if (story?.status === 'backlog' && targetStatus === 'in_progress') {
        alert("Regla Scrum (DoR): La historia debe pasar primero por 'Ready' (Definición de Preparado con criterios y estimación validados) antes de iniciar su ejecución. Se mueve a 'Ready'.");
        finalStatus = 'ready';
      }

      // 2. Regla Scrum In Progress: Requiere no estar bloqueada y tener responsable asignado
      if (finalStatus === 'in_progress' && story?.is_blocked) {
        alert(`Historia Bloqueada: ${story.block_reason || 'Esta historia tiene un bloqueo activo. Resuélvalo antes de iniciar ejecución.'}`);
        draggedStoryId = null;
        return;
      }
      if (finalStatus === 'in_progress' && (!story?.assigned_agent_id || story.assigned_agent_id === 'NULL')) {
        alert("Regla Scrum: Para pasar a 'In Progress' la historia debe tener un responsable asignado. Por favor, asígnala en el detalle.");
        if (story) onStoryClick(story);
        draggedStoryId = null;
        return;
      }

      // 3. Regla Pipeline QA: Todo código implementado debe pasar por QA (Auditoría EGM) antes de Review
      if (story?.status === 'in_progress' && targetStatus === 'review') {
        alert("Pipeline QA Automático: La historia debe pasar primero por 'QA' para ejecutar la auditoría EGM Goldfish y suites de pruebas antes de la aprobación del PO. Se mueve a 'QA'.");
        finalStatus = 'qa';
      }

      onStatusChange(draggedStoryId, finalStatus);
      draggedStoryId = null;
    }
  }

  function handleStatusSelect(story: Story, targetStatus: Story['status']): boolean {
    let finalStatus = targetStatus;

    // 1. Regla Scrum DoR: Bloqueo de salto directo de Backlog a In Progress
    if (story?.status === 'backlog' && targetStatus === 'in_progress') {
      alert("Regla Scrum (DoR): La historia debe pasar primero por 'Ready' (Definición de Preparado con criterios y estimación validados) antes de iniciar su ejecución. Se mueve a 'Ready'.");
      finalStatus = 'ready';
    }

    // 2. Regla Scrum In Progress: Requiere no estar bloqueada y tener responsable asignado
    if (finalStatus === 'in_progress' && story?.is_blocked) {
      alert(`Historia Bloqueada: ${story.block_reason || 'Esta historia tiene un bloqueo activo. Resuélvalo antes de iniciar ejecución.'}`);
      return false;
    }
    if (finalStatus === 'in_progress' && (!story?.assigned_agent_id || story.assigned_agent_id === 'NULL')) {
      alert("Regla Scrum: Para pasar a 'In Progress' la historia debe tener un responsable asignado. Por favor, asígnala en el detalle.");
      onStoryClick(story);
      return false;
    }

    // 3. Regla Pipeline QA: Todo código implementado debe pasar por QA (Auditoría EGM) antes de Review
    if (story?.status === 'in_progress' && targetStatus === 'review') {
      alert("Pipeline QA Automático: La historia debe pasar primero por 'QA' para ejecutar la auditoría EGM Goldfish y suites de pruebas antes de la aprobación del PO. Se mueve a 'QA'.");
      finalStatus = 'qa';
    }

    onStatusChange(story.id, finalStatus);
    return true;
  }
</script>

<div class="flex flex-col flex-1 min-h-0 select-none">
  <!-- Board Toolbar -->
  <div class="flex items-center justify-between pb-2.5 border-b border-[var(--border-subtle)] mb-2.5 gap-2 flex-wrap">
    <div class="flex items-center gap-3">
      <div class="flex items-center gap-2">
        <Kanban size={16} class="text-cyan-500" />
        <span class="font-bold text-sm text-[var(--text-primary)]">Sprint Board</span>
      </div>
      <span class="text-xs text-[var(--text-muted)] hidden sm:inline">Arrastra tarjetas entre columnas para actualizar en vivo</span>
    </div>

    <!-- Right Controls: Epic Filter, Blocked Filter, Views & New Story -->
    <div class="flex items-center gap-2">
      {#if blockedCount > 0}
        <button
          type="button"
          onclick={() => (filterOnlyBlocked = !filterOnlyBlocked)}
          class="flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-xs font-semibold cursor-pointer transition-all border {
            filterOnlyBlocked
              ? 'bg-rose-500/20 text-rose-300 border-rose-500/50 shadow-xs ring-1 ring-rose-500/30 font-bold'
              : 'bg-rose-500/10 text-rose-400 border-rose-500/25 hover:bg-rose-500/15'
          }"
          title={filterOnlyBlocked ? 'Mostrar todas las historias del Sprint' : 'Filtrar solo historias bloqueadas por impedimento'}
        >
          <span class="w-2 h-2 rounded-full bg-rose-500 {filterOnlyBlocked ? 'animate-ping' : ''}"></span>
          <span>{blockedCount} Bloqueada{blockedCount > 1 ? 's' : ''}</span>
        </button>
      {/if}

      {#if epics.length > 0}
        <div class="flex items-center gap-1 bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-2 py-1 text-xs">
          <Filter size={12} class="text-[var(--text-muted)]" />
          <span class="text-[var(--text-muted)] font-medium">Épica:</span>
          <select
            bind:value={selectedEpicFilter}
            class="bg-transparent text-[var(--text-primary)] font-semibold focus:outline-none cursor-pointer"
          >
            <option value="all" class="bg-[var(--bg-card)] text-[var(--text-primary)]">Todas las épicas</option>
            {#each epics as epic}
              <option value={epic.id} class="bg-[var(--bg-card)] text-[var(--text-primary)]">{epic.title}</option>
            {/each}
          </select>
        </div>
      {/if}

      <!-- View mode switch -->
      <div class="flex items-center bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg p-0.5 shadow-xs">
        <button
          onclick={() => (viewMode = 'board')}
          class="flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs font-semibold cursor-pointer transition-colors {viewMode === 'board' ? 'bg-cyan-500/15 text-cyan-500 shadow-xs' : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
          title="Vista de Tablero Kanban"
        >
          <Kanban size={12} />
          <span>Board</span>
        </button>
        <button
          onclick={() => (viewMode = 'list')}
          class="flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs font-semibold cursor-pointer transition-colors {viewMode === 'list' ? 'bg-cyan-500/15 text-cyan-500 shadow-xs' : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
          title="Vista de Lista interactiva"
        >
          <List size={12} />
          <span>List</span>
        </button>
      </div>

      {#if onNewEpicClick}
        <button
          use:requires={'member'} onclick={onNewEpicClick}
          class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] text-[var(--text-primary)] font-semibold text-xs transition-all cursor-pointer shadow-xs"
        >
          <Plus size={14} class="text-[var(--accent-purple)]" />
          <span>Nueva Épica</span>
        </button>
      {/if}

      {#if onManageSprintClick}
        <button
          onclick={onManageSprintClick}
          class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] hover:border-[var(--accent-cyan)] text-[var(--text-primary)] font-semibold text-xs transition-all cursor-pointer shadow-xs"
          title="Abrir, planificar o cerrar ciclos de Sprint"
        >
          <Calendar size={13} class="text-[var(--accent-cyan)]" />
          <span>Gestionar / Cerrar Sprint</span>
        </button>
      {/if}

      <button
        use:requires={'member'} onclick={onNewStoryClick}
        class="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg btn-primary font-semibold text-xs cursor-pointer active:scale-98"
      >
        <Plus size={14} />
        <span>Nueva Historia</span>
      </button>
    </div>
  </div>

  {#if currentSprint && currentSprint.status === 'completed'}
    <div class="mb-2.5 p-3 rounded-xl bg-blue-500/10 border border-blue-500/30 flex items-center justify-between gap-3 text-xs animate-in fade-in">
      <div class="flex items-center gap-2 text-blue-400">
        <CheckCircle2 size={16} class="flex-shrink-0" />
        <span>
          <strong>{currentSprint.name}</strong> ha finalizado con éxito ({currentSprint.velocity_sp} SP alcanzados). No hay ningún sprint activo en curso.
        </span>
      </div>
      {#if onManageSprintClick}
        <button
          onclick={onManageSprintClick}
          class="px-2.5 py-1 rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] text-[var(--text-primary)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] font-semibold text-xs cursor-pointer transition-colors shadow-xs whitespace-nowrap"
        >
          Gestionar Sprints
        </button>
      {/if}
    </div>
  {/if}

  {#if viewMode === 'board'}
    <!-- Columns Flex/Grid (6 columns) with Native Drag & Drop -->
    <div class="flex gap-3 flex-1 min-h-0 overflow-x-auto pb-2 px-0.5 scroll-smooth">
      {#each columns as col}
        {@const colStories = getStoriesForColumn(col.id)}
        {@const totalSp = getColumnSp(col.id)}
        <div
          role="region"
          aria-label={col.label}
          ondragover={(e) => handleDragOver(e, col.id)}
          ondragleave={handleDragLeave}
          ondrop={(e) => handleDrop(e, col.id)}
          class="flex flex-col rounded-xl border p-2.5 flex-1 min-w-[210px] max-w-[340px] h-full overflow-hidden transition-all shadow-xs {dragOverColumn === col.id
            ? 'bg-[var(--accent-cyan-bg)] border-[var(--accent-cyan)] ring-2 ring-[var(--accent-cyan)]/20'
            : 'bg-[var(--column-bg)] border-[var(--border-subtle)]'}"
        >
          <!-- Column Header: Harmonious, zero chillón text -->
          <div class="flex items-center justify-between pb-2 mb-2 border-b border-[var(--border-subtle)] gap-1.5">
            <div class="flex items-center gap-1.5 min-w-0">
              <span class="w-2.5 h-2.5 rounded-full flex-shrink-0" style="background-color: var({col.varName})"></span>
              <span class="font-bold text-xs truncate" style="color: var({col.varName})">{col.label}</span>
              <span class="text-[10px] text-[var(--text-muted)] font-bold">({colStories.length})</span>
            </div>
            <span
              class="text-[10px] font-bold px-2 py-0.5 rounded-full whitespace-nowrap flex-shrink-0 border"
              style="color: var({col.varName}); border-color: color-mix(in srgb, var({col.varName}) 30%, transparent); background-color: color-mix(in srgb, var({col.varName}) 12%, transparent)"
            >
              {totalSp} SP
            </span>
          </div>

          <!-- Cards Container -->
          <div class="flex-1 overflow-y-auto space-y-2 pr-1">
            {#each colStories as story (story.id)}
              {@const epic = getEpic(story.epic_id)}
              {@const storyTasks = tasksByStory[story.id] || []}
              {@const slidingTasks = getSlidingWindowTasks(storyTasks)}
              {@const poStory = isPOStory(story)}
              {@const isQaAuditing = story.status === 'qa' && (activeTaskTitle === 'Auditoría QA' || activeTaskTitle?.includes('Auditoría') || false) && (activeStoryTitle === story.title || !activeStoryTitle)}
              {@const isAgentWorking = story.status === 'in_progress' && (activeStoryTitle === story.title || activeStoryTitle === story.id) && Boolean(activeAgentName)}
              {@const inProgressTask = storyTasks.find(t => t.status === 'in_progress')}
              {@const lastAgentDecision = decisions.find(d => d.story_id === story.id && (d.category === 'local_trace' || d.category === 'po_feedback'))}
              <div
                draggable="true"
                ondragstart={(e) => handleDragStart(e, story)}
                role="button"
                tabindex="0"
                onclick={() => onStoryClick(story)}
                onkeydown={(e) => e.key === 'Enter' && onStoryClick(story)}
                class="group p-2.5 rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border transition-all cursor-grab active:cursor-grabbing shadow-[var(--card-shadow)] text-left relative {
                  story.is_blocked
                    ? 'border-rose-500/60 ring-1 ring-rose-500/30 bg-rose-950/10'
                    : isQaAuditing
                    ? 'border-emerald-500/70 ring-2 ring-emerald-400/50 shadow-[0_0_15px_rgba(52,211,153,0.25)] bg-emerald-950/10'
                    : poStory
                    ? 'border-l-4 border-l-indigo-500 border-indigo-500/50 ring-1 ring-indigo-500/20 bg-indigo-950/15 hover:border-indigo-400/70'
                    : 'border-[var(--border-subtle)] hover:border-[var(--border-bright)]'
                } {draggedStoryId === story.id ? 'opacity-30 border-dashed' : ''}"
              >
                <!-- Retrabajo (OAI-S1536): en corrección vs atendida por agente y lista para re-validar -->
                {#if rework.byStory[story.id]?.state === 'attended'}
                  <div
                    class="mb-2 px-2 py-1 rounded-md bg-emerald-500/15 border border-emerald-500/40 text-emerald-300 text-[10px] font-semibold leading-tight shadow-xs"
                    title={`Observación: ${rework.byStory[story.id].observation}${rework.byStory[story.id].remediation ? `\n\nCorrección del agente: ${rework.byStory[story.id].remediation.summary}` : ''}`}
                  >
                    <div class="flex items-center gap-1.5">
                      <span class="shrink-0 text-xs">✅</span>
                      <span class="truncate font-bold">Atendida por agente · lista para re-validar</span>
                    </div>
                    <div class="truncate text-emerald-200/70 font-normal mt-0.5">Obs.: {rework.byStory[story.id].observation}</div>
                  </div>
                {:else if rework.byStory[story.id]?.state === 'in_correction'}
                  <div class="mb-2 px-2 py-1 rounded-md bg-amber-500/20 border border-amber-500/40 text-amber-300 text-[10px] font-semibold flex items-center gap-1.5 leading-tight shadow-xs" title={rework.byStory[story.id].observation}>
                    <span class="shrink-0 text-xs">🛠️</span>
                    <span class="truncate font-bold">En corrección: {rework.byStory[story.id].observation}</span>
                  </div>
                {:else if story.is_blocked}
                  <div class="mb-2 px-2 py-1 rounded-md bg-rose-500/15 border border-rose-500/35 text-rose-300 text-[10px] font-semibold flex items-center gap-1.5 leading-tight">
                    <span class="shrink-0 text-xs">🛑</span>
                    <span class="truncate">{story.block_reason || 'Bloqueada por impedimento externo'}</span>
                  </div>
                {/if}

                <!-- In Progress Agent Activity & Comment (OAI-S1536) -->
                {#if isAgentWorking}
                  <div class="mb-2 px-2 py-1 rounded-md bg-indigo-500/25 border border-indigo-500/50 text-indigo-300 text-[10px] font-bold flex items-center gap-1.5 animate-pulse shadow-xs">
                    <span class="w-1.5 h-1.5 rounded-full bg-indigo-400 animate-ping"></span>
                    <span class="truncate">⚡ {activeAgentName}: {activeTaskTitle || 'Atendiendo corrección'}</span>
                  </div>
                {:else if inProgressTask}
                  <div class="mb-2 px-2 py-1 rounded-md bg-cyan-500/15 border border-cyan-500/35 text-cyan-300 text-[10px] font-semibold flex items-center gap-1.5">
                    <span class="text-xs">⚙️</span>
                    <span class="truncate">En atención: {inProgressTask.title}</span>
                  </div>
                {:else if lastAgentDecision && story.status === 'in_progress'}
                  <div class="mb-2 px-2 py-1 rounded-md bg-emerald-500/15 border border-emerald-500/35 text-emerald-300 text-[10px] space-y-0.5" title="{lastAgentDecision.context}">
                    <div class="flex items-center gap-1 font-bold text-[9px] uppercase tracking-wider text-emerald-400">
                      <span>🤖 Comentario del Agente</span>
                    </div>
                    <div class="text-[10px] text-zinc-300 line-clamp-2 italic leading-tight">
                      "{lastAgentDecision.context?.replace(/^Implementado[^:]*:\s*/, '').slice(0, 85)}..."
                    </div>
                  </div>
                {/if}

                <!-- QA Active Auditing Badge -->
                {#if isQaAuditing}
                  <div class="mb-1.5 px-2 py-0.5 rounded-md bg-emerald-500/20 border border-emerald-500/40 text-emerald-300 text-[9px] font-bold uppercase tracking-wider inline-flex items-center gap-1.5 animate-pulse">
                    <span class="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-ping"></span>
                    <span>🔍 Auditando DoD ({activeAgentName || 'QA Auditor'})...</span>
                  </div>
                {:else if story.status === 'qa'}
                  <div class="mb-1.5 px-2 py-0.5 rounded-md bg-emerald-500/10 border border-emerald-500/25 text-emerald-400/90 text-[9px] font-semibold inline-flex items-center gap-1">
                    <span>🐟</span>
                    <span>En cola de QA (DoD)</span>
                  </div>
                {:else if story.status === 'review'}
                  {@const pendingTasksCount = storyTasks.filter(t => t.status !== 'done').length}
                  <div class="mb-1.5 px-2 py-1 rounded-md bg-purple-500/20 border border-purple-500/40 text-purple-200 text-[10px] font-semibold flex items-center justify-between gap-1 shadow-xs">
                    <div class="flex items-center gap-1.5 truncate">
                      <span class="w-2 h-2 rounded-full bg-purple-400 animate-pulse shrink-0"></span>
                      <span class="truncate">🛡️ <strong>Scrum Master Guard:</strong> Revisando ramas e integración</span>
                    </div>
                    {#if pendingTasksCount > 0}
                      <span class="text-[9px] px-1.5 py-0.2 rounded bg-amber-500/30 text-amber-200 font-mono font-bold shrink-0">
                        {pendingTasksCount} pendientes
                      </span>
                    {:else}
                      <span class="text-[9px] px-1.5 py-0.2 rounded bg-emerald-500/30 text-emerald-200 font-bold shrink-0">
                        Listo
                      </span>
                    {/if}
                  </div>
                {/if}

                <!-- PO Visual Badge (OAI-S1533) -->
                {#if poStory}
                  <div class="mb-1.5 px-2 py-0.5 rounded-md bg-indigo-500/20 border border-indigo-500/40 text-indigo-300 text-[9px] font-bold uppercase tracking-wider inline-flex items-center gap-1">
                    <span>👤</span>
                    <span>Tarea del Product Owner (PO)</span>
                  </div>
                {/if}

                <!-- Card Top: ID, Epic Tag & SP -->
                <div class="flex items-center justify-between text-[11px] mb-1.5 gap-1">
                  <div class="flex items-center gap-1.5 min-w-0 truncate">
                    <GripVertical size={12} class="text-[var(--text-muted)] opacity-0 group-hover:opacity-100 transition-opacity flex-shrink-0" />
                    <span class="font-mono font-bold flex-shrink-0" style="color: var(--card-id-color)">{story.id}</span>
                    {#if epic}
                      <span
                        class="text-[9px] font-semibold px-1.5 py-0.2 rounded truncate max-w-[105px] border border-[var(--border-subtle)] bg-[var(--bg-subtle)] text-[var(--text-secondary)]"
                      >
                        {epic.title}
                      </span>
                    {/if}
                  </div>
                  <span class="font-bold text-[10px] text-[var(--text-muted)] bg-[var(--bg-subtle)] px-1.5 py-0.5 rounded border border-[var(--border-subtle)] flex-shrink-0">
                    {story.story_points} SP
                  </span>
                </div>

                <!-- Card Title -->
                <h4 class="text-xs font-semibold text-[var(--text-primary)] leading-snug line-clamp-2 mb-2">
                  {story.title}
                </h4>

                <!-- Card Metrics: Tokens, Subtasks & Draft PR badge -->
                <div class="flex items-center justify-between gap-1 text-[10px] text-[var(--text-muted)] mb-2 font-medium">
                  <div class="flex items-center gap-1.5 min-w-0 truncate">
                    {#if story.status === 'review' || story.status === 'done'}
                      <span class="flex items-center gap-0.5 px-1.5 py-0.2 rounded bg-emerald-500/10 text-emerald-500 text-[9px] font-bold border border-emerald-500/20 whitespace-nowrap" title="Draft PR en GitHub disponible">
                        <GitPullRequest size={9} />
                        <span>PR</span>
                      </span>
                    {/if}
                    {#if story.estimated_tokens > 0}
                      <span class="inline-flex items-center px-1.5 py-0.5 rounded bg-[var(--bg-subtle)] border border-[var(--border-subtle)] font-mono text-[9px] text-[var(--text-secondary)] font-semibold truncate" title="{story.estimated_tokens.toLocaleString()} tokens estimados">
                        {formatTokens(story.estimated_tokens)} tok
                      </span>
                    {/if}
                  </div>
                  <button
                    type="button"
                    onclick={(e) => {
                      e.stopPropagation();
                      onStoryClick(story);
                    }}
                    class="px-2 py-0.5 rounded bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] font-semibold text-[9px] flex items-center gap-1 cursor-pointer transition-colors flex-shrink-0"
                    title="Gestionar tareas técnicas de esta historia"
                  >
                    <CheckSquare size={10} />
                    <span>Tareas</span>
                  </button>
                </div>

                <!-- Sliding Window of up to 4 Active Subtasks (OAI-S1516 & OAI-S1528) -->
                {#if slidingTasks.length > 0}
                  {@const firstPendingTaskId = (story.status === 'in_progress' && !story.is_blocked && story.assigned_agent_id && !isHumanActor(story.assigned_agent_id)) ? storyTasks.find(t => t.status !== 'done')?.id : null}
                  <div class="space-y-1 mb-2 pt-1 border-t border-[var(--border-subtle)]">
                    {#each slidingTasks as task}
                      {@const isTaskRunning = task.status === 'in_progress' || (task.status as any) === 'doing' || (task.status === 'todo' && task.id === firstPendingTaskId)}
                      <div
                        class="flex items-center justify-between text-[10px] gap-1.5 px-1.5 py-0.5 rounded bg-[var(--bg-subtle)]/70 hover:bg-[var(--bg-subtle)] transition-colors"
                        title="{task.title} — {
                          task.status === 'done' ? 'Completada' :
                          isTaskRunning ? 'En progreso (Agente trabajando)' :
                          (task.status as any) === 'failed' || (task.status as any) === 'error' ? 'Fallida / Error' :
                          'Pendiente'
                        }"
                      >
                        <div class="flex items-center gap-1.5 min-w-0 flex-1 truncate">
                          <span class="w-1.5 h-1.5 rounded-full flex-shrink-0 {
                            task.status === 'done' ? 'bg-emerald-400' :
                            isTaskRunning ? 'bg-cyan-400 animate-pulse' :
                            (task.status as any) === 'failed' || (task.status as any) === 'error' ? 'bg-rose-500' :
                            'bg-zinc-500'
                          }"></span>
                          <span class="truncate font-medium {task.status === 'done' ? 'text-[var(--text-muted)] line-through' : isTaskRunning ? 'text-cyan-200 font-semibold' : 'text-zinc-200'}">
                            {task.title}
                          </span>
                        </div>
                        <span class="w-2 h-2 rounded-full flex-shrink-0 {
                          task.status === 'done' ? 'bg-emerald-400/90 ring-1 ring-emerald-400/30' :
                          isTaskRunning ? 'bg-cyan-400 ring-2 ring-cyan-400/40 animate-pulse' :
                          (task.status as any) === 'failed' || (task.status as any) === 'error' ? 'bg-rose-500 ring-2 ring-rose-500/40' :
                          'bg-zinc-600/70'
                        }"></span>
                      </div>
                    {/each}
                  </div>
                {/if}

                <!-- Card Bottom: Subtask summary & Agent Assignment -->
                <div class="flex items-center justify-between gap-1 pt-1.5 border-t border-[var(--border-subtle)] text-[10px]">
                  <span class="text-[9px] text-[var(--text-muted)] font-mono font-medium">
                    {#if isQaAuditing}
                      <span class="text-emerald-400 font-semibold flex items-center gap-1 animate-pulse">
                        <span class="inline-block animate-spin">⏳</span>
                        <span>Verificando DoD & Diff</span>
                      </span>
                    {:else if storyTasks.length > 0}
                      {storyTasks.filter(t => t.status === 'done').length}/{storyTasks.length} tareas
                    {:else}
                      Sin tareas
                    {/if}
                  </span>

                  <div class="flex items-center gap-1 font-semibold text-[10px] whitespace-nowrap">
                    {#if story.status === 'in_progress' && (!story.assigned_agent_id || story.assigned_agent_id === 'NULL')}
                      <span class="text-rose-500 font-bold bg-rose-500/10 px-1.5 py-0.5 rounded border border-rose-500/30 text-[9px] flex items-center gap-1 animate-pulse" title="Scrum: Requiere responsable para In Progress">
                        ⚠️ Sin asignar
                      </span>
                    {:else}
                      <span class="w-1.5 h-1.5 rounded-full {story.assigned_agent_id ? (poStory ? 'bg-indigo-400' : 'bg-[var(--accent-cyan)]') : 'bg-slate-500'}"></span>
                      <span class="truncate max-w-[85px] {poStory ? 'text-indigo-300 font-bold' : 'text-[var(--text-secondary)]'}">
                        {getAgentLabel(story.assigned_agent_id)}
                      </span>
                    {/if}
                  </div>
                </div>
              </div>
            {/each}

            {#if colStories.length === 0}
              <div class="h-28 border border-dashed border-[var(--border-subtle)] rounded-lg flex flex-col items-center justify-center text-[var(--text-muted)] gap-1 px-2 text-center select-none bg-[var(--bg-subtle)]/30">
                <span class="text-xs font-medium text-[var(--text-secondary)]">Sin historias</span>
                <span class="text-[10px] opacity-70">Arrastra aquí para mover</span>
              </div>
            {/if}
          </div>
        </div>
      {/each}
    </div>
  {:else}
    <!-- List View: Structured table grouped or tabular with quick status transitions -->
    <div class="flex-1 min-h-0 bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-xl overflow-hidden flex flex-col shadow-xs">
      <div class="overflow-x-auto overflow-y-auto flex-1">
        <table class="w-full text-left border-collapse text-xs">
          <thead>
            <tr class="border-b border-[var(--border-subtle)] bg-[var(--bg-subtle)] text-[var(--text-muted)] font-semibold text-[11px] uppercase tracking-wider select-none">
              <th class="py-3 px-4 w-28">ID</th>
              <th class="py-3 px-4 min-w-[280px]">Historia</th>
              <th class="py-3 px-3 w-36">Estado</th>
              <th class="py-3 px-3 w-32">Épica</th>
              <th class="py-3 px-3 w-20 text-center">SP</th>
              <th class="py-3 px-3 w-28">Tokens</th>
              <th class="py-3 px-3 w-40">Asignado</th>
              <th class="py-3 px-4 w-24 text-right">Acción</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-[var(--border-subtle)]">
            {#each filteredStories as story (story.id)}
              {@const epic = getEpic(story.epic_id)}
              {@const currentStatusCol = columns.find(c => c.id === story.status) || columns[0]}
              <tr
                onclick={() => onStoryClick(story)}
                class="hover:bg-[var(--bg-card-hover)] cursor-pointer transition-colors group"
              >
                <!-- ID & PR badge -->
                <td class="py-3 px-4 font-mono font-bold whitespace-nowrap" style="color: var(--card-id-color)">
                  <div class="flex items-center gap-1.5">
                    <span>{story.id}</span>
                    {#if story.status === 'review' || story.status === 'done'}
                      <span class="flex items-center gap-0.5 px-1 py-0.2 rounded bg-emerald-500/10 text-emerald-500 text-[9px] font-bold border border-emerald-500/20" title="Draft PR">
                        <GitPullRequest size={9} />
                      </span>
                    {/if}
                  </div>
                </td>

                <!-- Title & Tags -->
                <td class="py-3 px-4">
                  <div class="font-semibold text-[var(--text-primary)] group-hover:text-[var(--accent-cyan)] transition-colors line-clamp-1 flex items-center gap-2">
                    {#if story.is_blocked}
                      <span class="px-1.5 py-0.2 rounded bg-rose-500/20 text-rose-300 border border-rose-500/35 text-[9px] font-bold flex items-center gap-1 shrink-0" title="{story.block_reason || 'Bloqueada'}">
                        🛑 Bloqueada
                      </span>
                    {/if}
                    <span class="truncate">{story.title}</span>
                  </div>
                  {#if story.tags}
                    <div class="flex flex-wrap gap-1 mt-1">
                      {#each story.tags.split(',') as tag}
                        <span class="px-1.5 py-0.2 rounded bg-[var(--bg-subtle)] text-[var(--text-muted)] text-[9px] border border-[var(--border-subtle)]">
                          {tag.trim()}
                        </span>
                      {/each}
                    </div>
                  {/if}
                </td>

                <!-- Status Select -->
                <td class="py-3 px-3" onclick={(e) => e.stopPropagation()}>
                  <select
                    value={story.status}
                    onchange={(e) => {
                      const select = e.currentTarget as HTMLSelectElement;
                      const newStatus = select.value as Story['status'];
                      const ok = handleStatusSelect(story, newStatus);
                      if (ok === false) {
                        select.value = story.status;
                      }
                    }}
                    class="px-2.5 py-1 rounded-md text-[11px] font-bold border focus:outline-none cursor-pointer bg-[var(--bg-subtle)] transition-colors"
                    style="color: var({currentStatusCol.varName}); border-color: color-mix(in srgb, var({currentStatusCol.varName}) 40%, transparent)"
                  >
                    {#each columns as c}
                      <option value={c.id} class="bg-[var(--bg-card)] text-[var(--text-primary)]">{c.label}</option>
                    {/each}
                  </select>
                </td>

                <!-- Epic -->
                <td class="py-3 px-3 whitespace-nowrap">
                  {#if epic}
                    <span class="text-[10px] font-medium px-2 py-0.5 rounded border border-[var(--border-subtle)] bg-[var(--bg-subtle)] text-[var(--text-secondary)]">
                      {epic.title}
                    </span>
                  {:else}
                    <span class="text-[var(--text-muted)] text-[10px]">—</span>
                  {/if}
                </td>

                <!-- SP -->
                <td class="py-3 px-3 text-center whitespace-nowrap">
                  <span class="font-bold text-[10px] text-[var(--text-muted)] bg-[var(--bg-subtle)] px-2 py-0.5 rounded border border-[var(--border-subtle)]">
                    {story.story_points} SP
                  </span>
                </td>

                <!-- Tokens -->
                <td class="py-3 px-3 whitespace-nowrap text-[var(--text-muted)] font-medium">
                  {#if story.estimated_tokens > 0}
                    <span class="inline-flex items-center px-1.5 py-0.5 rounded bg-[var(--bg-subtle)] border border-[var(--border-subtle)] font-mono text-[10px] text-[var(--text-secondary)] font-semibold">
                      {formatTokens(story.estimated_tokens)} tok
                    </span>
                  {:else}
                    <span class="text-[10px] text-[var(--text-muted)]">—</span>
                  {/if}
                </td>

                <!-- Assigned Agent -->
                <td class="py-3 px-3 whitespace-nowrap">
                  <div class="flex items-center gap-1.5 font-medium">
                    {#if story.status === 'in_progress' && (!story.assigned_agent_id || story.assigned_agent_id === 'NULL')}
                      <span class="text-rose-500 font-bold bg-rose-500/10 px-1.5 py-0.5 rounded border border-rose-500/30 text-[9px] animate-pulse">
                        ⚠️ Sin asignar
                      </span>
                    {:else}
                      <span class="w-1.5 h-1.5 rounded-full {story.assigned_agent_id ? (isHumanActor(story.assigned_agent_id) ? 'bg-emerald-400' : 'bg-[var(--accent-cyan)]') : 'bg-slate-500'}"></span>
                      <span class="truncate max-w-[120px] {isHumanActor(story.assigned_agent_id) ? 'text-emerald-500 font-semibold' : 'text-[var(--text-secondary)]'}">
                        {getAgentLabel(story.assigned_agent_id)}
                      </span>
                    {/if}
                  </div>
                </td>

                <!-- Actions -->
                <td class="py-3 px-4 text-right whitespace-nowrap" onclick={(e) => e.stopPropagation()}>
                  <button
                    onclick={() => onStoryClick(story)}
                    class="px-2.5 py-1 rounded-md bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] text-[10px] font-semibold transition-colors cursor-pointer shadow-xs"
                  >
                    Detalles
                  </button>
                </td>
              </tr>
            {/each}

            {#if filteredStories.length === 0}
              <tr>
                <td colspan="8" class="py-12 text-center text-[var(--text-muted)]">
                  <p class="font-semibold text-xs text-[var(--text-secondary)]">No hay historias que mostrar</p>
                  <p class="text-[11px] mt-1">Crea una nueva historia o ajusta el filtro de épica.</p>
                </td>
              </tr>
            {/if}
          </tbody>
        </table>
      </div>
      <div class="p-2.5 border-t border-[var(--border-subtle)] bg-[var(--bg-subtle)]/40 flex items-center justify-between text-[11px] text-[var(--text-muted)] font-medium">
        <span>Mostrando {filteredStories.length} historias del sprint</span>
        <span>Total: {filteredStories.reduce((acc, s) => acc + s.story_points, 0)} SP</span>
      </div>
    </div>
  {/if}
</div>
