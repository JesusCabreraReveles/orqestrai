<script lang="ts">
  import { requires } from '../../auth.svelte';
  import type { Epic, Story, Sprint } from '../../types';
  import {
    Layers,
    Plus,
    ChevronRight,
    ChevronDown,
    Calendar,
    ArrowUp,
    ArrowDown,
    ListTodo,
    Kanban,
    Zap,
    GripVertical,
    CheckCircle2,
    AlertCircle,
    SlidersHorizontal,
    FolderKanban,
    Search,
    X,
    Eye,
    EyeOff,
    Filter
  } from 'lucide-svelte';

  interface Props {
    epics: Epic[];
    stories: Story[];
    currentSprint?: Sprint;
    onNewEpicClick: () => void;
    onNewStoryInEpic: (epicId: string) => void;
    onStoryClick: (story: Story) => void;
    onStatusChange: (storyId: string, newStatus: Story['status']) => void;
    onManageSprintClick?: () => void;
    onAssignStoryToSprint?: (storyId: string, sprintId: string | null) => void;
  }

  let {
    epics = [],
    stories = [],
    currentSprint,
    onNewEpicClick,
    onNewStoryInEpic,
    onStoryClick,
    onStatusChange,
    onManageSprintClick,
    onAssignStoryToSprint,
  }: Props = $props();

  let viewMode: 'planning' | 'epics' = $state('planning');
  let expandedEpics = $state<Record<string, boolean>>({});

  // Multidimensional Filter & Search State (OAI-S1202 & OAI-S1203)
  let searchQuery = $state('');
  let statusFilter = $state<string>('all');
  let showCompleted = $state(false);

  // Drag and Drop state
  let draggedStoryId = $state<string | null>(null);
  let dragOverZone = $state<'sprint' | 'backlog' | null>(null);

  // Auto-expand all epics by default
  $effect(() => {
    const map: Record<string, boolean> = { ...expandedEpics };
    epics.forEach(e => {
      if (map[e.id] === undefined) {
        map[e.id] = true;
      }
    });
    expandedEpics = map;
  });

  function toggleEpic(id: string) {
    expandedEpics = {
      ...expandedEpics,
      [id]: !expandedEpics[id]
    };
  }

  function getEpicById(epicId?: string) {
    if (!epicId) return null;
    return epics.find(e => e.id === epicId) || null;
  }

  // Filter predicate for search and status (OAI-S1202)
  function matchesFilter(story: Story): boolean {
    if (statusFilter !== 'all' && story.status !== statusFilter) return false;
    if (searchQuery.trim()) {
      const q = searchQuery.toLowerCase().trim();
      const matchId = story.id.toLowerCase().includes(q);
      const matchTitle = story.title.toLowerCase().includes(q);
      const matchDesc = story.description ? story.description.toLowerCase().includes(q) : false;
      const matchTags = story.tags ? story.tags.toLowerCase().includes(q) : false;
      const matchAgent = story.assigned_agent_id ? story.assigned_agent_id.toLowerCase().includes(q) : false;
      if (!matchId && !matchTitle && !matchDesc && !matchTags && !matchAgent) return false;
    }
    return true;
  }

  // Count of hidden completed stories in backlog (OAI-S1203)
  const hiddenCompletedCount = $derived(
    stories.filter(s => (!currentSprint || s.sprint_id !== currentSprint.id) && s.status === 'done').length
  );

  // Sprints & Backlog slicing with exclusion of completed stories (OAI-S1203)
  const rawBacklogStories = $derived(
    stories.filter(s => {
      // Exclude stories in active sprint
      if (currentSprint && s.sprint_id === currentSprint.id) return false;
      // Exclude completed stories unless explicitly toggled on or filtering specifically by 'done'
      if (!showCompleted && statusFilter !== 'done' && s.status === 'done') return false;
      return true;
    })
  );

  const backlogStories = $derived(
    rawBacklogStories.filter(matchesFilter)
  );

  const rawSprintStories = $derived(
    stories.filter(s => currentSprint && s.sprint_id === currentSprint.id)
  );

  const sprintStories = $derived(
    rawSprintStories.filter(matchesFilter)
  );

  const sprintSp = $derived(
    sprintStories.reduce((acc, s) => acc + s.story_points, 0)
  );

  const backlogSp = $derived(
    backlogStories.reduce((acc, s) => acc + s.story_points, 0)
  );

  const sprintCapacity = $derived(
    currentSprint?.capacity_sp || 30
  );

  const isOverCapacity = $derived(sprintSp > sprintCapacity && sprintCapacity > 0);

  const remainingCapacity = $derived(
    Math.max(0, sprintCapacity - sprintSp)
  );

  const capacityPct = $derived(
    sprintCapacity > 0 ? Math.round((sprintSp / sprintCapacity) * 100) : 0
  );

  function getStatusBadge(status: Story['status']) {
    switch (status) {
      case 'done':
        return 'bg-emerald-500/15 text-emerald-400 border-emerald-500/20';
      case 'in_progress':
        return 'bg-cyan-500/15 text-cyan-400 border-cyan-500/20';
      case 'review':
        return 'bg-purple-500/15 text-purple-400 border-purple-500/20';
      case 'qa':
        return 'bg-amber-500/15 text-amber-400 border-amber-500/20';
      case 'ready':
        return 'bg-blue-500/15 text-blue-400 border-blue-500/20';
      default:
        return 'bg-slate-500/15 text-slate-400 border-slate-500/20';
    }
  }

  // Drag and drop handlers
  function handleDragStart(e: DragEvent, storyId: string) {
    draggedStoryId = storyId;
    if (e.dataTransfer) {
      e.dataTransfer.setData('text/plain', storyId);
      e.dataTransfer.effectAllowed = 'move';
    }
  }

  function handleDragOver(e: DragEvent, zone: 'sprint' | 'backlog') {
    e.preventDefault();
    if (e.dataTransfer) {
      e.dataTransfer.dropEffect = 'move';
    }
    dragOverZone = zone;
  }

  function handleDragLeave(e: DragEvent) {
    dragOverZone = null;
  }

  function handleDrop(e: DragEvent, targetZone: 'sprint' | 'backlog') {
    e.preventDefault();
    dragOverZone = null;
    const storyId = draggedStoryId || (e.dataTransfer ? e.dataTransfer.getData('text/plain') : null);
    if (!storyId || !onAssignStoryToSprint) return;

    if (targetZone === 'sprint' && currentSprint) {
      onAssignStoryToSprint(storyId, currentSprint.id);
    } else if (targetZone === 'backlog') {
      onAssignStoryToSprint(storyId, null);
    }
    draggedStoryId = null;
  }
