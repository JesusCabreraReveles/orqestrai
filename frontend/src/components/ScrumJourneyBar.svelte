<script lang="ts">
  import { rework } from '../rework.svelte';
  import type { Project, Agent, Sprint, Story, Task } from '../types';
  import {
    FolderGit2,
    Bot,
    MessagesSquare,
    Layers,
    Play,
    CheckCircle2,
    Circle,
    Clock,
    AlertCircle,
    ArrowRight,
    ChevronDown,
    ChevronUp,
    Sparkles,
    Kanban,
    CheckSquare,
    RotateCcw
  } from 'lucide-svelte';

  interface Props {
    currentProject: Project;
    agents: Agent[];
    sprint: Sprint;
    stories: Story[];
    tasksByStory: Record<string, Task[]>;
    activeView: string;
    onNavigate: (view: string) => void;
  }

  let {
    currentProject,
    agents = [],
    sprint,
    stories = [],
    tasksByStory = {},
    activeView = 'board',
    onNavigate = () => {},
  }: Props = $props();

  // Derived metrics for the steps
  let totalStories = $derived(stories.length);
  let totalSp = $derived(stories.reduce((acc, s) => acc + (s.story_points || 0), 0));

  // Una historia ya no necesita planificación si tiene tareas o si ya pasó de backlog/ready
  // (en curso, QA, review o hecha): el Tech Lead solo desglosa historias en backlog o ready.
  let storiesWithTasksCount = $derived.by(() => {
    return stories.filter(s => {
      const list = tasksByStory[s.id] || [];
      return list.length > 0 || !['backlog', 'ready'].includes(s.status);
    }).length;
  });

  let completedStoriesCount = $derived.by(() => {
    return stories.filter(s => s.status === 'done').length;
  });

  // Step 1: Project setup
  let isStep1Complete = $derived(Boolean(currentProject?.id));

  // Step 2: Agents
  let isStep2Complete = $derived(agents.length >= 2);

  // Step 3: Refinement
  let isStep3Complete = $derived(totalStories > 0 && totalSp > 0);

  // Step 4: Sprint Planning (Technical Breakdown)
  let isStep4Complete = $derived(totalStories > 0 && storiesWithTasksCount >= totalStories);
  let isStep4InProgress = $derived(totalStories > 0 && storiesWithTasksCount > 0 && storiesWithTasksCount < totalStories);

  // Step 5: Execution & Retrabajo (OAI-S1534)
  // Retrabajo = historias del sprint rechazadas por el PO que aún están en corrección
  // (al volver a 'ready' tras una observación cuentan desde ese momento, no solo en 'in_progress').
  let reworkStoriesCount = $derived(
    stories.filter(s => rework.byStory[s.id]?.state === 'in_correction').length
  );
  let isStep5Rework = $derived(reworkStoriesCount > 0);
  let isStep5Active = $derived(sprint?.status === 'active' && totalStories > 0);
  let isStep5Complete = $derived(totalStories > 0 && stories.every(s => s.status === 'done'));

  // Step 6: Sprint Review & PO Sign-off
  let reviewStoriesCount = $derived(stories.filter(s => s.status === 'review' || s.status === 'qa').length);
  let isStep6Complete = $derived(totalStories > 0 && completedStoriesCount === totalStories);
  let isStep6Active = $derived(reviewStoriesCount > 0 || isStep6Complete);

  // Determine current active step
  let currentStepIndex = $derived.by(() => {
    if (!isStep1Complete) return 1;
    if (!isStep2Complete) return 2;
    if (!isStep3Complete) return 3;
    if (!isStep4Complete) return 4;
    if (reviewStoriesCount > 0 || isStep6Complete) return 6;
    return 5;
  });

  // Hay acciones de ceremonia pendientes antes de ejecución (Agentes, Refinamiento o Planning)
  let hasPendingCeremony = $derived(currentStepIndex < 5);

  // Si no hay nada pendiente (Paso 5 o 6 en ejecución o revisión), colapsado por default
  let userManualExpanded = $state<boolean | null>(null);
  let isBannerExpanded = $derived(
    userManualExpanded !== null ? userManualExpanded : hasPendingCeremony
  );

  // Smart Action Recommendation
  let smartAction = $derived.by(() => {
    if (!isStep2Complete) {
      const isCurrent = activeView === 'agents';
      return {
        step: 2,
        title: isCurrent ? 'Configurando Agentes del Equipo' : 'Equipo incompleto',
        desc: isCurrent
          ? 'Estás en la vista de Agentes. Configura los roles clave (Scrum Master, Arquitecto, QA, Desarrollador/MCP).'
          : 'Configura los roles clave (Scrum Master, Arquitecto, QA, Desarrollador/MCP) para este proyecto.',
        buttonText: isCurrent ? 'Vista Actual' : 'Configurar Agentes',
        targetView: 'agents',
        severity: 'warning' as const,
        isCurrentView: isCurrent,
      };
    }
    if (!isStep3Complete) {
      const isCurrent = activeView === 'refinement';
      return {
        step: 3,
        title: isCurrent ? 'Refinando historias del Sprint' : 'Refinamiento pendiente',
        desc: isCurrent
          ? 'Estás en Refinement Studio. Haz clic en "+ Nueva Sesión" para iniciar el debate y desglosar historias para este sprint.'
          : 'El sprint no tiene historias estimadas. Inicia una sesión con el equipo en Refinement Studio.',
        buttonText: isCurrent ? 'Vista Actual' : 'Ir a Refinement Studio',
        targetView: 'refinement',
        severity: 'info' as const,
        isCurrentView: isCurrent,
      };
    }
    if (!isStep4Complete) {
      const isCurrent = activeView === 'planning';
      const pendingCount = totalStories - storiesWithTasksCount;
      return {
        step: 4,
        title: isCurrent
          ? `Sprint Planning en curso (${pendingCount} historia${pendingCount === 1 ? '' : 's'} sin tareas)`
          : `Sprint Planning pendiente (${pendingCount} historia${pendingCount === 1 ? '' : 's'} sin tareas técnicas)`,
        desc: isCurrent
          ? 'Estás en Sprint Planning. Desglosa los Criterios de Aceptación (DoD) de cada historia en tareas técnicas de ingeniería.'
          : 'Desglosa los Criterios de Aceptación (DoD) en tareas técnicas de ingeniería antes del desarrollo.',
        buttonText: isCurrent ? 'Vista Actual' : 'Abrir Sprint Planning',
        targetView: 'planning',
        severity: 'attention' as const,
        isCurrentView: isCurrent,
      };
    }
    if (sprint?.status !== 'active') {
      const isCurrent = activeView === 'board';
      return {
        step: 5,
        title: 'Sprint Planning completado',
        desc: `Todas las ${totalStories} historias tienen tareas técnicas listas (${totalSp} SP comprometidos). Inicia el sprint.`,
        buttonText: isCurrent ? 'Vista Actual' : 'Ver Sprint Board',
        targetView: 'board',
        severity: 'success' as const,
        isCurrentView: isCurrent,
      };
    }
    if (isStep6Complete) {
      const isCurrent = activeView === 'reviews';
      return {
        step: 6,
        title: '¡Sprint Concluido y Aprobado por el PO!',
        desc: `Todas las ${totalStories} historias fueron validadas y aceptadas en el incremento (${totalSp} SP). Listo para cerrar el sprint.`,
        buttonText: isCurrent ? 'Vista Actual' : 'Ver Sprint Review',
        targetView: 'reviews',
        severity: 'success' as const,
        isCurrentView: isCurrent,
      };
    }
    if (reviewStoriesCount > 0) {
      const isCurrent = activeView === 'reviews';
      return {
        step: 6,
        title: `Sprint Review disponible (${reviewStoriesCount} historia${reviewStoriesCount === 1 ? '' : 's'} listas para evaluar)`,
        desc: isCurrent
          ? 'Estás en Sprint Review. Utiliza la Guía de Evidencia para probar en tu celular o terminal y emitir tu veredicto de PO.'
          : `${reviewStoriesCount} historias terminaron su desarrollo y pasaron QA. Evalúa el incremento con tu Guía de Evidencia en Sprint Review.`,
        buttonText: isCurrent ? 'Vista Actual' : 'Ir a Sprint Review',
        targetView: 'reviews',
        severity: 'active' as const,
        isCurrentView: isCurrent,
      };
    }
    const isCurrent = activeView === 'board';
    return {
      step: 5,
      title: `${sprint?.name ? (sprint.name.toLowerCase().startsWith('sprint') ? sprint.name : `Sprint ${sprint.name}`) : 'Sprint 1'} en curso`,
      desc: `${completedStoriesCount} de ${totalStories} historias concluidas. ${stories.filter(s => s.status === 'in_progress').length} en desarrollo, ${reviewStoriesCount} en QA/Review.`,
      buttonText: isCurrent ? 'Vista Actual' : 'Ir al Tablero',
      targetView: 'board',
      severity: 'active' as const,
      isCurrentView: isCurrent,
    };
  });
