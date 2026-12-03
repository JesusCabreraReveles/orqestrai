<script lang="ts">
  import { requires } from '../../auth.svelte';
  import { subscribe } from '../../events';
  import { onMount } from 'svelte';
  import type { Agent, AgentLease, Contract } from '../../types';
  import AgentFactoryModal from '../AgentFactoryModal.svelte';
  import McpConnectModal from '../McpConnectModal.svelte';
  import RolesView from './RolesView.svelte';
  import {
    Bot,
    Plus,
    Terminal,
    Activity,
    Cpu,
    Shield,
    Layers,
    FileCode,
    Clock,
    CheckCircle2,
    AlertTriangle,
    RefreshCw,
    Search,
    User,
    Sparkles,
    SlidersHorizontal,
    UploadCloud,
    Edit3,
    X,
    FileText,
    Download,
    Loader2,
    BookOpenText
  } from 'lucide-svelte';
  import ContextImportModal from '../ContextImportModal.svelte';

  interface Props {
    agents: Agent[];
    projectId?: string;
    onAddAgentClick: () => void;
    onOpenStudio?: (agent: Agent) => void;
    onAgentImported?: () => void;
    activeAgentName?: string | null;
    activeTaskTitle?: string | null;
  }

  let {
    agents = [],
    projectId = 'proj-orqestrai',
    onAddAgentClick,
    onOpenStudio,
    onAgentImported,
    activeAgentName: propActiveAgentName,
    activeTaskTitle: propActiveTaskTitle
  }: Props = $props();

  let activeTab: 'studio' | 'swarm' | 'roles' = $state('studio');
  let contextImportAgent = $state<Agent | null>(null);
  let isMcpModalOpen = $state(false);
  let activeLeases = $state<AgentLease[]>([]);
  let contracts = $state<Contract[]>([]);
  let isLoadingLeases = $state(false);
  let activeAgentName = $state<string | null>(propActiveAgentName || null);
  let activeTaskTitle = $state<string | null>(propActiveTaskTitle || null);

  $effect(() => {
    if (propActiveAgentName !== undefined) {
      activeAgentName = propActiveAgentName;
    }
  });

  $effect(() => {
    if (propActiveTaskTitle !== undefined) {
      activeTaskTitle = propActiveTaskTitle;
    }
  });

  onMount(() => {
    function loadStatus() {
      fetch('/api/daemon/status')
        .then(r => r.json())
        .then(d => {
          if (d?.state) {
            activeAgentName = d.state.active_agent_name || null;
            activeTaskTitle = d.state.active_task_title || null;
          }
        })
        .catch(() => {});
    }

    loadStatus();

    const sse = subscribe();
    sse.addEventListener('daemon_state_changed', (e: MessageEvent) => {
      try {
        const payload = JSON.parse(e.data).payload || {};
        if (payload.active_runs === 0 || payload.active_agent_name === null) {
          activeAgentName = null;
          activeTaskTitle = null;
        } else {
          if (payload.active_agent_name !== undefined) {
            activeAgentName = payload.active_agent_name;
          }
          if (payload.active_task_title !== undefined) {
            activeTaskTitle = payload.active_task_title;
          }
        }
      } catch {}
    });

    const poll = setInterval(() => {
      if (document.visibilityState === 'visible') {
        loadStatus();
      }
    }, 3000);

    return () => {
      sse.close();
      clearInterval(poll);
    };
  });

  // Import Modal State
  let isImportModalOpen = $state(false);
  let isFactoryModalOpen = $state(false);
  let importRawInput = $state('');
  let isImporting = $state(false);
  let importError = $state<string | null>(null);
  let importWarnings = $state<string[]>([]);

  // Filters
  let searchQuery = $state('');
  let selectedRole = $state('all');
  let selectedProvider = $state('all');
  let selectedType = $state<'all' | 'human' | 'agent'>('all');

  function isHumanActor(a: Agent): boolean {
    return a.provider === 'human' || a.id.startsWith('user-') || a.role?.toLowerCase().includes('humano') || false;
  }

  function isAgentActive(a: Agent): boolean {
    if (activeAgentName) {
      const active = activeAgentName.trim().toLowerCase();
      const name = (a.name || '').trim().toLowerCase();
      const id = (a.id || '').trim().toLowerCase();
      const slug = (a.slug || '').trim().toLowerCase();
      if (active === name || active === id || active === slug) {
        return true;
      }
      if (active.length > 2 && (name.includes(active) || active.includes(name))) {
        return true;
      }
    }
    return a.status === 'working' || a.status === 'busy';
  }

  let filteredAgents = $derived(
    agents.filter(a => {
      if (selectedType === 'human' && !isHumanActor(a)) return false;
      if (selectedType === 'agent' && isHumanActor(a)) return false;
      if (selectedRole !== 'all' && a.role !== selectedRole) return false;
      if (selectedProvider !== 'all' && a.provider !== selectedProvider) return false;
      if (searchQuery.trim()) {
        const q = searchQuery.toLowerCase();
        const matchesName = a.name.toLowerCase().includes(q);
        const matchesRole = a.role.toLowerCase().includes(q);
        const matchesPrompt = a.system_prompt?.toLowerCase().includes(q) || false;
        if (!matchesName && !matchesRole && !matchesPrompt) return false;
      }
      return true;
    })
  );

  let humanCount = $derived(agents.filter(a => isHumanActor(a)).length);
  let aiCount = $derived(agents.filter(a => !isHumanActor(a)).length);
  let publishedCount = $derived(agents.filter(a => a.current_revision_id).length);

  async function handleImportAgent() {
    if (!importRawInput.trim()) {
      importError = 'Por favor pegue el contenido JSON o YAML del paquete de agente';
      return;
    }
    isImporting = true;
    importError = null;
    importWarnings = [];

    try {
      const trimmed = importRawInput.trim();
      const bundlePayload = {
        bundle_json: trimmed,
        target_project_id: projectId
      };

      const res = await fetch('/api/agents/import', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(bundlePayload)
      });

      if (!res.ok) {
        const errText = await res.text();
        throw new Error(errText || 'Error importando agente');
      }

      const data = await res.json();
      isImportModalOpen = false;
      importRawInput = '';
      onAgentImported?.();
      if (data.agent && onOpenStudio) {
        onOpenStudio(data.agent);
      }
    } catch (e: any) {
      importError = e.message;
    } finally {
      isImporting = false;
    }
  }

  function handleFileUpload(e: Event) {
    const target = e.target as HTMLInputElement;
    if (target.files && target.files[0]) {
      const file = target.files[0];
      const reader = new FileReader();
      reader.onload = (event) => {
        if (event.target?.result) {
          importRawInput = event.target.result as string;
        }
      };
      reader.readAsText(file);
    }
  }

  $effect(() => {
    if (activeTab === 'swarm') {
      loadSwarmTelemetry();
    }
  });

  async function loadSwarmTelemetry() {
    isLoadingLeases = true;
    try {
      const [leasesRes, contractsRes] = await Promise.all([
        fetch('/api/leases/active'),
        fetch(`/api/projects/${projectId}/contracts`),
      ]);
      if (leasesRes.ok) {
        activeLeases = await leasesRes.json();
      }
      if (contractsRes.ok) {
        contracts = await contractsRes.json();
      }
    } catch (e) {
      console.error('Error loading swarm telemetry:', e);
    } finally {
      isLoadingLeases = false;
    }
  }

  function getStatusBadge(status: string) {
    switch (status) {
      case 'active':
      case 'idle':
        return 'bg-emerald-500/15 text-emerald-400 border-emerald-500/30';
      case 'working':
      case 'busy':
        return 'bg-cyan-500/15 text-cyan-400 border-cyan-500/30';
      case 'blocked':
        return 'bg-rose-500/15 text-rose-400 border-rose-500/30';
      default:
        return 'bg-slate-500/15 text-slate-400 border-slate-500/30';
    }
  }
