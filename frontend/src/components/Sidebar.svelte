<script lang="ts">
  import { inbox } from '../inbox.svelte';
  import {
    Inbox,
    LayoutDashboard,
    FolderKanban,
    ListTodo,
    Kanban,
    CheckSquare,
    FileText,
    Bot,
    DollarSign,
    Settings,
    Palette,
    PanelLeftClose,
    PanelLeftOpen,
    MessagesSquare,
    Layers,
    RotateCcw,
    BookOpen,
    BarChart3
  } from 'lucide-svelte';
  import OrqestraiLogo from './OrqestraiLogo.svelte';

  interface Props {
    currentTheme: string;
    activeView: string;
    onThemeChange: (theme: string) => void;
    onViewChange: (view: string) => void;
  }

  let { currentTheme, activeView = 'board', onThemeChange, onViewChange }: Props = $props();

  let isCollapsed = $state(
    typeof window !== 'undefined'
      ? localStorage.getItem('orqestrai_left_sidebar_collapsed') === 'true'
      : false
  );

  function setCollapsed(val: boolean) {
    isCollapsed = val;
    if (typeof window !== 'undefined') {
      localStorage.setItem('orqestrai_left_sidebar_collapsed', String(val));
    }
  }

  const themes = [
    { id: 'theme-deep', label: 'Deep Dark', icon: '🌑' },
    { id: 'theme-midnight', label: 'Midnight Black', icon: '⬛' },
    { id: 'theme-slate', label: 'Nordic Slate', icon: '🪐' },
    { id: 'theme-sand', label: 'Warm Sand', icon: '🏜️' },
    { id: 'theme-light', label: 'Clean Studio', icon: '☀️' },
    { id: 'theme-devops', label: 'DevOps Studio', icon: '🔷' },
    { id: 'theme-scrum', label: 'Scrum Master', icon: '📋' },
    { id: 'theme-canvas', label: 'Agile Canvas', icon: '🎨' },
  ];

  interface NavItem {
    id: string;
    name: string;
    icon: any;
  }

  interface NavGroup {
    title: string;
    items: NavItem[];
  }

  const navGroups: NavGroup[] = [
    {
      title: 'Para ti',
      items: [
        { id: 'inbox', name: 'Esperando por ti', icon: Inbox },
      ],
    },
    {
      title: 'Ciclo Scrum',
      items: [
        { id: 'board', name: 'Sprint Board', icon: Kanban },
        { id: 'backlog', name: 'Backlog & Épicas', icon: ListTodo },
        { id: 'refinement', name: 'Refinement Studio', icon: MessagesSquare },
        { id: 'planning', name: 'Sprint Planning', icon: Layers },
        { id: 'retro', name: 'Retrospectiva', icon: RotateCcw },
      ],
    },
    {
      title: 'Calidad & Gobernanza',
      items: [
        { id: 'reviews', name: 'Reviews & EGM', icon: CheckSquare },
        { id: 'decisions', name: 'Decisions / ADRs', icon: FileText },
        { id: 'analytics', name: 'Métricas & Inteligencia', icon: BarChart3 },
        { id: 'costs', name: 'FinOps & Tokens', icon: DollarSign },
      ],
    },
    {
      title: 'Sistema & Equipo',
      items: [
        { id: 'projects', name: 'Projects', icon: FolderKanban },
        { id: 'agents', name: 'Agents', icon: Bot },
        { id: 'settings', name: 'Settings', icon: Settings },
        { id: 'help', name: 'Ayuda & Guía', icon: BookOpen },
      ],
    },
  ];

  function cycleTheme() {
    const idx = themes.findIndex(t => t.id === currentTheme);
    const nextIdx = (idx + 1) % themes.length;
    onThemeChange(themes[nextIdx].id);
  }

  function getCurrentThemeLabel() {
    return themes.find(t => t.id === currentTheme)?.label || 'Tema';
  }
</script>

