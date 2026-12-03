<script lang="ts">
  import { requires } from '../auth.svelte';
  import type { Project } from '../types';
  import DaemonControl from './DaemonControl.svelte';
  import NotificationInbox from './NotificationInbox.svelte';
  import AccountMenu from './AccountMenu.svelte';
  import {
    Search,
    Bell,
    CheckCircle2,
    ChevronDown,
    FolderPlus
  } from 'lucide-svelte';

  interface Props {
    projects?: Project[];
    currentProject?: Project;
    sprintName?: string;
    sprintStatus?: string;
    isRightSidebarOpen?: boolean;
    onSelectProject?: (project: Project) => void;
    onNewProjectClick?: () => void;
    onSprintClick?: () => void;
    onToggleRightSidebar?: () => void;
    onPoReviewClick?: () => void;
  }

  let {
    projects = [],
    currentProject = { id: 'proj-orqestrai', name: 'OrqestrAI', slug: 'orqestrai' } as Project,
    sprintName = 'Sprint 1',
    sprintStatus = 'active',
    isRightSidebarOpen = true,
    onSelectProject = () => {},
    onNewProjectClick = () => {},
    onSprintClick = () => {},
    onToggleRightSidebar = () => {},
    onPoReviewClick = () => {},
  }: Props = $props();

  let isDropdownOpen = $state(false);
</script>

<header class="h-16 px-4 lg:px-6 border-b border-[var(--border-subtle)] bg-[var(--bg-app)] flex items-center justify-between gap-3 lg:gap-5 select-none min-w-0">
  <!-- Left info: Project Selector & Active Sprint -->
  <div class="flex items-center gap-2.5 min-w-0 shrink">
    <div class="flex items-center gap-2 shrink-0">
      <div class="relative">
        <button
          onclick={() => (isDropdownOpen = !isDropdownOpen)}
          class="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] cursor-pointer hover:border-[var(--border-bright)] transition-colors shadow-xs"
        >
          <div class="w-2.5 h-2.5 rounded-full bg-[var(--accent-cyan)] flex items-center justify-center"></div>
          <span class="font-bold text-xs text-[var(--text-primary)]">{currentProject.name}</span>
          <ChevronDown size={14} class="text-[var(--text-muted)]" />
        </button>

        {#if isDropdownOpen}
          <div class="absolute left-0 top-full mt-1.5 w-60 rounded-xl bg-[var(--bg-card)] border border-[var(--border-bright)] shadow-xl p-1.5 z-50">
            <div class="text-[10px] font-bold text-[var(--text-muted)] uppercase tracking-wider px-2 py-1 mb-1">
              Seleccionar Proyecto
            </div>
            {#each projects as p}
              <button
                onclick={() => {
                  onSelectProject(p);
                  isDropdownOpen = false;
                }}
                class="w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg text-xs font-semibold transition-colors text-left cursor-pointer {currentProject.id === p.id
                  ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold'
                  : 'text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)]'}"
              >
                <span>{p.name}</span>
                {#if currentProject.id === p.id}
                  <span class="text-[9px] font-mono font-bold text-[var(--card-id-color)]">activo</span>
                {/if}
              </button>
            {/each}

            <div class="pt-1 mt-1 border-t border-[var(--border-subtle)]">
              <button
                onclick={() => {
                  isDropdownOpen = false;
                  onNewProjectClick();
                }}
                class="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-xs font-semibold text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] transition-colors text-left cursor-pointer"
              >
                <FolderPlus size={14} class="text-[var(--accent-cyan)]" />
                <span>Crear Nuevo Proyecto</span>
              </button>
            </div>
          </div>
        {/if}
      </div>

      <button
        use:requires={'admin'} onclick={onNewProjectClick}
        class="hidden sm:flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] hover:border-[var(--border-bright)] text-xs font-semibold text-[var(--text-primary)] transition-colors cursor-pointer shadow-xs shrink-0"
        title="Crear un nuevo proyecto"
      >
        <FolderPlus size={13} class="text-[var(--accent-cyan)]" />
        <span>Proyecto</span>
      </button>
    </div>

    <div class="h-4 w-px bg-[var(--border-subtle)] shrink-0"></div>

    <!-- Active Sprint selector with graceful truncate and tooltip -->
    <button
      onclick={onSprintClick}
      class="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] hover:border-[var(--accent-cyan)] transition-all cursor-pointer min-w-0 shrink group shadow-xs"
      title="Administrar Sprints: {sprintName} ({sprintStatus || 'Inactivo'})"
    >
      <span class="text-xs font-semibold text-[var(--text-primary)] truncate max-w-[160px] md:max-w-[220px] lg:max-w-[320px] group-hover:text-[var(--accent-cyan)] transition-colors">
        {sprintName}
      </span>
      <span class="text-[10px] font-bold uppercase tracking-wider px-2 py-0.5 rounded-full border whitespace-nowrap shrink-0 {
        sprintStatus === 'active'
          ? 'bg-emerald-500/15 text-emerald-400 border-emerald-500/30'
          : sprintStatus === 'completed'
          ? 'bg-blue-500/15 text-blue-400 border-blue-500/30'
          : 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] border-[var(--border-subtle)]'
      }">
        {sprintStatus || 'Inactivo'}
      </span>
      <ChevronDown size={13} class="text-[var(--text-muted)] group-hover:text-[var(--accent-cyan)] transition-colors shrink-0" />
    </button>
  </div>

  <!-- Center Search with minimum width and flex breathing room -->
  <div class="flex-1 min-w-[160px] max-w-sm lg:max-w-md relative mx-2">
    <Search size={14} class="absolute left-3.5 top-1/2 -translate-y-1/2 text-[var(--text-muted)] pointer-events-none" />
    <input
      type="text"
      aria-label="Buscar historias, decisiones, agentes, memoria"
      placeholder="Buscar historias, decisiones, agentes..."
      class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg pl-9 pr-12 py-1.5 text-xs text-[var(--text-primary)] placeholder-[var(--text-muted)] focus:outline-none focus:border-[var(--accent-cyan)] transition-colors"
    />
    <kbd class="absolute right-3 top-1/2 -translate-y-1/2 text-[10px] font-mono text-[var(--text-muted)] px-1.5 py-0.5 rounded bg-[var(--bg-subtle)] border border-[var(--border-subtle)] pointer-events-none">⌘K</kbd>
  </div>

  <!-- Right Actions: Daemon Control, PO Review, Side panel toggle, Notifications & Profile -->
  <div class="flex items-center gap-2 lg:gap-2.5 shrink-0">
    <DaemonControl {currentProject} {projects} />

    <button
      onclick={onPoReviewClick}
      class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg btn-primary font-semibold text-xs cursor-pointer active:scale-98 whitespace-nowrap shadow-xs"
      title="Product Owner Review de historias completadas"
    >
      <CheckCircle2 size={14} class="shrink-0" />
      <span class="hidden md:inline">Product Owner </span><span>Review</span>
    </button>

    <NotificationInbox />
    <AccountMenu />

    <div class="flex items-center gap-2 pl-1.5 border-l border-[var(--border-subtle)] shrink-0">
      <div class="w-8 h-8 rounded-lg bg-[var(--btn-primary-bg)] text-[var(--btn-primary-text)] border border-[var(--border-subtle)] flex items-center justify-center font-bold text-xs shadow-xs">
        PO
      </div>
    </div>
  </div>
</header>
