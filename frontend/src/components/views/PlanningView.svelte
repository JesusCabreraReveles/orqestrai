<script lang="ts">
  import { onEvent } from '../../events';
  import type { Project, Sprint, Story, Task, Agent } from '../../types';
  import {
    Layers,
    CheckCircle2,
    Clock,
    Plus,
    Trash2,
    Sparkles,
    Search,
    Bot,
    User,
    ArrowRight,
    ArrowLeft,
    Check,
    AlertTriangle,
    MessageSquare,
    Send,
    Terminal,
    FileCode,
    Cpu,
    ShieldCheck
  } from 'lucide-svelte';

  interface Props {
    currentProject: Project;
    sprint: Sprint;
    stories: Story[];
    agents: Agent[];
    tasksByStory: Record<string, Task[]>;
    onTasksUpdated?: () => void;
    onNavigate?: (view: string) => void;
  }

  let {
    currentProject,
    sprint,
    stories = [],
    agents = [],
    tasksByStory = {},
    onTasksUpdated = () => {},
    onNavigate = () => {},
  }: Props = $props();

  let selectedStoryId = $state<string>('');
  let searchQuery = $state('');
  let newTaskTitle = $state('');
  let newTaskAgentId = $state('');

  // Technical discussion notes/messages per story
  interface TechMessage {
    id: string;
    author: string;
    role: string;
    content: string;
    timestamp: string;
  }
  let technicalDiscussions = $state<Record<string, TechMessage[]>>({});
  let newCommentText = $state('');

  // Default selection
  $effect(() => {
    if (!selectedStoryId && stories.length > 0) {
      selectedStoryId = stories[0].id;
    }
  });

  let selectedStory = $derived(stories.find(s => s.id === selectedStoryId) || stories[0]);

  let filteredStories = $derived.by(() => {
    if (!searchQuery.trim()) return stories;
    const q = searchQuery.toLowerCase();
    return stories.filter(s =>
      s.title.toLowerCase().includes(q) ||
      s.id.toLowerCase().includes(q) ||
      (s.tags && s.tags.toLowerCase().includes(q))
    );
  });

  let currentTasks = $derived(
    selectedStory ? (tasksByStory[selectedStory.id] || []) : []
  );

  let totalSp = $derived(stories.reduce((acc, s) => acc + (s.story_points || 0), 0));

  /** El Tech Lead solo desglosa historias en backlog o ready; las que ya avanzaron no se planifican. */
  function isPlannable(s: Story): boolean {
    return ['backlog', 'ready'].includes(s.status);
  }

  let storiesWithTasksCount = $derived.by(() => {
    return stories.filter(s => (tasksByStory[s.id] || []).length > 0 || !isPlannable(s)).length;
  });

  let allCompleted = $derived(
    stories.length > 0 && storiesWithTasksCount >= stories.length
  );

  // Parse acceptance criteria into list items
  let parsedCriteria = $derived.by(() => {
    if (!selectedStory) return [];
    const raw = selectedStory.acceptance_criteria || selectedStory.description || '';
    return raw
      .split('\n')
      .map(line => line.trim())
      .filter(line => line.length > 0 && (line.startsWith('-') || line.startsWith('*') || /^\d+\./.test(line) || line.toLowerCase().includes('dado') || line.toLowerCase().includes('criterio') || line.toLowerCase().includes('dod')))
      .map(line => line.replace(/^[-*\d.]+\s*/, ''));
  });

  async function handleAddTask() {
    if (!newTaskTitle.trim() || !selectedStory) return;

    try {
      const res = await fetch(`/api/stories/${selectedStory.id}/tasks`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          title: newTaskTitle.trim(),
          assigned_agent_id: newTaskAgentId || selectedStory.assigned_agent_id || undefined,
        }),
      });

      if (res.ok) {
        newTaskTitle = '';
        onTasksUpdated();
      }
    } catch (e) {
      console.error('Error adding task:', e);
    }
  }

  async function handleDeleteTask(taskId: string) {
    try {
      const res = await fetch(`/api/tasks/${taskId}`, { method: 'DELETE' });
      if (res.ok) {
        onTasksUpdated();
      }
    } catch (e) {
      console.error('Error deleting task:', e);
    }
  }

  async function handleStatusChange(storyId: string, nextStatus: string) {
    try {
      const res = await fetch(`/api/stories/${storyId}`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ status: nextStatus }),
      });
      if (res.ok) {
        onTasksUpdated();
      }
    } catch (e) {
      console.error('Error updating story status:', e);
    }
  }

  // Sprint Planning por el agente Tech Lead (lee el código y desglosa con su contexto).
  // Se ejecuta en el servidor en segundo plano; el resultado llega por SSE.
  let planningIds = $state<Set<string>>(new Set());
  let planningNotice = $state<{ kind: 'ok' | 'error'; text: string; bulk?: boolean } | null>(null);

  function setPlanning(ids: string[], on: boolean) {
    const next = new Set(planningIds);
    ids.forEach(id => (on ? next.add(id) : next.delete(id)));
    planningIds = next;
  }

  async function generateTasksForStory(story: Story) {
    planningNotice = null;
    try {
      const res = await fetch(`/api/stories/${encodeURIComponent(story.id)}/plan`, { method: 'POST' });
      if (res.status === 409) {
        // Motivo concreto: ya tiene tareas, espera a otra historia, ya está en cola…
        planningNotice = { kind: 'error', text: await res.text() };
        return;
      }
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      setPlanning([story.id], true);
      planningNotice = { kind: 'ok', text: 'En cola: el Tech Lead la planificará sobre la rama del sprint. Las tareas aparecerán aquí al terminar.' };
    } catch (e) {
      planningNotice = { kind: 'error', text: `No se pudo pedir el desglose: ${e instanceof Error ? e.message : e}` };
    }
  }

  async function handleBulkBreakdown() {
    if (!sprint?.id) return;
    planningNotice = null;
    try {
      const res = await fetch(`/api/sprints/${encodeURIComponent(sprint.id)}/plan`, { method: 'POST' });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const { queued, skipped } = await res.json() as { queued: string[]; skipped: { title: string; reason: string }[] };
      setPlanning(queued, true);
      const parts: string[] = [];
      parts.push(queued.length
        ? `El Tech Lead planificará ${queued.length} ${queued.length === 1 ? 'historia' : 'historias'}, de una en una.`
        : 'No hay historias que se puedan planificar ahora.');
      if (skipped.length) {
        parts.push(`${skipped.length} quedan para después: ${skipped.slice(0, 4).map(s => `${s.title.split(':')[0]} (${s.reason})`).join('; ')}${skipped.length > 4 ? '…' : ''}. Las bloqueadas las planifica el runner cuando se desbloqueen.`);
      }
      planningNotice = { kind: 'ok', text: parts.join(' '), bulk: true };
    } catch (e) {
      planningNotice = { kind: 'error', text: `No se pudo pedir el desglose: ${e instanceof Error ? e.message : e}`, bulk: true };
    }
  }

  $effect(() => onEvent('daemon_activity', (e: MessageEvent) => {
    try {
      const p = JSON.parse(e.data).payload;
      if (!p?.story_id || !['tasks_planned', 'planning_failed'].includes(p.event_type)) return;
      setPlanning([p.story_id], false);
      if (p.event_type === 'planning_failed') planningNotice = { kind: 'error', text: p.message };
      onTasksUpdated();
    } catch {}
  }));

  // Dependencias (orden de ejecución dentro del sprint)
  interface DependencyView {
    id: string;
    prerequisite_story_id: string;
    prerequisite_title: string;
    prerequisite_status: string;
    dependent_story_id: string;
    dependent_title: string;
    condition_kind: string;
  }
  let dependencies = $state<DependencyView[]>([]);
  let newPrereqId = $state('');
  let dependencyError = $state<string | null>(null);

  async function loadDependencies() {
    if (!currentProject?.id) return;
    try {
      const res = await fetch(`/api/projects/${encodeURIComponent(currentProject.id)}/dependencies`);
      dependencies = res.ok ? await res.json() : [];
    } catch {
      dependencies = [];
    }
  }
  $effect(() => {
    if (currentProject?.id) loadDependencies();
  });
  $effect(() => {
    const offA = onEvent('dependency_added', () => loadDependencies());
    const offB = onEvent('dependency_removed', () => loadDependencies());
    return () => { offA(); offB(); };
  });

  async function addPrerequisite() {
    if (!selectedStory || !newPrereqId) return;
    dependencyError = null;
    const res = await fetch(`/api/projects/${encodeURIComponent(currentProject.id)}/dependencies`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ prerequisite_story_id: newPrereqId, dependent_story_id: selectedStory.id }),
    });
    if (!res.ok) {
      dependencyError = (await res.text()) || `HTTP ${res.status}`;
      return;
    }
    newPrereqId = '';
    loadDependencies();
  }

  async function removeDependency(id: string) {
    dependencyError = null;
    const res = await fetch(`/api/projects/${encodeURIComponent(currentProject.id)}/dependencies/${encodeURIComponent(id)}`, { method: 'DELETE' });
    if (!res.ok) dependencyError = `No se pudo quitar (HTTP ${res.status})`;
    loadDependencies();
  }

  function addDiscussionComment(storyId: string, author: string, role: string, content: string) {
    const list = technicalDiscussions[storyId] || [];
    const newMsg: TechMessage = {
      id: `msg-${Date.now()}-${Math.random().toString(36).substr(2, 4)}`,
      author,
      role,
      content,
      timestamp: new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }),
    };
    technicalDiscussions = {
      ...technicalDiscussions,
      [storyId]: [...list, newMsg],
    };
  }

  function handlePostComment() {
    if (!newCommentText.trim() || !selectedStory) return;
    addDiscussionComment(selectedStory.id, 'Product Owner', 'po', newCommentText.trim());
    newCommentText = '';
  }

  function consultQA() {
    if (!selectedStory) return;
    addDiscussionComment(selectedStory.id, 'Product Owner', 'po', '¿Qué casos borde o escenarios de prueba debemos contemplar en estas tareas técnicas?');
    setTimeout(() => {
      addDiscussionComment(
        selectedStory.id,
        'QA Auditor (EGM)',
        'qa',
        `🐟 Para '${selectedStory.title}', aseguramos verificar: 1) Comportamiento sin conexión o en caída de red, 2) Mocking estricto en pruebas unitarias sin dependencias externas vivas, 3) Cobertura de Criterios de Aceptación al 100%. Tarea T3 lista para auditar.`
      );
    }, 600);
  }

  function consultArchitect() {
    if (!selectedStory) return;
    addDiscussionComment(selectedStory.id, 'Product Owner', 'po', '¿Hay restricciones arquitectónicas o patrones a seguir en esta historia?');
    setTimeout(() => {
      addDiscussionComment(
        selectedStory.id,
        'Arquitecto de Solución',
        'architect',
        `🏛️ Para '${selectedStory.title}', respetemos la separación estricta de responsabilidades (Clean Architecture / Protocol-oriented en iOS). Eviten acoplamiento entre UI y red; mantengan las interfaces testeables.`
      );
    }, 600);
  }

  function selectNextStory() {
    const currentIndex = stories.findIndex(s => s.id === selectedStoryId);
    if (currentIndex >= 0 && currentIndex < stories.length - 1) {
      selectedStoryId = stories[currentIndex + 1].id;
    }
  }

  function selectPrevStory() {
    const currentIndex = stories.findIndex(s => s.id === selectedStoryId);
    if (currentIndex > 0) {
      selectedStoryId = stories[currentIndex - 1].id;
    }
  }