<aside class="flex-shrink-0 flex flex-col justify-between border-r border-[var(--border-subtle)] bg-[var(--bg-sidebar)] transition-all duration-200 select-none {isCollapsed ? 'w-16 py-3 px-2' : 'w-56 p-3.5'}">
  <div class="flex flex-col items-center w-full">
    <!-- Header: Logo & Brand or Vertical Layout when Collapsed -->
    {#if isCollapsed}
      <div class="flex flex-col items-center gap-2 mb-4 w-full">
        <button
          type="button"
          onclick={() => setCollapsed(false)}
          class="w-12 h-12 flex items-center justify-center flex-shrink-0 cursor-pointer p-0 bg-transparent border-0 hover:scale-105 transition-transform"
          title="Expandir barra lateral"
        >
          <OrqestraiLogo size={44} />
        </button>
        <button
          onclick={() => setCollapsed(false)}
          class="text-[var(--text-muted)] hover:text-[var(--text-primary)] p-1.5 rounded-lg hover:bg-[var(--bg-card)] transition-colors cursor-pointer"
          title="Expandir barra lateral"
        >
          <PanelLeftOpen size={16} />
        </button>
      </div>
    {:else}
      <!-- Centered Vertical Emblem Layout (Logo Grande + Título Debajo) -->
      <div class="relative flex flex-col items-center w-full pt-1 pb-3 mb-3 border-b border-[var(--border-subtle)]/70">
        <!-- Collapse button top-right -->
        <button
          onclick={() => setCollapsed(true)}
          class="absolute top-0 right-0 text-[var(--text-muted)] hover:text-[var(--text-primary)] p-1 rounded-md hover:bg-[var(--bg-card)] transition-colors cursor-pointer"
          title="Minimizar barra lateral"
        >
          <PanelLeftClose size={15} />
        </button>

        <!-- Prominent Centered Logo (Aumentado a 76px) -->
        <div class="mb-2 flex items-center justify-center hover:scale-105 transition-transform duration-200">
          <OrqestraiLogo size={76} />
        </div>

        <!-- Brand Name & Tagline Centered Directly Underneath -->
        <div class="flex items-center gap-1.5">
          <span class="font-bold text-base tracking-tight text-[var(--text-primary)]">OrqestrAI</span>
          <span class="text-[9px] font-mono font-bold uppercase px-1.5 py-0.2 rounded-full bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] border border-[var(--border-subtle)]">
            Hub
          </span>
        </div>
        <p class="text-[10px] text-[var(--text-muted)] mt-0.5 tracking-wide text-center">Engineering Workspace</p>
      </div>
    {/if}

    <!-- Navigation List with Active View Routing Grouped by Stage -->
    <nav class="space-y-3 w-full">
      {#each navGroups as group, groupIdx}
        <div class="space-y-0.5">
          {#if !isCollapsed}
            <div class="px-3 pt-1.5 pb-1 text-[9px] font-bold uppercase tracking-wider text-[var(--text-muted)] opacity-75">
              {group.title}
            </div>
          {:else if groupIdx > 0}
            <div class="my-2 mx-auto w-6 h-px bg-[var(--border-subtle)]/70"></div>
          {/if}

          {#each group.items as item}
            {@const Icon = item.icon}
            {@const isActive = activeView === item.id}
            <button
              onclick={() => onViewChange(item.id)}
              title={item.name}
              class="w-full flex items-center rounded-lg text-xs font-semibold transition-all text-left cursor-pointer {isCollapsed ? 'justify-center p-2.5' : 'gap-3 px-3 py-1.5'} {isActive
                ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold shadow-xs border border-[var(--border-subtle)]'
                : 'text-[var(--text-secondary)] hover:bg-[var(--bg-card)] hover:text-[var(--text-primary)] border border-transparent'}"
            >
              <span class="relative flex">
                <Icon size={15} class={isActive ? 'text-[var(--card-id-color)]' : 'text-[var(--text-muted)]'} />
                {#if item.id === 'inbox' && isCollapsed && inbox.items.length > 0}
                  <span class="absolute -top-1.5 -right-2 min-w-[14px] h-[14px] px-0.5 rounded-full bg-[var(--accent-rose)] text-white text-[8px] font-bold flex items-center justify-center">{inbox.items.length}</span>
                {/if}
              </span>
              {#if !isCollapsed}
                <span class="truncate flex-1">{item.name}</span>
                {#if item.id === 'inbox' && inbox.items.length > 0}
                  <span class="min-w-[18px] h-[18px] px-1 rounded-full bg-[var(--accent-rose)] text-white text-[10px] font-bold flex items-center justify-center">{inbox.items.length}</span>
                {/if}
              {/if}
            </button>
          {/each}
        </div>
      {/each}
    </nav>
  </div>

  <div class="space-y-2.5 pt-3 border-t border-[var(--border-subtle)] w-full">
    <!-- Theme Switcher Button -->
    <button
      onclick={cycleTheme}
      class="w-full flex items-center rounded-lg text-xs font-medium text-[var(--text-secondary)] bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] transition-colors cursor-pointer {isCollapsed ? 'justify-center p-2.5' : 'justify-between px-2.5 py-2'}"
      title="Cambiar tema: Deep, Midnight, Slate, Sand, Light"
    >
      <div class="flex items-center gap-2 min-w-0">
        <Palette size={16} class="text-[var(--accent-cyan)] flex-shrink-0" />
        {#if !isCollapsed}
          <span class="truncate text-[11px] font-semibold">{getCurrentThemeLabel()}</span>
        {/if}
      </div>
      {#if !isCollapsed}
        <span class="text-[9px] uppercase font-bold tracking-wider text-[var(--text-muted)] bg-[var(--bg-subtle)] px-1 py-0.5 rounded">cambiar</span>
      {/if}
    </button>
  </div>
</aside>