</script>

<div class="flex-1 flex flex-col min-h-0 select-none overflow-y-auto pr-1 space-y-4">
  <!-- Agents View Header -->
  <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)] flex-wrap gap-2">
    <div>
      <div class="flex items-center gap-2">
        <Bot size={20} class="text-[var(--accent-cyan)]" />
        <h2 class="text-base font-bold text-[var(--text-primary)]">Agent Studio & Catálogo de Especialistas</h2>
      </div>
      <p class="text-xs text-[var(--text-muted)] mt-0.5">
        Catálogo central de especialistas, gestión de borradores concurrentes con ETag y revisiones inmutables.
      </p>
    </div>

    <div class="flex items-center gap-2">
      <!-- Tabs Switcher -->
      <div class="flex items-center bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg p-0.5 text-xs">
        <button
          onclick={() => (activeTab = 'studio')}
          class="flex items-center gap-1.5 px-3 py-1 rounded-md font-semibold transition-all cursor-pointer {activeTab === 'studio'
            ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold shadow-xs'
            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
        >
          <Sparkles size={12} />
          <span>Catálogo Studio ({agents.length})</span>
        </button>
        <button
          onclick={() => (activeTab = 'swarm')}
          class="flex items-center gap-1.5 px-3 py-1 rounded-md font-semibold transition-all cursor-pointer {activeTab === 'swarm'
            ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold shadow-xs'
            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
        >
          <Activity size={12} class="text-emerald-400" />
          <span>Swarm en Vivo</span>
        </button>
        <button
          onclick={() => (activeTab = 'roles')}
          class="flex items-center gap-1.5 px-3 py-1 rounded-md font-semibold transition-all cursor-pointer {activeTab === 'roles'
            ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold shadow-xs'
            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
        >
          <Shield size={12} class="text-cyan-400" />
          <span>Roles & Gobernanza</span>
        </button>
      </div>

      <button
        onclick={() => (isMcpModalOpen = true)}
        class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--accent-cyan-bg)] hover:bg-[var(--accent-cyan)]/20 border border-[var(--accent-cyan)]/30 font-bold text-xs text-[var(--card-id-color)] cursor-pointer active:scale-98 shadow-xs"
        title="Conectar agentes externos (Claude, agy, Cursor) vía MCP"
      >
        <Cpu size={14} />
        <span>🔌 Conectar MCP</span>
      </button>

      <button
        onclick={() => { isImportModalOpen = true; importRawInput = ''; importError = null; }}
        class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] font-semibold text-xs text-[var(--text-primary)] cursor-pointer active:scale-98 shadow-xs"
        title="Importar paquete portable de agente (JSON o YAML)"
      >
        <UploadCloud size={14} />
        <span>Importar</span>
      </button>

      <button
        onclick={() => { isFactoryModalOpen = true; }}
        class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-gradient-to-r from-purple-600 to-indigo-600 hover:from-purple-500 hover:to-indigo-500 text-white font-semibold text-xs cursor-pointer active:scale-98 shadow-xs"
        title="Crear especialista guiado por IA con Agent Factory"
      >
        <Sparkles size={14} class="text-amber-300" />
        <span>Crear con Asistente</span>
      </button>

      <button
        use:requires={'admin'} onclick={onAddAgentClick}
        class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg btn-primary font-semibold text-xs cursor-pointer active:scale-98 shadow-xs"
      >
        <Plus size={14} />
        <span>Registrar Especialista</span>
      </button>
    </div>
  </div>

  {#if activeTab === 'studio'}
    <!-- KPIs & Quick Metrics -->
    <div class="grid grid-cols-2 sm:grid-cols-4 gap-3">
      <div class="p-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)]">
        <div class="text-[10px] uppercase font-bold text-[var(--text-muted)] tracking-wider">Total Especialistas</div>
        <div class="text-lg font-bold text-[var(--text-primary)] mt-0.5">{agents.length}</div>
      </div>
      <div class="p-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)]">
        <div class="text-[10px] uppercase font-bold text-[var(--text-muted)] tracking-wider">Agentes IA Autónomos</div>
        <div class="text-lg font-bold text-[var(--card-id-color)] mt-0.5">{aiCount}</div>
      </div>
      <div class="p-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)]">
        <div class="text-[10px] uppercase font-bold text-[var(--text-muted)] tracking-wider">Colaboradores Humanos</div>
        <div class="text-lg font-bold text-emerald-400 mt-0.5">{humanCount}</div>
      </div>
      <div class="p-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)]">
        <div class="text-[10px] uppercase font-bold text-[var(--text-muted)] tracking-wider">Revisiones Inmutables</div>
        <div class="text-lg font-bold text-purple-400 mt-0.5">{publishedCount}</div>
      </div>
    </div>

    <!-- Filter & Search Toolbar -->
    <div class="p-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] flex items-center justify-between gap-3 flex-wrap shadow-xs">
      <!-- Search Input -->
      <div class="relative flex-1 min-w-[200px]">
        <Search size={14} class="absolute left-3 top-2.5 text-[var(--text-muted)]" />
        <input
          type="text"
          bind:value={searchQuery}
          placeholder="Buscar por nombre, rol o palabras clave..."
          class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg pl-8 pr-3 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
        />
      </div>

      <!-- Filters -->
      <div class="flex items-center gap-2 flex-wrap text-xs">
        <!-- Type Filter -->
        <select
          bind:value={selectedType}
          class="bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] cursor-pointer"
        >
          <option value="all">👥 Todos los Tipos</option>
          <option value="agent">🤖 Solo Agentes IA</option>
          <option value="human">👤 Solo Humanos</option>
        </select>

        <!-- Role Filter -->
        <select
          bind:value={selectedRole}
          class="bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] cursor-pointer"
        >
          <option value="all">💼 Todos los Roles</option>
          <option value="developer">Developer</option>
          <option value="architect">Architect</option>
          <option value="qa">QA / Auditor</option>
          <option value="tech_lead">Tech Lead / PO</option>
          <option value="scrum_master">Scrum Master</option>
          <option value="devops">DevOps / SRE</option>
        </select>

        <!-- Provider Filter -->
        <select
          bind:value={selectedProvider}
          class="bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] cursor-pointer"
        >
          <option value="all">⚡ Todos los Motores</option>
          <option value="google">Google Gemini</option>
          <option value="anthropic">Anthropic Claude</option>
          <option value="gemini">Gemini</option>
          <option value="human">Humano</option>
          <option value="ollama">Ollama</option>
        </select>
      </div>
    </div>

    <!-- Specialists Grid -->
    <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3.5">
      {#each filteredAgents as agent}
        {@const isActive = isAgentActive(agent)}
        <div class="p-4 rounded-xl border flex flex-col justify-between shadow-xs transition-all duration-200 group relative overflow-hidden {
          isActive
            ? 'border-cyan-500/70 bg-gradient-to-br from-cyan-950/30 via-[var(--bg-card)] to-[var(--bg-card)] ring-1 ring-cyan-500/40 shadow-lg shadow-cyan-950/20'
            : 'border-[var(--border-subtle)] bg-[var(--bg-card)] hover:border-[var(--border-bright)]'
        }">
          <!-- Active Execution Glowing Top Bar -->
          {#if isActive}
            <div class="absolute top-0 left-0 right-0 h-0.5 bg-gradient-to-r from-cyan-500 via-sky-400 to-cyan-500 animate-pulse"></div>
          {/if}

          <div>
            <!-- Specialist Header -->
            <div class="flex items-start justify-between mb-2.5 gap-2">
              <div class="flex items-center gap-2.5 min-w-0">
                <div class="relative w-9 h-9 rounded-xl {
                  isActive
                    ? 'bg-cyan-500/20 text-cyan-300 border border-cyan-400/50 shadow-xs'
                    : isHumanActor(agent)
                      ? 'bg-emerald-500/15 text-emerald-400 border border-emerald-500/30'
                      : 'bg-[var(--accent-cyan-bg)] text-[var(--accent-cyan)] border border-[var(--border-subtle)]'
                } flex items-center justify-center flex-shrink-0 shadow-xs">
                  {#if isHumanActor(agent)}
                    <User size={18} />
                  {:else}
                    <Bot size={18} class={isActive ? 'text-cyan-300 animate-pulse' : ''} />
                  {/if}
                  {#if isActive}
                    <span class="absolute -top-1 -right-1 flex h-3 w-3">
                      <span class="animate-ping absolute inline-flex h-full w-full rounded-full bg-cyan-400 opacity-75"></span>
                      <span class="relative inline-flex rounded-full h-3 w-3 bg-cyan-500 border-2 border-[var(--bg-card)]"></span>
                    </span>
                  {/if}
                </div>
                <div class="min-w-0">
                  <h4 class="text-xs font-bold truncate group-hover:text-[var(--card-id-color)] transition-colors {isActive ? 'text-cyan-300' : 'text-[var(--text-primary)]'}">
                    {agent.name}
                  </h4>
                  <div class="flex items-center gap-1.5 text-[10px] text-[var(--text-muted)] font-mono">
                    <span class="truncate">{agent.slug || agent.id}</span>
                  </div>
                </div>
              </div>

              <!-- Status & Version Badge -->
              <div class="flex flex-col items-end gap-1">
                {#if isActive}
                  <span class="text-[9px] font-bold px-2 py-0.5 rounded-full border border-cyan-500/60 bg-cyan-500/25 text-cyan-300 animate-pulse flex items-center gap-1.5 shadow-xs">
                    <Loader2 size={11} class="animate-spin text-cyan-400 shrink-0" />
                    <span>En Ejecución</span>
                  </span>
                {:else}
                  <span class="text-[9px] font-bold px-2 py-0.5 rounded-full border uppercase {getStatusBadge(agent.status)}">
                    {agent.status}
                  </span>
                {/if}
                {#if agent.current_revision_id}
                  <span class="text-[9px] font-mono font-bold px-1.5 py-0.2 rounded bg-emerald-500/10 text-emerald-400 border border-emerald-500/25">
                    {agent.current_revision_id.split('-').pop()?.startsWith('v') ? agent.current_revision_id.split('-').pop() : `v${agent.current_revision_id.split('-').pop()}`}
                  </span>
                {/if}
              </div>
            </div>

            <!-- Role & Provider Meta -->
            <div class="flex items-center gap-1.5 mb-2.5 flex-wrap text-xs">
              <span class="text-[10px] font-bold uppercase tracking-wider text-[var(--text-muted)] bg-[var(--bg-subtle)] px-2 py-0.5 rounded border border-[var(--border-subtle)]">
                {agent.role}
              </span>
              <span class="text-[10px] font-mono text-[var(--accent-cyan)] bg-[var(--accent-cyan-bg)] px-2 py-0.5 rounded border border-[var(--border-subtle)]">
                {agent.provider} / {agent.model_name}
              </span>
            </div>

            <!-- Active Subtask Banner (if running) -->
            {#if isActive && activeTaskTitle}
              <div class="mb-2.5 p-2 rounded-lg bg-cyan-950/40 border border-cyan-500/30 text-xs flex items-center gap-2 shadow-xs">
                <Activity size={12} class="text-cyan-400 shrink-0 animate-pulse" />
                <span class="text-[11px] text-cyan-200 truncate font-medium">
                  {activeTaskTitle}
                </span>
              </div>
            {/if}

            <!-- System Prompt / Excerpt -->
            {#if agent.system_prompt}
              <p class="text-xs text-[var(--text-muted)] leading-relaxed italic bg-[var(--bg-subtle)]/50 p-2.5 rounded-lg border border-[var(--border-subtle)] line-clamp-3 mb-3">
                "{agent.system_prompt}"
              </p>
            {/if}
          </div>

          <!-- Card Actions -->
          <div class="pt-3 border-t border-[var(--border-subtle)] flex items-center justify-between gap-2">
            <span class="text-[10px] text-[var(--text-muted)] flex items-center gap-1.5">
              {#if isActive}
                <span class="relative flex h-2 w-2">
                  <span class="animate-ping absolute inline-flex h-full w-full rounded-full bg-cyan-400 opacity-75"></span>
                  <span class="relative inline-flex rounded-full h-2 w-2 bg-cyan-500"></span>
                </span>
                <span class="text-cyan-400 font-bold">Turno técnico activo</span>
              {:else if isHumanActor(agent)}
                <User size={11} class="text-emerald-400" />
                <span>Colaborador Humano</span>
              {:else}
                <Sparkles size={11} class="text-[var(--accent-cyan)]" />
                <span>Agente Autónomo</span>
              {/if}
            </span>

            <div class="flex items-center gap-1.5">
              <button
                onclick={() => (contextImportAgent = agent)}
                title="Importar contexto externo (.md) a este agente"
                class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-[var(--text-secondary)] text-xs font-semibold border border-[var(--border-subtle)] transition-colors cursor-pointer shadow-2xs"
              >
                <BookOpenText size={12} />
                <span>Contexto</span>
              </button>
              <button
                onclick={() => onOpenStudio?.(agent)}
                class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--accent-cyan-bg)] hover:bg-[var(--accent-cyan)]/25 text-[var(--card-id-color)] text-xs font-semibold border border-[var(--accent-cyan)]/40 transition-colors cursor-pointer shadow-2xs"
              >
                <Edit3 size={12} />
                <span>Agent Studio</span>
              </button>
            </div>
          </div>
        </div>
      {/each}
    </div>

    {#if filteredAgents.length === 0}
      <div class="p-8 text-center rounded-xl border border-dashed border-[var(--border-subtle)] bg-[var(--bg-card)]/50 flex flex-col items-center justify-center gap-2">
        <Bot size={28} class="text-[var(--text-muted)]" />
        <h3 class="text-sm font-bold text-[var(--text-primary)]">No se encontraron especialistas con los filtros aplicados</h3>
        <p class="text-xs text-[var(--text-muted)] max-w-md">
          Prueba cambiando el rol, proveedor o limpiando el texto del buscador.
        </p>
      </div>
    {/if}

  {:else if activeTab === 'swarm'}
    <!-- Swarm Live Telemetry & Fencing Leases Console -->
    <div class="space-y-4 animate-in fade-in duration-150">
      <!-- Architecture Safeguards Banner -->
      <div class="p-4 rounded-xl bg-purple-500/10 border border-purple-500/25 flex items-start justify-between gap-3 flex-wrap">
        <div class="flex items-start gap-2.5">
          <Shield size={18} class="text-purple-400 flex-shrink-0 mt-0.5" />
          <div class="text-xs">
            <h4 class="font-bold text-purple-300">Orquestador Determinista & Salvaguardas EGM Activas</h4>
            <p class="text-purple-400/90 mt-0.5 leading-relaxed">
              Plano de control ligero en Raspberry Pi ARM64 (SQLite WAL + FTS5). Runner en Mac con <strong>Dead-Man Switch (30s)</strong> anti-despilfarro de tokens y leases en memoria Tokio sin contención en disco.
            </p>
          </div>
        </div>

        <button
          onclick={loadSwarmTelemetry}
          class="px-2.5 py-1 rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] text-xs text-[var(--text-primary)] font-semibold border border-[var(--border-subtle)] flex items-center gap-1 cursor-pointer transition-colors shadow-xs"
        >
          <RefreshCw size={11} class={isLoadingLeases ? 'animate-spin' : ''} />
          <span>Actualizar Telemetría</span>
        </button>
      </div>

      <!-- Active Fencing Leases (Pilar I) -->
      <div class="p-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] space-y-3">
        <div class="flex items-center justify-between">
          <div class="flex items-center gap-2">
            <Layers size={16} class="text-[var(--accent-cyan)]" />
            <h3 class="text-xs font-bold text-[var(--text-primary)] uppercase tracking-wider">
              Leases Activos con Fencing Tokens Monótonos ({activeLeases.length})
            </h3>
          </div>
          <span class="text-[10px] text-[var(--text-muted)] font-mono">Consistencia Lineal en SQLite WAL</span>
        </div>

        <div class="space-y-2">
          {#each activeLeases as lease}
            <div class="p-3 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] flex items-center justify-between gap-3 text-xs flex-wrap">
              <div class="flex items-center gap-2.5">
                <span class="font-mono text-emerald-400 font-bold bg-emerald-500/10 px-2 py-0.5 rounded border border-emerald-500/20 text-[11px]">
                  gen-{lease.generation}
                </span>
                <div>
                  <div class="font-bold text-[var(--text-primary)] flex items-center gap-1.5">
                    <span>{lease.story_id}</span>
                    <span class="text-[var(--text-muted)]">←</span>
                    <span class="text-[var(--accent-cyan)]">{lease.agent_id}</span>
                  </div>
                  <div class="text-[10px] text-[var(--text-muted)] font-mono mt-0.5">
                    Rama: {lease.worktree_branch || 'trunk'} ({lease.host_id})
                  </div>
                </div>
              </div>

              <div class="flex items-center gap-2">
                <span class="text-[10px] text-amber-400 font-mono flex items-center gap-1 bg-amber-500/10 px-2 py-0.5 rounded border border-amber-500/20">
                  <Clock size={10} />
                  <span>Expira: {new Date(lease.expires_at).toLocaleTimeString()}</span>
                </span>
              </div>
            </div>
          {/each}

          {#if activeLeases.length === 0}
            <div class="p-6 text-center text-xs text-[var(--text-muted)] border border-dashed border-[var(--border-subtle)] rounded-lg">
              No hay agentes ejecutando tareas en este momento.
            </div>
          {/if}
        </div>
      </div>

      <!-- Contracts & Interfaces (Pilar I DAG) -->
      <div class="p-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] space-y-3">
        <div class="flex items-center justify-between">
          <div class="flex items-center gap-2">
            <FileCode size={16} class="text-purple-400" />
            <h3 class="text-xs font-bold text-[var(--text-primary)] uppercase tracking-wider">
              Contratos & Esquemas de Comunicación ({contracts.length})
            </h3>
          </div>
          <span class="text-[10px] text-[var(--text-muted)] font-mono">DAG de dependencias</span>
        </div>

        <div class="grid grid-cols-1 md:grid-cols-2 gap-2.5">
          {#each contracts as contract}
            <div class="p-3 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] text-xs space-y-1.5">
              <div class="flex items-center justify-between">
                <span class="font-bold text-[var(--text-primary)]">{contract.name}</span>
                <span class="text-[10px] font-mono px-1.5 py-0.2 rounded border bg-[var(--bg-card)] text-[var(--card-id-color)]">
                  v{contract.version}
                </span>
              </div>
              <div class="text-[11px] text-[var(--text-muted)] font-mono flex items-center gap-2">
                <span>{contract.schema_type}</span>
                <span>•</span>
                <span class="text-emerald-400">{contract.status}</span>
              </div>
            </div>
          {/each}

          {#if contracts.length === 0}
            <div class="col-span-2 p-6 text-center text-xs text-[var(--text-muted)] border border-dashed border-[var(--border-subtle)] rounded-lg">
              No hay contratos registrados para este proyecto.
            </div>
          {/if}
        </div>
      </div>
    </div>
  {:else if activeTab === 'roles'}
    <RolesView {projectId} onOpenMcpWizard={(roleId) => (isMcpModalOpen = true)} />
  {/if}

  <!-- Import Agent Bundle Modal -->
  {#if isImportModalOpen}
    <div class="fixed inset-0 bg-black/60 backdrop-blur-xs flex items-center justify-center z-50 p-4 animate-in fade-in">
      <div class="bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-2xl w-full max-w-xl shadow-2xl flex flex-col max-h-[90vh] overflow-hidden">
        <!-- Header -->
        <div class="px-5 py-4 border-b border-[var(--border-subtle)] flex items-center justify-between">
          <div class="flex items-center gap-2.5">
            <div class="p-2 rounded-xl bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)]">
              <UploadCloud size={20} />
            </div>
            <div>
              <h2 class="text-sm font-bold text-[var(--text-primary)]">Importar Especialista Declarativo</h2>
              <p class="text-xs text-[var(--text-muted)]">Cargar paquete portable estándar (JSON o YAML)</p>
            </div>
          </div>
          <button
            onclick={() => (isImportModalOpen = false)}
            class="p-1 rounded-lg hover:bg-[var(--bg-subtle)] text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            <X size={18} />
          </button>
        </div>

        <!-- Body -->
        <div class="p-5 overflow-y-auto space-y-4 text-xs">
          <!-- Quarantine Info Banner -->
          <div class="p-3 rounded-xl bg-amber-500/10 border border-amber-500/30 text-amber-300 space-y-1">
            <div class="font-bold flex items-center gap-1.5">
              <Shield size={14} class="text-amber-400" />
              <span>Principio de Cuarentena de Seguridad</span>
            </div>
            <p class="text-[11px] opacity-90 leading-relaxed">
              El agente se importará como borrador aislado. Sus capacidades iniciarán no verificadas y requerirán ejecución en sandbox dentro de Agent Studio antes de certificarse.
            </p>
          </div>

          <!-- File Upload helper -->
          <div>
            <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Cargar Archivo de Bundle (.json / .yaml)</label>
            <input
              type="file"
              accept=".json,.yaml,.yml"
              onchange={handleFileUpload}
              class="w-full text-xs text-[var(--text-muted)] file:mr-3 file:py-1.5 file:px-3 file:rounded-lg file:border-0 file:text-xs file:font-semibold file:bg-[var(--bg-subtle)] file:text-[var(--text-primary)] hover:file:bg-[var(--bg-card-hover)] cursor-pointer"
            />
          </div>

          <!-- Raw Input Textarea -->
          <div>
            <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">O Pegar Contenido JSON / YAML del Bundle</label>
            <textarea
              bind:value={importRawInput}
              rows={8}
              placeholder="Pegue aquí el contenido del archivo agent-bundle.json..."
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl p-3 text-xs font-mono text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] leading-relaxed resize-none"
            ></textarea>
          </div>

          {#if importError}
            <div class="p-3 rounded-xl bg-rose-500/10 border border-rose-500/30 text-rose-400 flex items-center gap-2">
              <AlertTriangle size={15} class="flex-shrink-0" />
              <span>{importError}</span>
            </div>
          {/if}
        </div>

        <!-- Footer -->
        <div class="px-5 py-3 border-t border-[var(--border-subtle)] bg-[var(--bg-subtle)] flex items-center justify-end gap-2">
          <button
            onclick={() => (isImportModalOpen = false)}
            class="px-3.5 py-1.5 rounded-lg text-xs font-semibold hover:bg-[var(--bg-card-hover)] text-[var(--text-muted)] cursor-pointer"
          >
            Cancelar
          </button>
          <button
            onclick={handleImportAgent}
            disabled={isImporting || !importRawInput.trim()}
            class="px-4 py-1.5 rounded-lg btn-primary font-bold text-xs flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
          >
            <UploadCloud size={14} class={isImporting ? 'animate-spin' : ''} />
            <span>{isImporting ? 'Importando...' : 'Confirmar Importación'}</span>
          </button>
        </div>
      </div>
    </div>
  {/if}

  {#if isFactoryModalOpen}
    <AgentFactoryModal
      {projectId}
      isOpen={isFactoryModalOpen}
      onClose={() => { isFactoryModalOpen = false; }}
      onAgentCreated={(createdAgent) => {
        isFactoryModalOpen = false;
        if (onAgentImported) {
          onAgentImported();
        }
        if (onOpenStudio && createdAgent) {
          onOpenStudio(createdAgent);
        }
      }}
    />
  {/if}

  {#if isMcpModalOpen}
    <McpConnectModal
      isOpen={isMcpModalOpen}
      {projectId}
      {agents}
      onClose={() => (isMcpModalOpen = false)}
    />
  {/if}

  {#if contextImportAgent}
    <ContextImportModal agent={contextImportAgent} onClose={() => (contextImportAgent = null)} />
  {/if}
</div>