</script>

<div class="bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-xl p-3 shadow-xs space-y-2.5">
  <!-- Top Stepper Bar -->
  <div class="flex items-center justify-between gap-1 sm:gap-2 overflow-x-auto pb-1 text-xs select-none">
    
    <!-- Step 1: Proyecto -->
    <button
      onclick={() => onNavigate('projects')}
      class="flex items-center gap-2 px-2.5 py-1.5 rounded-lg transition-colors cursor-pointer group shrink-0 {
        activeView === 'projects' ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold' : 'hover:bg-[var(--bg-subtle)] text-[var(--text-secondary)]'
      }"
      title="Paso 1: Repositorio y Configuración del Proyecto"
    >
      <div class="w-6 h-6 rounded-full flex items-center justify-center text-[11px] font-bold shrink-0 {
        isStep1Complete ? 'bg-emerald-500/20 text-emerald-400 border border-emerald-500/30' : 'bg-zinc-800 text-zinc-400'
      }">
        {#if isStep1Complete}
          <CheckCircle2 size={13} class="text-emerald-400" />
        {:else}
          1
        {/if}
      </div>
      <div class="text-left">
        <div class="font-semibold text-[11px] text-[var(--text-primary)]">1. Proyecto</div>
        <div class="text-[10px] text-[var(--text-muted)] truncate max-w-[100px]">{currentProject?.name || 'Configurar'}</div>
      </div>
    </button>

    <div class="h-px w-4 sm:w-6 bg-[var(--border-subtle)] shrink-0"></div>

    <!-- Step 2: Agentes -->
    <button
      onclick={() => onNavigate('agents')}
      class="flex items-center gap-2 px-2.5 py-1.5 rounded-lg transition-colors cursor-pointer group shrink-0 {
        activeView === 'agents' ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold' : 'hover:bg-[var(--bg-subtle)] text-[var(--text-secondary)]'
      }"
      title="Paso 2: Agentes del Proyecto"
    >
      <div class="w-6 h-6 rounded-full flex items-center justify-center text-[11px] font-bold shrink-0 {
        isStep2Complete ? 'bg-emerald-500/20 text-emerald-400 border border-emerald-500/30' : currentStepIndex === 2 ? 'bg-cyan-500/20 text-cyan-400 border border-cyan-500/30 animate-pulse' : 'bg-zinc-800 text-zinc-400'
      }">
        {#if isStep2Complete}
          <CheckCircle2 size={13} class="text-emerald-400" />
        {:else}
          2
        {/if}
      </div>
      <div class="text-left">
        <div class="font-semibold text-[11px] text-[var(--text-primary)]">2. Agentes</div>
        <div class="text-[10px] text-[var(--text-muted)]">{agents.length} configurados</div>
      </div>
    </button>

    <div class="h-px w-4 sm:w-6 bg-[var(--border-subtle)] shrink-0"></div>

    <!-- Step 3: Refinement -->
    <button
      onclick={() => onNavigate('refinement')}
      class="flex items-center gap-2 px-2.5 py-1.5 rounded-lg transition-colors cursor-pointer group shrink-0 {
        activeView === 'refinement' ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold' : 'hover:bg-[var(--bg-subtle)] text-[var(--text-secondary)]'
      }"
      title="Paso 3: Refinement Studio (Historias & Criterios)"
    >
      <div class="w-6 h-6 rounded-full flex items-center justify-center text-[11px] font-bold shrink-0 {
        isStep3Complete ? 'bg-emerald-500/20 text-emerald-400 border border-emerald-500/30' : currentStepIndex === 3 ? 'bg-cyan-500/20 text-cyan-400 border border-cyan-500/30 animate-pulse' : 'bg-zinc-800 text-zinc-400'
      }">
        {#if isStep3Complete}
          <CheckCircle2 size={13} class="text-emerald-400" />
        {:else}
          3
        {/if}
      </div>
      <div class="text-left">
        <div class="font-semibold text-[11px] text-[var(--text-primary)]">3. Refinement</div>
        <div class="text-[10px] text-[var(--text-muted)]">{totalStories} hist. ({totalSp} SP)</div>
      </div>
    </button>

    <div class="h-px w-4 sm:w-6 bg-[var(--border-subtle)] shrink-0"></div>

    <!-- Step 4: Sprint Planning (Technical Breakdown) -->
    <button
      onclick={() => onNavigate('planning')}
      class="flex items-center gap-2 px-2.5 py-1.5 rounded-lg transition-colors cursor-pointer group shrink-0 {
        activeView === 'planning' ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold' : 'hover:bg-[var(--bg-subtle)] text-[var(--text-secondary)]'
      }"
      title="Paso 4: Sprint Planning (Desglose de tareas DoD)"
    >
      <div class="w-6 h-6 rounded-full flex items-center justify-center text-[11px] font-bold shrink-0 {
        isStep4Complete
          ? 'bg-emerald-500/20 text-emerald-400 border border-emerald-500/30'
          : currentStepIndex === 4 || isStep4InProgress
            ? 'bg-amber-500/20 text-amber-400 border border-amber-500/40 animate-pulse'
            : 'bg-zinc-800 text-zinc-400'
      }">
        {#if isStep4Complete}
          <CheckCircle2 size={13} class="text-emerald-400" />
        {:else if isStep4InProgress}
          <Clock size={13} class="text-amber-400" />
        {:else}
          4
        {/if}
      </div>
      <div class="text-left">
        <div class="font-semibold text-[11px] text-[var(--text-primary)]">4. Planning</div>
        <div class="text-[10px] text-[var(--text-muted)]">
          {storiesWithTasksCount}/{totalStories} con tareas
        </div>
      </div>
    </button>

    <div class="h-px w-4 sm:w-6 bg-[var(--border-subtle)] shrink-0"></div>

    <!-- Step 5: Sprint Activo / Board (OAI-S1534: Ámbar si hay retrabajo) -->
    <button
      onclick={() => onNavigate('board')}
      class="flex items-center gap-2 px-2.5 py-1.5 rounded-lg transition-colors cursor-pointer group shrink-0 {
        activeView === 'board' ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold' : 'hover:bg-[var(--bg-subtle)] text-[var(--text-secondary)]'
      }"
      title="Paso 5: Tablero de Sprint en Ejecución"
    >
      <div class="w-6 h-6 rounded-full flex items-center justify-center text-[11px] font-bold shrink-0 {
        isStep5Rework
          ? 'bg-amber-500/25 text-amber-300 border border-amber-500/50 animate-pulse shadow-[0_0_10px_rgba(245,158,11,0.2)]'
          : isStep5Complete
          ? 'bg-emerald-500/20 text-emerald-400 border border-emerald-500/30'
          : isStep5Active
          ? 'bg-emerald-500/20 text-emerald-400 border border-emerald-500/30'
          : 'bg-zinc-800 text-zinc-400'
      }">
        {#if isStep5Rework}
          <RotateCcw size={12} class="text-amber-400" />
        {:else if isStep5Complete}
          <CheckCircle2 size={12} class="text-emerald-400" />
        {:else if isStep5Active}
          <Play size={12} class="text-emerald-400 fill-emerald-400" />
        {:else}
          5
        {/if}
      </div>
      <div class="text-left">
        <div class="font-semibold text-[11px] {isStep5Rework ? 'text-amber-300' : 'text-[var(--text-primary)]'}">
          5. {isStep5Rework ? 'Retrabajo' : isStep5Complete ? 'Ejecución completada' : 'En Ejecución'}
        </div>
        <div class="text-[10px] {isStep5Rework ? 'text-amber-400/90 font-semibold' : 'text-[var(--text-muted)]'}">
          {#if isStep5Rework}
            {reworkStoriesCount} {reworkStoriesCount === 1 ? 'historia en corrección' : 'historias en corrección'}
          {:else if isStep5Complete}
            {totalStories} de {totalStories} historias en done
          {:else}
            {sprint?.status === 'active' ? 'Sprint Activo' : 'Pendiente'}
          {/if}
        </div>
      </div>
    </button>

    <div class="h-px w-4 sm:w-6 bg-[var(--border-subtle)] shrink-0"></div>

    <!-- Step 6: Sprint Review & PO Sign-off -->
    <button
      onclick={() => onNavigate('reviews')}
      class="flex items-center gap-2 px-2.5 py-1.5 rounded-lg transition-colors cursor-pointer group shrink-0 {
        activeView === 'reviews' ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold' : 'hover:bg-[var(--bg-subtle)] text-[var(--text-secondary)]'
      }"
      title="Paso 6: Sprint Review, Guía de Evidencia & PO Sign-off"
    >
      <div class="w-6 h-6 rounded-full flex items-center justify-center text-[11px] font-bold shrink-0 {
        isStep6Complete
          ? 'bg-emerald-500/20 text-emerald-400 border border-emerald-500/30'
          : reviewStoriesCount > 0
            ? 'bg-cyan-500/20 text-cyan-400 border border-cyan-500/40 animate-pulse'
            : 'bg-zinc-800 text-zinc-400'
      }">
        {#if isStep6Complete}
          <CheckCircle2 size={13} class="text-emerald-400" />
        {:else if reviewStoriesCount > 0}
          <CheckSquare size={13} class="text-cyan-400" />
        {:else}
          6
        {/if}
      </div>
      <div class="text-left">
        <div class="font-semibold text-[11px] text-[var(--text-primary)]">6. Sprint Review</div>
        <div class="text-[10px] text-[var(--text-muted)]">
          {#if isStep6Complete}
            Completado
          {:else if reviewStoriesCount > 0}
            {reviewStoriesCount} por validar
          {:else}
            En espera
          {/if}
        </div>
      </div>
    </button>
  </div>

  <!-- Smart Action Banner -->
  {#if isBannerExpanded}
    <div class="p-2.5 rounded-lg border flex items-center justify-between gap-3 text-xs transition-all {
      smartAction.severity === 'attention'
        ? 'bg-amber-500/10 border-amber-500/30 text-amber-300'
        : smartAction.severity === 'warning'
          ? 'bg-rose-500/10 border-rose-500/30 text-rose-300'
          : smartAction.severity === 'success'
            ? 'bg-emerald-500/10 border-emerald-500/30 text-emerald-300'
            : smartAction.severity === 'active'
              ? 'bg-cyan-500/10 border-cyan-500/30 text-cyan-300'
              : 'bg-blue-500/10 border-blue-500/30 text-blue-300'
    }">
      <div class="flex items-center gap-2.5 min-w-0">
        <div class="p-1.5 rounded-md shrink-0 {
          smartAction.severity === 'attention' ? 'bg-amber-500/20 text-amber-400' :
          smartAction.severity === 'warning' ? 'bg-rose-500/20 text-rose-400' :
          smartAction.severity === 'success' ? 'bg-emerald-500/20 text-emerald-400' :
          smartAction.severity === 'active' ? 'bg-cyan-500/20 text-cyan-400' :
          'bg-blue-500/20 text-blue-400'
        }">
          <Sparkles size={14} />
        </div>
        <div class="min-w-0">
          <div class="font-bold text-[11px] text-[var(--text-primary)] flex items-center gap-2">
            <span>Siguiente Paso: {smartAction.title}</span>
          </div>
          <div class="text-[10px] text-[var(--text-muted)] truncate mt-0.5">
            {smartAction.desc}
          </div>
        </div>
      </div>

      <div class="flex items-center gap-2 shrink-0">
        {#if smartAction.isCurrentView}
          <span class="px-2.5 py-1 rounded-md text-[11px] font-semibold bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-[var(--accent-cyan)] flex items-center gap-1.5 select-none shadow-xs">
            <span class="w-1.5 h-1.5 rounded-full bg-[var(--accent-cyan)] animate-pulse"></span>
            <span>Vista actual</span>
          </span>
        {:else}
          <button
            onclick={() => onNavigate(smartAction.targetView)}
            class="px-2.5 py-1 rounded-md text-[11px] font-bold flex items-center gap-1.5 cursor-pointer shadow-xs transition-all {
              smartAction.severity === 'attention'
                ? 'bg-amber-500 text-black hover:bg-amber-400'
                : smartAction.severity === 'warning'
                  ? 'bg-rose-500 text-white hover:bg-rose-400'
                  : smartAction.severity === 'success'
                    ? 'bg-emerald-500 text-black hover:bg-emerald-400'
                    : 'bg-[var(--btn-primary-bg)] text-[var(--btn-primary-text)] hover:opacity-90'
            }"
          >
            <span>{smartAction.buttonText}</span>
            <ArrowRight size={12} />
          </button>
        {/if}

        <button
          onclick={() => (userManualExpanded = false)}
          class="p-1 text-[var(--text-muted)] hover:text-[var(--text-primary)] rounded cursor-pointer"
          title="Colapsar panel"
        >
          <ChevronUp size={14} />
        </button>
      </div>
    </div>
  {:else}
    <div class="flex items-center justify-between text-[11px] pt-0.5 text-[var(--text-muted)]">
      <div class="flex items-center gap-2 truncate">
        <span class="w-1.5 h-1.5 rounded-full {smartAction.severity === 'active' || smartAction.severity === 'success' ? 'bg-emerald-400' : 'bg-cyan-400'} shrink-0"></span>
        <span class="font-medium text-[var(--text-secondary)]">{smartAction.title}</span>
        <span class="text-[10px] opacity-75 hidden sm:inline truncate">— {smartAction.desc}</span>
      </div>
      <button
        onclick={() => (userManualExpanded = true)}
        class="text-[10px] text-[var(--text-muted)] hover:text-[var(--accent-cyan)] flex items-center gap-1 cursor-pointer transition-colors shrink-0 ml-2"
        title="Mostrar panel completo de recomendación"
      >
        <span>Detalles</span>
        <ChevronDown size={12} />
      </button>
    </div>
  {/if}
</div>