</script>

<div class="flex-1 flex flex-col min-h-0 select-none overflow-y-auto pr-1 space-y-4">
  <!-- Backlog Header & Controls -->
  <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)] flex-wrap gap-3">
    <div>
      <div class="flex items-center gap-2">
        <ListTodo size={18} class="text-[var(--accent-cyan)]" />
        <h2 class="text-base font-bold text-[var(--text-primary)]">Backlog & Planificación de Sprints</h2>
      </div>
      <p class="text-xs text-[var(--text-muted)] mt-0.5">
        Organiza iniciativas estratégicas, asigna historias al sprint activo y equilibra la capacidad del equipo.
      </p>
    </div>

    <!-- Mode Selector & Action Buttons -->
    <div class="flex items-center gap-2 flex-wrap">
      <!-- Tabs: Planning vs Epics -->
      <div class="flex items-center p-1 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-xs">
        <button
          onclick={() => (viewMode = 'planning')}
          class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg font-semibold transition-all cursor-pointer {viewMode === 'planning'
            ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold shadow-xs'
            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
        >
          <Kanban size={13} />
          <span>Planificador Sprints</span>
        </button>

        <button
          onclick={() => (viewMode = 'epics')}
          class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg font-semibold transition-all cursor-pointer {viewMode === 'epics'
            ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold shadow-xs'
            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
        >
          <Layers size={13} />
          <span>Jerarquía de Épicas</span>
        </button>
      </div>

      {#if onManageSprintClick}
        <button
          onclick={onManageSprintClick}
          class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] hover:border-[var(--accent-cyan)] text-xs font-semibold text-[var(--text-primary)] transition-all cursor-pointer shadow-xs"
          title="Planificar, abrir o cerrar Sprints"
        >
          <Calendar size={13} class="text-[var(--accent-cyan)]" />
          <span>Gestionar Sprints</span>
        </button>
      {/if}

      <button
        use:requires={'member'} onclick={onNewEpicClick}
        class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg btn-primary font-semibold text-xs cursor-pointer active:scale-98 shadow-xs"
      >
        <Plus size={14} />
        <span>Nueva Épica</span>
      </button>
    </div>
  </div>

  <!-- VIEW 1: SPRINT PLANNING (Dual Dropzones: Active Sprint vs Product Backlog) -->
  {#if viewMode === 'planning'}
    <div class="space-y-4">
      <!-- Search & Multidimensional Status Filter Bar (OAI-S1202 & OAI-S1203) -->
      <div class="flex flex-col md:flex-row items-stretch md:items-center justify-between gap-3 p-3 rounded-2xl bg-[var(--bg-card)] border border-[var(--border-subtle)] shadow-xs">
        <!-- Search Input -->
        <div class="relative flex-1 min-w-[220px]">
          <Search size={14} class="absolute left-3 top-1/2 -translate-y-1/2 text-[var(--text-muted)]" />
          <input
            type="text"
            bind:value={searchQuery}
            placeholder="Filtrar por texto, ID, etiquetas o agente..."
            class="w-full pl-8.5 pr-8 py-1.5 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] focus:border-[var(--accent-cyan)] focus:outline-none text-xs text-[var(--text-primary)] placeholder-[var(--text-muted)] transition-colors"
          />
          {#if searchQuery}
            <button
              onclick={() => (searchQuery = '')}
              class="absolute right-2.5 top-1/2 -translate-y-1/2 text-[var(--text-muted)] hover:text-[var(--text-primary)] p-0.5 cursor-pointer"
              title="Limpiar búsqueda"
            >
              <X size={12} />
            </button>
          {/if}
        </div>

        <!-- Status Filter Pills -->
        <div class="flex items-center gap-1 overflow-x-auto pb-1 md:pb-0 text-xs">
          {#each [
            { id: 'all', label: 'Todos' },
            { id: 'backlog', label: 'Backlog' },
            { id: 'ready', label: 'Ready' },
            { id: 'in_progress', label: 'In Progress' },
            { id: 'review', label: 'Review' },
            { id: 'qa', label: 'QA' },
            { id: 'done', label: 'Done' }
          ] as st}
            <button
              onclick={() => (statusFilter = st.id)}
              class="px-2.5 py-1 rounded-lg font-semibold text-[11px] whitespace-nowrap transition-all cursor-pointer {statusFilter === st.id
                ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold border border-[var(--card-id-color)]/30 shadow-2xs'
                : 'text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] border border-transparent'}"
            >
              {st.label}
            </button>
          {/each}
        </div>

        <!-- Toggle Completed Stories in Backlog (OAI-S1203) -->
        <div class="flex items-center gap-2 flex-shrink-0">
          <button
            onclick={() => (showCompleted = !showCompleted)}
            class="flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold transition-all cursor-pointer border {showCompleted
              ? 'bg-amber-500/15 text-amber-400 border-amber-500/30'
              : 'bg-[var(--bg-subtle)] text-[var(--text-muted)] border-[var(--border-subtle)] hover:text-[var(--text-primary)]'}"
            title={showCompleted ? "Ocultar historias terminadas en backlog" : "Mostrar historias terminadas en backlog"}
          >
            {#if showCompleted}
              <Eye size={13} class="text-amber-400" />
              <span>Terminadas ({hiddenCompletedCount})</span>
            {:else}
              <EyeOff size={13} />
              <span>{hiddenCompletedCount} terminadas ocultas</span>
            {/if}
          </button>
        </div>
      </div>
      <!-- 1. ACTIVE SPRINT CONTAINER -->
      {#if currentSprint}
        <div
          ondragover={(e) => handleDragOver(e, 'sprint')}
          ondragleave={handleDragLeave}
          ondrop={(e) => handleDrop(e, 'sprint')}
          class="rounded-2xl border transition-all duration-150 overflow-hidden shadow-xs {dragOverZone === 'sprint'
            ? 'border-[var(--accent-cyan)] bg-[var(--accent-cyan-bg)]/30 ring-2 ring-[var(--accent-cyan)]/20'
            : 'border-[var(--border-bright)] bg-[var(--bg-card)]'}"
        >
          <!-- Sprint Header with Capacity Bar -->
          <div class="p-4 border-b border-[var(--border-subtle)] bg-[var(--bg-subtle)]/70">
            <div class="flex items-center justify-between gap-3 flex-wrap mb-2">
              <div class="flex items-center gap-2.5">
                <span class="w-2.5 h-2.5 rounded-full bg-emerald-400 animate-pulse"></span>
                <span class="text-xs font-mono font-bold text-[var(--accent-cyan)]">{currentSprint.id}</span>
                <h3 class="text-sm font-bold text-[var(--text-primary)]">{currentSprint.name}</h3>
                <span class="text-[9px] font-bold uppercase tracking-wider px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-400 border border-emerald-500/30">
                  {currentSprint.status}
                </span>
              </div>

              <!-- Capacity Indicator -->
              <div class="flex items-center gap-3">
                <div class="text-right">
                  <div class="text-xs font-bold text-[var(--text-primary)]">
                    {sprintSp} / {sprintCapacity} SP comprometidos
                  </div>
                  <div class="text-[10px] {isOverCapacity ? 'text-rose-500 font-bold' : 'text-[var(--text-muted)]'}">
                    {#if isOverCapacity}
                      +{sprintSp - sprintCapacity} SP sobrecapacidad ({capacityPct}%)
                    {:else}
                      {remainingCapacity} SP disponibles ({capacityPct}%)
                    {/if}
                  </div>
                </div>

                <div class="w-28 bg-[var(--bg-card)] rounded-full h-2 border {isOverCapacity ? 'border-rose-500/50' : 'border-[var(--border-subtle)]'} overflow-hidden">
                  <div
                    class="h-full rounded-full transition-all duration-300 {isOverCapacity
                      ? 'bg-rose-500'
                      : capacityPct > 80
                      ? 'bg-amber-400'
                      : 'bg-emerald-500'}"
                    style="width: {Math.min(100, capacityPct)}%"
                  ></div>
                </div>
              </div>
            </div>

            {#if currentSprint.goal}
              <p class="text-xs text-[var(--text-muted)] mt-1 italic">
                Objetivo: {currentSprint.goal}
              </p>
            {/if}
          </div>

          <!-- Stories in Active Sprint List -->
          <div class="p-3 space-y-2 min-h-[90px]">
            {#each sprintStories as story}
              {@const epic = getEpicById(story.epic_id)}
              <div
                draggable="true"
                ondragstart={(e) => handleDragStart(e, story.id)}
                role="button"
                tabindex="0"
                onclick={() => onStoryClick(story)}
                onkeydown={(e) => e.key === 'Enter' && onStoryClick(story)}
                class="flex items-center justify-between p-2.5 rounded-xl bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] transition-all cursor-pointer gap-3 group shadow-2xs"
              >
                <!-- Drag Grip & ID & Title -->
                <div class="flex items-center gap-2.5 min-w-0 flex-1">
                  <span class="text-[var(--text-muted)] group-hover:text-[var(--text-primary)] cursor-grab active:cursor-grabbing">
                    <GripVertical size={14} />
                  </span>
                  <span class="font-mono font-bold text-xs text-[var(--card-id-color)] flex-shrink-0">{story.id}</span>
                  <span class="text-xs font-semibold text-[var(--text-primary)] truncate">{story.title}</span>
                </div>

                <!-- Epic Badge & Status & Points & Actions -->
                <div class="flex items-center gap-2 flex-shrink-0">
                  {#if epic}
                    <span
                      class="hidden md:inline-flex items-center gap-1 text-[10px] font-semibold px-2 py-0.5 rounded-md border text-[var(--text-secondary)]"
                      style="border-color: {epic.color || '#06b6d4'}40; background-color: {epic.color || '#06b6d4'}15"
                    >
                      <span class="w-1.5 h-1.5 rounded-full" style="background-color: {epic.color || '#06b6d4'}"></span>
                      <span>{epic.title}</span>
                    </span>
                  {/if}

                  <span class="text-[10px] font-bold px-2 py-0.5 rounded-full border {getStatusBadge(story.status)} uppercase">
                    {story.status}
                  </span>

                  <span class="text-xs font-bold text-[var(--text-muted)] bg-[var(--bg-card)] px-2 py-0.5 rounded border border-[var(--border-subtle)]">
                    {story.story_points} SP
                  </span>

                  <!-- Quick Action: Return to Backlog -->
                  {#if onAssignStoryToSprint}
                    <button
                      type="button"
                      onclick={(e) => {
                        e.stopPropagation();
                        onAssignStoryToSprint(story.id, null);
                      }}
                      class="flex items-center gap-1 px-2 py-1 rounded-lg bg-[var(--bg-card)] hover:bg-rose-500/15 text-[var(--text-muted)] hover:text-rose-400 border border-[var(--border-subtle)] hover:border-rose-500/30 text-[10px] font-semibold transition-all cursor-pointer"
                      title="Mover de vuelta al Backlog general"
                    >
                      <ArrowDown size={11} />
                      <span class="hidden sm:inline">A Backlog</span>
                    </button>
                  {/if}
                </div>
              </div>
            {/each}

            {#if sprintStories.length === 0}
              <div class="text-center py-7 text-xs text-[var(--text-muted)] border-2 border-dashed border-[var(--border-subtle)] rounded-xl bg-[var(--bg-subtle)]/30">
                <p class="font-semibold text-[var(--text-secondary)]">No hay historias asignadas a este sprint.</p>
                <p class="text-[11px] mt-0.5">Arrastra historias desde el Product Backlog inferior o haz clic en "+ Al Sprint".</p>
              </div>
            {/if}
          </div>
        </div>
      {/if}

      <!-- 2. PRODUCT BACKLOG CONTAINER (Unassigned Stories) -->
      <div
        ondragover={(e) => handleDragOver(e, 'backlog')}
        ondragleave={handleDragLeave}
        ondrop={(e) => handleDrop(e, 'backlog')}
        class="rounded-2xl border transition-all duration-150 overflow-hidden shadow-xs {dragOverZone === 'backlog'
          ? 'border-[var(--accent-cyan)] bg-[var(--accent-cyan-bg)]/30 ring-2 ring-[var(--accent-cyan)]/20'
          : 'border-[var(--border-subtle)] bg-[var(--bg-card)]'}"
      >
        <!-- Backlog Header Bar -->
        <div class="p-3.5 border-b border-[var(--border-subtle)] bg-[var(--bg-subtle)]/60 flex items-center justify-between gap-3 flex-wrap">
          <div class="flex items-center gap-2">
            <FolderKanban size={15} class="text-[var(--text-muted)]" />
            <h3 class="text-sm font-bold text-[var(--text-primary)]">Product Backlog</h3>
            <span class="text-xs font-semibold px-2 py-0.5 rounded-full bg-[var(--bg-subtle)] text-[var(--text-muted)] border border-[var(--border-subtle)]">
              {backlogStories.length} historias • {backlogSp} SP pendientes
            </span>
            {#if hiddenCompletedCount > 0 && !showCompleted && statusFilter !== 'done'}
              <span class="text-[10px] text-emerald-400 font-semibold px-2 py-0.5 rounded-full bg-emerald-500/10 border border-emerald-500/20">
                {hiddenCompletedCount} terminadas ocultas
              </span>
            {/if}
          </div>

          <span class="text-[11px] text-[var(--text-muted)] hidden sm:inline">
            Historias no asignadas a sprints activos
          </span>
        </div>

        <!-- Backlog Stories List -->
        <div class="p-3 space-y-2 min-h-[90px]">
          {#each backlogStories as story}
            {@const epic = getEpicById(story.epic_id)}
            <div
              draggable="true"
              ondragstart={(e) => handleDragStart(e, story.id)}
              role="button"
              tabindex="0"
              onclick={() => onStoryClick(story)}
              onkeydown={(e) => e.key === 'Enter' && onStoryClick(story)}
              class="flex items-center justify-between p-2.5 rounded-xl bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] transition-all cursor-pointer gap-3 group shadow-2xs"
            >
              <!-- Drag Grip & ID & Title -->
              <div class="flex items-center gap-2.5 min-w-0 flex-1">
                <span class="text-[var(--text-muted)] group-hover:text-[var(--text-primary)] cursor-grab active:cursor-grabbing">
                  <GripVertical size={14} />
                </span>
                <span class="font-mono font-bold text-xs text-[var(--card-id-color)] flex-shrink-0">{story.id}</span>
                <span class="text-xs font-semibold text-[var(--text-primary)] truncate">{story.title}</span>
              </div>

              <!-- Epic Badge & Points & Quick Action Button -->
              <div class="flex items-center gap-2 flex-shrink-0">
                {#if epic}
                  <span
                    class="hidden md:inline-flex items-center gap-1 text-[10px] font-semibold px-2 py-0.5 rounded-md border text-[var(--text-secondary)]"
                    style="border-color: {epic.color || '#06b6d4'}40; background-color: {epic.color || '#06b6d4'}15"
                  >
                    <span class="w-1.5 h-1.5 rounded-full" style="background-color: {epic.color || '#06b6d4'}"></span>
                    <span>{epic.title}</span>
                  </span>
                {/if}

                <span class="text-[10px] font-bold px-2 py-0.5 rounded-full border {getStatusBadge(story.status)} uppercase">
                  {story.status}
                </span>

                <span class="text-xs font-bold text-[var(--text-muted)] bg-[var(--bg-card)] px-2 py-0.5 rounded border border-[var(--border-subtle)]">
                  {story.story_points} SP
                </span>

                <!-- Quick Action: Move to Active Sprint -->
                {#if onAssignStoryToSprint && currentSprint}
                  <button
                    type="button"
                    onclick={(e) => {
                      e.stopPropagation();
                      onAssignStoryToSprint(story.id, currentSprint.id);
                    }}
                    class="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[var(--accent-cyan-bg)] hover:brightness-110 text-[var(--card-id-color)] border border-[var(--border-subtle)] text-[10px] font-bold transition-all cursor-pointer shadow-2xs"
                    title="Asignar al Sprint Activo ({currentSprint.name})"
                  >
                    <ArrowUp size={11} />
                    <span>Al Sprint</span>
                  </button>
                {/if}
              </div>
            </div>
          {/each}

          {#if backlogStories.length === 0}
            <div class="text-center py-7 text-xs text-[var(--text-muted)] border-2 border-dashed border-[var(--border-subtle)] rounded-xl bg-[var(--bg-subtle)]/30">
              <CheckCircle2 size={20} class="text-emerald-400 mx-auto mb-1.5 opacity-80" />
              {#if searchQuery || statusFilter !== 'all'}
                <p class="font-semibold text-[var(--text-secondary)]">No hay historias que coincidan con los filtros aplicados.</p>
                <button
                  type="button"
                  onclick={() => { searchQuery = ''; statusFilter = 'all'; }}
                  class="mt-2 text-xs text-[var(--accent-cyan)] hover:underline font-semibold cursor-pointer"
                >
                  Restablecer filtros
                </button>
              {:else}
                <p class="font-semibold text-[var(--text-secondary)]">¡El Product Backlog está al día!</p>
                <p class="text-[11px] mt-0.5 text-[var(--text-muted)]">
                  {#if hiddenCompletedCount > 0}
                    {hiddenCompletedCount} historias completadas de sprints anteriores fueron excluidas automáticamente.
                  {:else}
                    Todas las historias del proyecto están asignadas a un sprint activo.
                  {/if}
                </p>
              {/if}
            </div>
          {/if}
        </div>
      </div>
    </div>

  <!-- VIEW 2: EPICS HIERARCHY ACCORDION (Existing strategic view) -->
  {:else if viewMode === 'epics'}
    <div class="space-y-3">
      {#each epics as epic}
        {@const epicStories = stories.filter(s => s.epic_id === epic.id)}
        {@const totalSp = epicStories.reduce((acc, s) => acc + s.story_points, 0)}
        {@const doneStories = epicStories.filter(s => s.status === 'done')}
        {@const doneSp = doneStories.reduce((acc, s) => acc + s.story_points, 0)}
        {@const percent = totalSp > 0 ? Math.round((doneSp / totalSp) * 100) : 0}
        {@const isExpanded = !!expandedEpics[epic.id]}
        <div class="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] overflow-hidden shadow-xs">
          <!-- Epic Header Row -->
          <div class="flex items-center justify-between p-3.5 bg-[var(--bg-card)] hover:bg-[var(--bg-subtle)]/50 transition-colors gap-3">
            <button
              type="button"
              onclick={() => toggleEpic(epic.id)}
              class="flex items-center gap-2.5 flex-1 text-left cursor-pointer min-w-0"
            >
              {#if isExpanded}
                <ChevronDown size={16} class="text-[var(--text-muted)] flex-shrink-0" />
              {:else}
                <ChevronRight size={16} class="text-[var(--text-muted)] flex-shrink-0" />
              {/if}

              <span class="w-3 h-3 rounded-full flex-shrink-0" style="background-color: {epic.color || '#06b6d4'}"></span>

              <div class="min-w-0">
                <div class="flex items-center gap-2">
                  <span class="font-bold text-sm text-[var(--text-primary)] truncate">{epic.title}</span>
                  <span class="text-[10px] font-mono px-1.5 py-0.2 rounded bg-[var(--bg-subtle)] text-[var(--text-muted)] border border-[var(--border-subtle)]">
                    {epic.id}
                  </span>
                </div>
                {#if epic.description}
                  <p class="text-xs text-[var(--text-muted)] truncate max-w-xl">{epic.description}</p>
                {/if}
              </div>
            </button>

            <!-- Stats & Actions -->
            <div class="flex items-center gap-3 flex-shrink-0">
              <div class="text-right hidden sm:block">
                <div class="text-xs font-bold text-[var(--text-primary)]">
                  {doneSp} / {totalSp} SP ({percent}%)
                </div>
                <div class="w-24 bg-[var(--bg-subtle)] rounded-full h-1.5 mt-1 border border-[var(--border-subtle)] overflow-hidden">
                  <div
                    class="bg-emerald-500 h-1.5 rounded-full transition-all"
                    style="width: {percent}%"
                  ></div>
                </div>
              </div>

              <button
                onclick={() => onNewStoryInEpic(epic.id)}
                class="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-[var(--text-primary)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] text-xs font-semibold transition-all cursor-pointer shadow-xs"
                title="Añadir historia a esta épica"
              >
                <Plus size={12} class="text-[var(--accent-cyan)]" />
                <span>Historia</span>
              </button>
            </div>
          </div>

          <!-- Epic Stories Content -->
          {#if isExpanded}
            <div class="p-3 border-t border-[var(--border-subtle)] bg-[var(--bg-app)]/40 space-y-2">
              {#each epicStories as story}
                {@const isInActiveSprint = currentSprint && story.sprint_id === currentSprint.id}
                <div
                  role="button"
                  tabindex="0"
                  onclick={() => onStoryClick(story)}
                  onkeydown={(e) => e.key === 'Enter' && onStoryClick(story)}
                  class="flex items-center justify-between p-2.5 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] transition-all cursor-pointer gap-2"
                >
                  <div class="flex items-center gap-2.5 min-w-0">
                    <span class="font-mono font-bold text-xs text-[var(--card-id-color)] flex-shrink-0">{story.id}</span>
                    <span class="text-xs font-semibold text-[var(--text-primary)] truncate">{story.title}</span>
                  </div>

                  <div class="flex items-center gap-2 flex-shrink-0">
                    <!-- Sprint tag -->
                    {#if isInActiveSprint}
                      <span class="text-[9px] font-bold px-1.5 py-0.5 rounded bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
                        Sprint Activo
                      </span>
                    {:else}
                      <span class="text-[9px] font-semibold px-1.5 py-0.5 rounded bg-[var(--bg-subtle)] text-[var(--text-muted)] border border-[var(--border-subtle)]">
                        Backlog
                      </span>
                    {/if}

                    <span class="text-[10px] font-bold px-2 py-0.5 rounded-full border {getStatusBadge(story.status)} uppercase">
                      {story.status}
                    </span>

                    <span class="text-xs font-bold text-[var(--text-muted)] bg-[var(--bg-subtle)] px-2 py-0.5 rounded border border-[var(--border-subtle)]">
                      {story.story_points} SP
                    </span>

                    <!-- Quick assign / unassign button -->
                    {#if onAssignStoryToSprint && currentSprint}
                      {#if isInActiveSprint}
                        <button
                          type="button"
                          onclick={(e) => {
                            e.stopPropagation();
                            onAssignStoryToSprint(story.id, null);
                          }}
                          class="p-1 rounded hover:bg-rose-500/15 text-[var(--text-muted)] hover:text-rose-400 border border-transparent hover:border-rose-500/30 transition-colors"
                          title="Devolver al Backlog general"
                        >
                          <ArrowDown size={12} />
                        </button>
                      {:else}
                        <button
                          type="button"
                          onclick={(e) => {
                            e.stopPropagation();
                            onAssignStoryToSprint(story.id, currentSprint.id);
                          }}
                          class="p-1 rounded hover:bg-[var(--accent-cyan-bg)] text-[var(--text-muted)] hover:text-[var(--card-id-color)] border border-transparent hover:border-[var(--border-subtle)] transition-colors"
                          title="Asignar al Sprint Activo"
                        >
                          <ArrowUp size={12} />
                        </button>
                      {/if}
                    {/if}
                  </div>
                </div>
              {/each}

              {#if epicStories.length === 0}
                <div class="p-4 text-center text-xs text-[var(--text-muted)] border border-dashed border-[var(--border-subtle)] rounded-lg">
                  No hay historias creadas en esta épica todavía.
                  <button
                    onclick={() => onNewStoryInEpic(epic.id)}
                    class="ml-1 text-[var(--card-id-color)] font-bold hover:underline cursor-pointer"
                  >
                    Crear primera historia
                  </button>
                </div>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</div>