</script>

<div class="flex-1 flex flex-col gap-3 min-h-0 overflow-hidden">
  <!-- Top Ceremony Header -->
  <div class="bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-xl p-4 flex flex-wrap items-center justify-between gap-3 shadow-xs">
    <div class="flex items-center gap-3">
      <div class="p-2.5 rounded-xl bg-amber-500/15 text-amber-400 border border-amber-500/30">
        <Layers size={22} />
      </div>
      <div>
        <div class="flex items-center gap-2">
          <h2 class="font-bold text-base text-[var(--text-primary)]">
            Sprint Planning — {sprint?.name || 'Sprint 1'}
          </h2>
          <span class="text-[10px] font-mono uppercase px-2 py-0.5 rounded-full bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold border border-[var(--border-subtle)]">
            {currentProject?.name}
          </span>
        </div>
        <p class="text-xs text-[var(--text-muted)] mt-0.5">
          Ceremonia de Desglose Técnico: Acordar subtareas de ingeniería (DoD) y alinear arquitectura antes de codificar.
        </p>
      </div>
    </div>

    <!-- Ceremony Progress KPIs & Bulk Action -->
    <div class="flex items-center gap-3">
      <div class="text-right hidden sm:block">
        <div class="text-xs font-bold text-[var(--text-primary)]">
          {storiesWithTasksCount} de {stories.length} historias listas
        </div>
        <div class="text-[10px] text-[var(--text-muted)]">
          {totalSp} Story Points comprometidos
        </div>
      </div>

      {#if !allCompleted}
        <button
          onclick={handleBulkBreakdown}
          disabled={planningIds.size > 0}
          class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-amber-500 hover:bg-amber-400 text-black font-bold text-xs cursor-pointer shadow-xs transition-all disabled:opacity-50"
          title="El agente Tech Lead desglosa, una por una, las historias desbloqueadas sin tareas. Las bloqueadas se planifican cuando se desbloquean."
        >
          <Sparkles size={14} class={planningIds.size > 0 ? 'animate-spin' : ''} />
          <span>{planningIds.size > 0 ? `Tech Lead planificando (${planningIds.size})…` : 'Pedir desglose al Tech Lead'}</span>
        </button>
      {:else}
        <button
          onclick={() => onNavigate('board')}
          class="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-black font-bold text-xs cursor-pointer shadow-xs transition-all"
        >
          <CheckCircle2 size={14} />
          <span>Planning Listo • Ir al Tablero</span>
        </button>
      {/if}
    </div>
  </div>

  {#if planningNotice?.bulk}
    <div class="p-2 rounded-lg text-[11px] border {planningNotice.kind === 'error' ? 'border-rose-500/40 bg-rose-500/10 text-rose-200' : 'border-emerald-500/30 bg-emerald-500/10 text-emerald-200'}">
      {planningNotice.text}
    </div>
  {/if}

  <!-- Main 2-Column Planning Studio -->
  <div class="flex-1 grid grid-cols-1 lg:grid-cols-12 gap-3 min-h-0 overflow-hidden">
    
    <!-- Left Column: Stories in Sprint (col-span-4) -->
    <div class="lg:col-span-4 bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-xl flex flex-col min-h-0 overflow-hidden shadow-xs">
      <!-- Search & Stories Filter Header -->
      <div class="p-3 border-b border-[var(--border-subtle)] space-y-2">
        <div class="flex items-center justify-between text-xs font-bold text-[var(--text-primary)]">
          <span>Historias del Sprint ({stories.length})</span>
          <span class="text-[11px] font-mono text-[var(--card-id-color)]">{totalSp} SP</span>
        </div>
        <div class="relative">
          <Search size={13} class="absolute left-2.5 top-1/2 -translate-y-1/2 text-[var(--text-muted)] pointer-events-none" />
          <input
            type="text"
            bind:value={searchQuery}
            placeholder="Filtrar historias..."
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg pl-8 pr-3 py-1 text-xs text-[var(--text-primary)] placeholder-[var(--text-muted)] focus:outline-none focus:border-[var(--accent-cyan)]"
          />
        </div>
      </div>

      <!-- Stories Scrollable List -->
      <div class="flex-1 overflow-y-auto p-2 space-y-1.5">
        {#if filteredStories.length === 0}
          <div class="p-8 text-center text-xs text-[var(--text-muted)]">
            No se encontraron historias en este sprint.
          </div>
        {:else}
          {#each filteredStories as story (story.id)}
            {@const tasks = tasksByStory[story.id] || []}
            {@const isSelected = selectedStory?.id === story.id}
            {@const hasTasks = tasks.length > 0}

            <button
              onclick={() => (selectedStoryId = story.id)}
              class="w-full text-left p-2.5 rounded-lg border transition-all cursor-pointer flex items-start justify-between gap-2 {
                isSelected
                  ? 'bg-[var(--accent-cyan-bg)] border-[var(--accent-cyan)] shadow-xs'
                  : 'bg-[var(--bg-subtle)] border-[var(--border-subtle)] hover:border-[var(--border-bright)]'
              }"
            >
              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-1.5 mb-1">
                  <span class="text-[10px] font-mono font-bold text-[var(--card-id-color)] px-1.5 py-0.2 rounded bg-black/20">
                    {story.id}
                  </span>
                  <span class="text-[10px] font-bold px-1.5 py-0.2 rounded bg-zinc-800 text-zinc-300">
                    {story.story_points} SP
                  </span>
                  <span class="text-[9px] uppercase px-1.5 py-0.2 rounded font-semibold {
                    story.status === 'ready' ? 'bg-emerald-500/20 text-emerald-300' :
                    story.status === 'in_progress' ? 'bg-cyan-500/20 text-cyan-300' :
                    'bg-zinc-800 text-zinc-400'
                  }">
                    {story.status}
                  </span>
                </div>
                <div class="text-xs font-semibold text-[var(--text-primary)] truncate" title={story.title}>
                  {story.title}
                </div>
              </div>

              <!-- Task Count Status Pill -->
              <div class="shrink-0 mt-0.5">
                {#if hasTasks}
                  <span class="text-[10px] font-bold px-2 py-0.5 rounded-full bg-emerald-500/20 text-emerald-400 border border-emerald-500/30 flex items-center gap-1">
                    <Check size={10} />
                    <span>{tasks.length} DoD</span>
                  </span>
                {:else}
                  <span class="text-[10px] font-bold px-2 py-0.5 rounded-full bg-amber-500/20 text-amber-400 border border-amber-500/30 flex items-center gap-1 animate-pulse">
                    <AlertTriangle size={10} />
                    <span>0 tareas</span>
                  </span>
                {/if}
              </div>
            </button>
          {/each}
        {/if}
      </div>
    </div>

    <!-- Right Column: Focused Technical Breakdown Studio (col-span-8) -->
    {#if selectedStory}
      <div class="lg:col-span-8 bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-xl flex flex-col min-h-0 overflow-hidden shadow-xs">
        
        <!-- Story Title & Navigation Banner -->
        <div class="p-3.5 border-b border-[var(--border-subtle)] bg-[var(--bg-subtle)] flex items-center justify-between gap-3">
          <div class="min-w-0">
            <div class="flex items-center gap-2 mb-1">
              <span class="text-xs font-mono font-bold text-[var(--card-id-color)] px-2 py-0.5 rounded bg-black/20 border border-[var(--border-subtle)]">
                {selectedStory.id}
              </span>
              <span class="text-xs font-bold text-amber-400 bg-amber-500/10 px-2 py-0.5 rounded border border-amber-500/20">
                {selectedStory.story_points} Story Points
              </span>
              {#if selectedStory.assigned_agent_id}
                {@const devAgent = agents.find(a => a.id === selectedStory.assigned_agent_id)}
                <span class="text-xs text-[var(--text-muted)] flex items-center gap-1">
                  <Bot size={12} class="text-cyan-400" />
                  <span>{devAgent ? devAgent.name : selectedStory.assigned_agent_id}</span>
                </span>
              {/if}
            </div>
            <h3 class="text-sm font-bold text-[var(--text-primary)] truncate" title={selectedStory.title}>
              {selectedStory.title}
            </h3>
          </div>

          <!-- Quick Navigation -->
          <div class="flex items-center gap-1 shrink-0">
            <button
              onclick={selectPrevStory}
              class="p-1.5 rounded-lg border border-[var(--border-subtle)] hover:bg-[var(--bg-card)] text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
              title="Historia anterior"
            >
              <ArrowLeft size={14} />
            </button>
            <button
              onclick={selectNextStory}
              class="p-1.5 rounded-lg border border-[var(--border-subtle)] hover:bg-[var(--bg-card)] text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
              title="Siguiente historia"
            >
              <ArrowRight size={14} />
            </button>
          </div>
        </div>

        <!-- Scrollable Workspace Body -->
        <div class="flex-1 overflow-y-auto p-4 space-y-4">
          
          <!-- Section 1: Criterios de Aceptación (DoD Funcional) -->
          <div class="p-3.5 rounded-xl border border-[var(--border-subtle)] bg-black/20 space-y-2">
            <div class="text-xs font-bold uppercase tracking-wider text-[var(--text-muted)] flex items-center gap-1.5">
              <ShieldCheck size={14} class="text-emerald-400" />
              <span>Criterios de Aceptación (Definición de Hecho - DoD)</span>
            </div>

            {#if parsedCriteria.length > 0}
              <ul class="space-y-1.5">
                {#each parsedCriteria as crit}
                  <li class="text-xs text-[var(--text-secondary)] flex items-start gap-2">
                    <CheckCircle2 size={13} class="text-emerald-400 shrink-0 mt-0.5" />
                    <span>{crit}</span>
                  </li>
                {/each}
              </ul>
            {:else}
              <div class="text-xs text-[var(--text-secondary)] leading-relaxed whitespace-pre-wrap font-sans">
                {selectedStory.acceptance_criteria || selectedStory.description || 'Sin criterios de aceptación especificados.'}
              </div>
            {/if}
          </div>

          <!-- Section 2: Technical Task Breakdown (DoD de Ingeniería) -->
          <div class="space-y-3">
            <div class="flex items-center justify-between">
              <div class="flex items-center gap-2">
                <FileCode size={15} class="text-cyan-400" />
                <h4 class="font-bold text-xs text-[var(--text-primary)] uppercase tracking-wider">
                  Subtareas Técnicas de Ingeniería ({currentTasks.length})
                </h4>
              </div>
            </div>

            {#if planningNotice && !planningNotice.bulk}
              <div class="p-2 rounded-lg text-[11px] border {planningNotice.kind === 'error' ? 'border-rose-500/40 bg-rose-500/10 text-rose-200' : 'border-emerald-500/30 bg-emerald-500/10 text-emerald-200'}">
                {planningNotice.text}
              </div>
            {/if}

            <!-- Tasks List -->
            <div class="space-y-2">
              {#if currentTasks.length === 0 && !isPlannable(selectedStory)}
                <div class="p-6 rounded-xl border border-dashed border-[var(--border-subtle)] text-center space-y-1 bg-[var(--bg-subtle)]/50">
                  <div class="text-xs text-[var(--text-secondary)] font-medium">
                    Esta historia ya pasó de planificación: está en <strong>{selectedStory.status}</strong> sin tareas técnicas.
                  </div>
                  <div class="text-[10px] text-[var(--text-muted)]">
                    El Tech Lead solo desglosa historias en backlog o ready. Si necesitas tareas, añádelas a mano abajo, o devuélvela a ready desde el tablero.
                  </div>
                </div>
              {:else if currentTasks.length === 0}
                <div class="p-6 rounded-xl border border-dashed border-[var(--border-subtle)] text-center space-y-2 bg-[var(--bg-subtle)]/50">
                  <div class="text-xs text-[var(--text-muted)] font-medium">
                    Esta historia aún no tiene tareas técnicas desglosadas.
                  </div>
                  <button
                    onclick={() => generateTasksForStory(selectedStory)}
                    disabled={planningIds.has(selectedStory.id)}
                    class="px-3 py-1.5 text-xs font-bold rounded-lg bg-amber-500 text-black hover:bg-amber-400 transition-colors cursor-pointer inline-flex items-center gap-1.5 disabled:opacity-60"
                  >
                    <Sparkles size={13} class={planningIds.has(selectedStory.id) ? 'animate-spin' : ''} />
                    <span>{planningIds.has(selectedStory.id) ? 'El Tech Lead está leyendo el código y planificando…' : 'Pedir desglose al Tech Lead'}</span>
                  </button>
                  <div class="text-[10px] text-[var(--text-muted)]">
                    Lee la historia, los criterios, los invariantes y el código del repo, y propone las tareas. Lo que no es trabajo del desarrollador queda registrado aparte.
                  </div>
                </div>
              {:else}
                {#each currentTasks as task (task.id)}
                  <div class="p-2.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] flex items-center justify-between gap-3 group hover:border-[var(--border-bright)] transition-colors">
                    <div class="flex items-center gap-2.5 min-w-0 flex-1">
                      <div class="w-2 h-2 rounded-full {
                        task.status === 'done' ? 'bg-emerald-400' :
                        task.status === 'in_progress' ? 'bg-cyan-400 animate-pulse' :
                        'bg-zinc-600'
                      }"></div>
                      <span class="text-xs font-medium text-[var(--text-primary)] truncate" title={task.title}>
                        {task.title}
                      </span>
                    </div>

                    <div class="flex items-center gap-2 shrink-0">
                      {#if task.assigned_agent_id}
                        {@const devAgent = agents.find(a => a.id === task.assigned_agent_id)}
                        <span class="text-[10px] font-mono text-[var(--text-muted)] bg-black/20 px-1.5 py-0.5 rounded">
                          {devAgent ? devAgent.name : task.assigned_agent_id}
                        </span>
                      {/if}

                      <button
                        onclick={() => handleDeleteTask(task.id)}
                        class="p-1 rounded text-[var(--text-muted)] hover:text-rose-400 hover:bg-rose-500/10 cursor-pointer transition-colors opacity-0 group-hover:opacity-100"
                        title="Eliminar tarea"
                      >
                        <Trash2 size={13} />
                      </button>
                    </div>
                  </div>
                {/each}
              {/if}
            </div>

            <!-- Add Task Form -->
            <div class="flex items-center gap-2 pt-1">
              <input
                type="text"
                bind:value={newTaskTitle}
                onkeydown={(e) => { if (e.key === 'Enter') handleAddTask(); }}
                placeholder="Agregar subtarea técnica (ej. 'T4. Configurar protocolo de transporte y test mock')..."
                class="flex-1 bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-1.5 text-xs text-[var(--text-primary)] placeholder-[var(--text-muted)] focus:outline-none focus:border-[var(--accent-cyan)]"
              />
              <select
                bind:value={newTaskAgentId}
                class="bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
              >
                <option value="">(Asignado por defecto)</option>
                {#each agents as agent}
                  <option value={agent.id}>{agent.name} ({agent.role})</option>
                {/each}
              </select>
              <button
                onclick={handleAddTask}
                disabled={!newTaskTitle.trim()}
                class="px-3 py-1.5 rounded-lg bg-[var(--btn-primary-bg)] text-[var(--btn-primary-text)] text-xs font-bold flex items-center gap-1 cursor-pointer disabled:opacity-40"
              >
                <Plus size={14} />
                <span>Agregar</span>
              </button>
            </div>
          </div>

          <!-- Dependencias de la historia (orden de ejecución) -->
          {#if selectedStory}
            {@const waitsFor = dependencies.filter(d => d.dependent_story_id === selectedStory.id)}
            {@const blocks = dependencies.filter(d => d.prerequisite_story_id === selectedStory.id)}
            <section class="space-y-2 select-text">
              <h4 class="text-xs font-bold text-[var(--text-primary)]">Dependencias</h4>
              <div class="grid md:grid-cols-2 gap-3 text-xs">
                <div class="space-y-1.5">
                  <div class="text-[10px] uppercase tracking-wide text-[var(--text-muted)]">Espera a ({waitsFor.length})</div>
                  {#each waitsFor as d (d.id)}
                    <div class="flex items-center justify-between gap-2 p-2 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
                      <span class="truncate" title={d.prerequisite_title}>
                        <span class="font-mono text-[10px] text-[var(--text-muted)]">{d.prerequisite_status}</span> {d.prerequisite_title}
                      </span>
                      <button type="button" onclick={() => removeDependency(d.id)} class="shrink-0 text-[var(--text-muted)] hover:text-rose-300 cursor-pointer" title="Quitar dependencia">✕</button>
                    </div>
                  {:else}
                    <div class="text-[var(--text-muted)]">No espera a ninguna historia.</div>
                  {/each}
                  <div class="flex gap-1.5">
                    <select bind:value={newPrereqId} class="flex-1 min-w-0 bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-md px-2 py-1 text-[11px] text-[var(--text-primary)]">
                      <option value="">Añadir historia que debe terminar antes…</option>
                      {#each stories.filter(s => s.id !== selectedStory.id && !waitsFor.some(d => d.prerequisite_story_id === s.id)) as s (s.id)}
                        <option value={s.id}>{s.title}</option>
                      {/each}
                    </select>
                    <button type="button" onclick={addPrerequisite} disabled={!newPrereqId} class="px-2.5 py-1 rounded-md btn-primary text-[11px] font-semibold cursor-pointer disabled:opacity-50">Añadir</button>
                  </div>
                </div>
                <div class="space-y-1.5">
                  <div class="text-[10px] uppercase tracking-wide text-[var(--text-muted)]">Bloquea a ({blocks.length})</div>
                  {#each blocks as d (d.id)}
                    <div class="flex items-center justify-between gap-2 p-2 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
                      <span class="truncate" title={d.dependent_title}>{d.dependent_title}</span>
                      <button type="button" onclick={() => removeDependency(d.id)} class="shrink-0 text-[var(--text-muted)] hover:text-rose-300 cursor-pointer" title="Quitar dependencia">✕</button>
                    </div>
                  {:else}
                    <div class="text-[var(--text-muted)]">Ninguna historia espera a esta.</div>
                  {/each}
                </div>
              </div>
              {#if dependencyError}
                <p class="text-[11px] text-rose-300" role="alert">{dependencyError}</p>
              {/if}
              <p class="text-[10px] text-[var(--text-muted)]">Una historia no arranca hasta que las que espera lleguen a Review o Done. Los ciclos se rechazan.</p>
            </section>
          {/if}

          <!-- Section 3: Focused Technical Discussion (Debate Técnico de la Historia) -->
          <div class="p-3.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/70 space-y-3">
            <div class="flex items-center justify-between">
              <div class="flex items-center gap-2">
                <MessageSquare size={14} class="text-amber-400" />
                <h4 class="font-bold text-xs text-[var(--text-primary)] uppercase tracking-wider">
                  Debate Técnico & Dudas de Ingeniería
                </h4>
              </div>

              <!-- Quick Consultation Triggers -->
              <div class="flex items-center gap-1.5">
                <button
                  onclick={consultQA}
                  class="text-[10px] font-bold px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-300 border border-emerald-500/30 hover:bg-emerald-500/25 cursor-pointer transition-colors"
                  title="Pedir validación de riesgos de prueba a QA"
                >
                  🐟 Consultar a QA
                </button>
                <button
                  onclick={consultArchitect}
                  class="text-[10px] font-bold px-2 py-0.5 rounded bg-cyan-500/15 text-cyan-300 border border-cyan-500/30 hover:bg-cyan-500/25 cursor-pointer transition-colors"
                  title="Pedir directriz de arquitectura al Arquitecto"
                >
                  🏛️ Consultar Arquitecto
                </button>
              </div>
            </div>

            <!-- Messages Stream -->
            <div class="space-y-2 max-h-48 overflow-y-auto pr-1">
              {#if (technicalDiscussions[selectedStory.id] || []).length === 0}
                <div class="text-center py-4 text-xs text-[var(--text-muted)] italic">
                  No hay dudas técnicas registradas para esta historia. Consulta a los agentes o escribe una nota técnica.
                </div>
              {:else}
                {#each technicalDiscussions[selectedStory.id] as msg (msg.id)}
                  <div class="p-2 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] text-xs space-y-1">
                    <div class="flex items-center justify-between">
                      <div class="flex items-center gap-1.5 font-bold">
                        <span class="text-[11px] {
                          msg.role === 'qa' ? 'text-emerald-400' :
                          msg.role === 'architect' ? 'text-cyan-400' :
                          'text-amber-400'
                        }">
                          {msg.author}
                        </span>
                        <span class="text-[9px] font-mono uppercase px-1 py-0.1 rounded bg-black/20 text-[var(--text-muted)]">
                          {msg.role}
                        </span>
                      </div>
                      <span class="text-[10px] text-[var(--text-muted)]">{msg.timestamp}</span>
                    </div>
                    <div class="text-[var(--text-secondary)] text-[11px] leading-relaxed">
                      {msg.content}
                    </div>
                  </div>
                {/each}
              {/if}
            </div>

            <!-- Post Comment Input -->
            <div class="flex items-center gap-2 pt-1 border-t border-[var(--border-subtle)]/60">
              <input
                type="text"
                bind:value={newCommentText}
                onkeydown={(e) => { if (e.key === 'Enter') handlePostComment(); }}
                placeholder="Escribe una instrucción, duda técnica o aclaración para el equipo..."
                class="flex-1 bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-3 py-1.5 text-xs text-[var(--text-primary)] placeholder-[var(--text-muted)] focus:outline-none focus:border-[var(--accent-cyan)]"
              />
              <button
                onclick={handlePostComment}
                disabled={!newCommentText.trim()}
                class="p-1.5 rounded-lg bg-[var(--btn-primary-bg)] text-[var(--btn-primary-text)] cursor-pointer disabled:opacity-40"
                title="Enviar comentario"
              >
                <Send size={13} />
              </button>
            </div>
          </div>

        </div>

        <!-- Sticky Footer Action -->
        <div class="p-3 border-t border-[var(--border-subtle)] bg-[var(--bg-subtle)] flex items-center justify-between gap-3">
          <div class="text-xs text-[var(--text-muted)] flex items-center gap-2">
            {#if currentTasks.length > 0}
              <span class="text-emerald-400 font-bold flex items-center gap-1">
                <CheckCircle2 size={13} />
                <span>{currentTasks.length} tareas acordadas</span>
              </span>
            {:else}
              <span class="text-amber-400 font-bold flex items-center gap-1">
                <AlertTriangle size={13} />
                <span>Pendiente de desglose</span>
              </span>
            {/if}
          </div>

          <div class="flex items-center gap-2">
            {#if selectedStory.status !== 'ready'}
              <button
                onclick={() => handleStatusChange(selectedStory.id, 'ready')}
                class="px-3 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-black font-bold text-xs cursor-pointer shadow-xs transition-colors flex items-center gap-1.5"
              >
                <Check size={13} />
                <span>Confirmar DoD y Marcar 'Ready'</span>
              </button>
            {:else}
              <span class="text-xs text-emerald-400 font-bold px-2.5 py-1 rounded bg-emerald-500/10 border border-emerald-500/20">
                ✓ Historia en estado Ready
              </span>
            {/if}

            <button
              onclick={selectNextStory}
              class="px-3 py-1.5 rounded-lg border border-[var(--border-subtle)] hover:bg-[var(--bg-card)] text-xs font-semibold text-[var(--text-primary)] cursor-pointer transition-colors flex items-center gap-1"
            >
              <span>Siguiente</span>
              <ArrowRight size={13} />
            </button>
          </div>
        </div>

      </div>
    {/if}
  </div>
</div>
