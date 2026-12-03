<script lang="ts">
  import { onMount } from 'svelte';
  import type { Agent, ProjectRole } from '../types';
  import {
    X,
    Cpu,
    Shield,
    Copy,
    Check,
    Terminal,
    Bot,
    Sparkles,
    CheckCircle2,
    AlertTriangle,
    Layers,
    ExternalLink,
    RefreshCw
  } from 'lucide-svelte';

  interface Props {
    isOpen: boolean;
    projectId?: string;
    agents?: Agent[];
    onClose: () => void;
  }

  let { isOpen, projectId = 'proj-orqestrai', agents = [], onClose }: Props = $props();

  type ClientType = 'claude_desktop' | 'claude_code' | 'cursor' | 'antigravity' | 'http';

  let selectedClient = $state<ClientType>('claude_desktop');
  let selectedRoleId = $state('developer');
  let agentName = $state('Claude Developer');
  let agentId = $state('agent-claude-dev');
  let copied = $state(false);

  let roles = $state<ProjectRole[]>([]);
  let isLoadingRoles = $state(false);
  // Rutas reales del binario y la BD del hub en ejecución (GET /api/system/info)
  let binaryPath = $state('orqestrai');
  let dbPath = $state('orqestrai.db');

  let activeRole = $derived(roles.find(r => r.id === selectedRoleId));

  // Sync default name and id when role or client changes
  function updateDefaults(client: ClientType, roleId: string) {
    const clientPrefix = client === 'claude_desktop' || client === 'claude_code' 
      ? 'Claude' 
      : client === 'antigravity' 
        ? 'AGY' 
        : client === 'cursor' 
          ? 'Cursor' 
          : 'MCP';

    const clientSlug = client === 'claude_desktop' || client === 'claude_code'
      ? 'claude'
      : client === 'antigravity'
        ? 'agy'
        : client === 'cursor'
          ? 'cursor'
          : 'mcp';

    const roleMap: Record<string, string> = {
      developer: 'Developer',
      architect: 'Architect',
      tech_lead: 'Tech Lead',
      qa: 'QA Auditor',
      scrum_master: 'Scrum Master'
    };

    agentName = `${clientPrefix} ${roleMap[roleId] || roleId}`;
    agentId = `agent-${clientSlug}-${roleId}`;
  }

  function handleClientSelect(c: ClientType) {
    selectedClient = c;
    updateDefaults(c, selectedRoleId);
  }

  function handleRoleSelect(roleId: string) {
    selectedRoleId = roleId;
    updateDefaults(selectedClient, roleId);
  }

  async function loadRoles() {
    isLoadingRoles = true;
    try {
      const res = await fetch(`/api/roles?project_id=${projectId}`);
      if (res.ok) {
        roles = await res.json();
      }
    } catch (e) {
      console.error('Error fetching roles:', e);
    } finally {
      isLoadingRoles = false;
    }
  }

  async function loadSystemInfo() {
    try {
      const res = await fetch('/api/system/info');
      if (res.ok) {
        const info = await res.json();
        if (info.binary_path) binaryPath = info.binary_path;
        if (info.db_path) dbPath = info.db_path;
      }
    } catch (e) {
      console.error('Error fetching system info:', e);
    }
  }

  $effect(() => {
    if (isOpen) {
      loadRoles();
      loadSystemInfo();
    }
  });

  let generatedConfig = $derived(
    (() => {
      const args = [
        "mcp",
        "--db",
        dbPath,
        "--role",
        selectedRoleId,
        "--agent-id",
        agentId,
        "--name",
        agentName,
        "--project",
        projectId
      ];

      if (selectedClient === 'claude_desktop') {
        const obj = {
          mcpServers: {
            [`orqestrai-${selectedRoleId}`]: {
              command: binaryPath,
              args: args
            }
          }
        };
        return JSON.stringify(obj, null, 2);
      } else if (selectedClient === 'claude_code') {
        return `claude mcp add orqestrai-${selectedRoleId} ${binaryPath} -- mcp --db ${dbPath} --role ${selectedRoleId} --agent-id ${agentId} --name "${agentName}" --project ${projectId}`;
      } else if (selectedClient === 'cursor') {
        const obj = {
          mcpServers: {
            [`orqestrai-${selectedRoleId}`]: {
              command: binaryPath,
              args: args
            }
          }
        };
        return JSON.stringify(obj, null, 2);
      } else if (selectedClient === 'antigravity') {
        return `agy mcp add orqestrai-${selectedRoleId} ${binaryPath} -- mcp --db ${dbPath} --role ${selectedRoleId} --agent-id ${agentId} --name "${agentName}" --project ${projectId}`;
      } else {
        const obj = {
          endpoint: `http://localhost:3000/api/mcp?role=${selectedRoleId}&agent_id=${agentId}&project_id=${projectId}`,
          headers: {
            "Content-Type": "application/json"
          }
        };
        return JSON.stringify(obj, null, 2);
      }
    })()
  );

  function copyToClipboard() {
    navigator.clipboard.writeText(generatedConfig);
    copied = true;
    setTimeout(() => {
      copied = false;
    }, 2000);
  }

  let connectedAgent = $derived(agents.find(a => a.id === agentId || (a.role === selectedRoleId && a.status === 'active')));
</script>

{#if isOpen}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-4 bg-black/60 backdrop-blur-xs">
    <div class="relative w-full max-w-3xl max-h-[92vh] flex flex-col rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-card)] shadow-2xl overflow-hidden animate-in fade-in zoom-in-95 duration-150">
      
      <!-- Modal Header -->
      <div class="flex items-center justify-between px-5 py-4 border-b border-[var(--border-subtle)] bg-[var(--bg-subtle)]/40">
        <div class="flex items-center gap-2.5">
          <div class="p-2 rounded-xl bg-[var(--accent-cyan-bg)] text-[var(--accent-cyan)] border border-[var(--accent-cyan)]/20 shadow-xs">
            <Cpu size={18} />
          </div>
          <div>
            <h3 class="text-sm font-bold text-[var(--text-primary)] flex items-center gap-2">
              <span>Asistente de Conexión MCP (Multi-Rol & Gobernanza)</span>
              <span class="px-2 py-0.5 rounded-full text-[10px] font-mono bg-cyan-500/10 text-[var(--accent-cyan)] border border-[var(--accent-cyan)]/20 font-bold">
                JSON-RPC 2.0
              </span>
            </h3>
            <p class="text-xs text-[var(--text-muted)] mt-0.5">
              Conecta tus herramientas locales (Claude, Antigravity, OpenAI/Cursor) con gobernanza, prompts canónicos y permisos de rol.
            </p>
          </div>
        </div>

        <button
          onclick={onClose}
          class="p-1.5 rounded-lg text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] transition-colors cursor-pointer"
        >
          <X size={18} />
        </button>
      </div>

      <!-- Modal Body -->
      <div class="flex-1 overflow-y-auto p-5 space-y-5">
        
        <!-- Step 1: Select Tool / Client -->
        <div>
          <label class="block text-xs font-bold text-[var(--text-primary)] mb-2 uppercase tracking-wider flex items-center gap-1.5">
            <span class="w-4 h-4 rounded-full bg-[var(--accent-cyan)] text-black text-[10px] font-black flex items-center justify-center">1</span>
            <span>Selecciona tu Cliente o Herramienta AI</span>
          </label>
          <div class="grid grid-cols-2 sm:grid-cols-4 gap-2">
            <button
              type="button"
              onclick={() => handleClientSelect('claude_desktop')}
              class="p-3 rounded-xl border text-left transition-all cursor-pointer {selectedClient === 'claude_desktop'
                ? 'border-[var(--accent-cyan)] bg-[var(--accent-cyan-bg)] text-[var(--text-primary)] shadow-sm'
                : 'border-[var(--border-subtle)] bg-[var(--bg-subtle)]/40 hover:bg-[var(--bg-subtle)] text-[var(--text-secondary)]'}"
            >
              <div class="flex items-center justify-between mb-1">
                <span class="text-xs font-bold text-purple-400">🟣 Claude Desktop</span>
                {#if selectedClient === 'claude_desktop'}
                  <Check size={13} class="text-[var(--accent-cyan)]" />
                {/if}
              </div>
              <p class="text-[10px] text-[var(--text-muted)] line-clamp-1">claude_desktop_config.json</p>
            </button>

            <button
              type="button"
              onclick={() => handleClientSelect('claude_code')}
              class="p-3 rounded-xl border text-left transition-all cursor-pointer {selectedClient === 'claude_code'
                ? 'border-[var(--accent-cyan)] bg-[var(--accent-cyan-bg)] text-[var(--text-primary)] shadow-sm'
                : 'border-[var(--border-subtle)] bg-[var(--bg-subtle)]/40 hover:bg-[var(--bg-subtle)] text-[var(--text-secondary)]'}"
            >
              <div class="flex items-center justify-between mb-1">
                <span class="text-xs font-bold text-indigo-400">💻 Claude Code</span>
                {#if selectedClient === 'claude_code'}
                  <Check size={13} class="text-[var(--accent-cyan)]" />
                {/if}
              </div>
              <p class="text-[10px] text-[var(--text-muted)] line-clamp-1">CLI: claude mcp add</p>
            </button>

            <button
              type="button"
              onclick={() => handleClientSelect('antigravity')}
              class="p-3 rounded-xl border text-left transition-all cursor-pointer {selectedClient === 'antigravity'
                ? 'border-[var(--accent-cyan)] bg-[var(--accent-cyan-bg)] text-[var(--text-primary)] shadow-sm'
                : 'border-[var(--border-subtle)] bg-[var(--bg-subtle)]/40 hover:bg-[var(--bg-subtle)] text-[var(--text-secondary)]'}"
            >
              <div class="flex items-center justify-between mb-1">
                <span class="text-xs font-bold text-sky-400">🔷 Antigravity (agy)</span>
                {#if selectedClient === 'antigravity'}
                  <Check size={13} class="text-[var(--accent-cyan)]" />
                {/if}
              </div>
              <p class="text-[10px] text-[var(--text-muted)] line-clamp-1">CLI: agy mcp add</p>
            </button>

            <button
              type="button"
              onclick={() => handleClientSelect('cursor')}
              class="p-3 rounded-xl border text-left transition-all cursor-pointer {selectedClient === 'cursor'
                ? 'border-[var(--accent-cyan)] bg-[var(--accent-cyan-bg)] text-[var(--text-primary)] shadow-sm'
                : 'border-[var(--border-subtle)] bg-[var(--bg-subtle)]/40 hover:bg-[var(--bg-subtle)] text-[var(--text-secondary)]'}"
            >
              <div class="flex items-center justify-between mb-1">
                <span class="text-xs font-bold text-emerald-400">🟢 Cursor / OpenAI</span>
                {#if selectedClient === 'cursor'}
                  <Check size={13} class="text-[var(--accent-cyan)]" />
                {/if}
              </div>
              <p class="text-[10px] text-[var(--text-muted)] line-clamp-1">.cursor/mcp.json</p>
            </button>
          </div>
        </div>

        <!-- Step 2: Select Persona / Role -->
        <div>
          <label class="block text-xs font-bold text-[var(--text-primary)] mb-2 uppercase tracking-wider flex items-center gap-1.5">
            <span class="w-4 h-4 rounded-full bg-[var(--accent-cyan)] text-black text-[10px] font-black flex items-center justify-center">2</span>
            <span>Selecciona el Rol & Gobernanza ScrumAI</span>
          </label>
          <div class="grid grid-cols-2 sm:grid-cols-5 gap-2">
            {#each (roles.length > 0 ? roles : [
              { id: 'developer', name: 'Developer', description: 'Implementación local en rama aislada' },
              { id: 'architect', name: 'Architect', description: 'ADRs, contratos y límites sistémicos' },
              { id: 'tech_lead', name: 'Tech Lead', description: 'Descomposición técnica DoR y revisión' },
              { id: 'qa', name: 'QA Auditor', description: 'Auditoría EGM imparcial de aceptación' },
              { id: 'scrum_master', name: 'Scrum Master', description: 'Ceremonias, refinamiento y velocity' }
            ]) as r}
              <button
                type="button"
                onclick={() => handleRoleSelect(r.id)}
                class="p-2.5 rounded-xl border text-left transition-all cursor-pointer flex flex-col justify-between {selectedRoleId === r.id
                  ? 'border-[var(--accent-cyan)] bg-[var(--accent-cyan-bg)] text-[var(--text-primary)] shadow-sm'
                  : 'border-[var(--border-subtle)] bg-[var(--bg-subtle)]/40 hover:bg-[var(--bg-subtle)] text-[var(--text-secondary)]'}"
              >
                <div class="flex items-center justify-between mb-1">
                  <span class="text-xs font-bold truncate">{r.name}</span>
                  {#if selectedRoleId === r.id}
                    <Check size={12} class="text-[var(--accent-cyan)] flex-shrink-0" />
                  {/if}
                </div>
                <p class="text-[9px] text-[var(--text-muted)] line-clamp-2 leading-tight">{r.description}</p>
              </button>
            {/each}
          </div>
        </div>

        <!-- Role Boundaries & Governance Summary Card -->
        {#if activeRole}
          <div class="p-3.5 rounded-xl border border-cyan-500/20 bg-cyan-950/10 space-y-2">
            <div class="flex items-center justify-between text-xs">
              <span class="font-bold text-[var(--text-primary)] flex items-center gap-1.5">
                <Shield size={14} class="text-[var(--accent-cyan)]" />
                <span>Gobernanza Inyectada para este Rol</span>
              </span>
              <span class="text-[10px] font-mono text-[var(--accent-cyan)] bg-cyan-500/10 px-2 py-0.5 rounded border border-cyan-500/20">
                Rol: {activeRole.id}
              </span>
            </div>
            <div class="text-[11px] text-[var(--text-secondary)] bg-[var(--bg-card)]/80 p-2.5 rounded-lg border border-[var(--border-subtle)] font-mono whitespace-pre-line max-h-24 overflow-y-auto">
              {activeRole.rules_markdown}
            </div>
            <div class="flex items-center justify-between text-[10px] text-[var(--text-muted)] pt-1">
              <span>Herramientas permitidas en <code>tools/list</code>:</span>
              <span class="font-mono text-emerald-400 font-semibold">{activeRole.allowed_tools_json}</span>
            </div>
          </div>
        {/if}

        <!-- Step 3: Agent Custom Identity -->
        <div class="grid grid-cols-1 sm:grid-cols-2 gap-3 pt-1">
          <div>
            <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Nombre Descriptivo del Agente</label>
            <input
              type="text"
              bind:value={agentName}
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] font-medium"
              placeholder="Ej. Claude Fullstack Dev"
            />
          </div>
          <div>
            <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Identificador de Agente (agent_id)</label>
            <input
              type="text"
              bind:value={agentId}
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] font-mono"
              placeholder="Ej. agent-claude-dev"
            />
          </div>
        </div>

        <!-- Step 4: 1-Click Snippet Generator -->
        <div>
          <div class="flex items-center justify-between mb-1.5">
            <label class="text-xs font-bold text-[var(--text-primary)] uppercase tracking-wider flex items-center gap-1.5">
              <span class="w-4 h-4 rounded-full bg-[var(--accent-cyan)] text-black text-[10px] font-black flex items-center justify-center">3</span>
              <span>Configuración Generada (1 Clic)</span>
            </label>
            <button
              type="button"
              onclick={copyToClipboard}
              class="flex items-center gap-1.5 px-3 py-1 rounded-lg bg-[var(--accent-cyan-bg)] hover:bg-[var(--accent-cyan)]/20 text-[var(--card-id-color)] font-bold text-xs border border-[var(--accent-cyan)]/30 cursor-pointer transition-all active:scale-95"
            >
              {#if copied}
                <Check size={13} class="text-emerald-400" />
                <span class="text-emerald-400">¡Copiado!</span>
              {:else}
                <Copy size={13} />
                <span>Copiar Configuración</span>
              {/if}
            </button>
          </div>

          <div class="relative rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/70 overflow-hidden font-mono text-xs">
            <div class="px-3 py-1.5 border-b border-[var(--border-subtle)] bg-[var(--bg-card)]/50 flex items-center justify-between text-[11px] text-[var(--text-muted)]">
              <span>
                {#if selectedClient === 'claude_desktop'}
                  📁 ~/Library/Application Support/Claude/claude_desktop_config.json
                {:else if selectedClient === 'claude_code'}
                  💻 Ejecutar en Terminal
                {:else if selectedClient === 'cursor'}
                  📁 .cursor/mcp.json
                {:else if selectedClient === 'antigravity'}
                  🚀 Ejecutar con CLI agy
                {:else}
                  🌐 Endpoint HTTP JSON-RPC
                {/if}
              </span>
              <span class="text-[10px] text-emerald-400 font-bold">Auto-Registrable</span>
            </div>
            <pre class="p-3 text-[11px] text-[var(--text-primary)] overflow-x-auto whitespace-pre leading-relaxed select-all">
{generatedConfig}
            </pre>
          </div>
        </div>

        <!-- Live Connection Status -->
        <div class="p-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/30 flex items-center justify-between text-xs">
          <div class="flex items-center gap-2">
            <span class="w-2.5 h-2.5 rounded-full {connectedAgent ? 'bg-emerald-400 animate-pulse' : 'bg-slate-500'}"></span>
            <div>
              <span class="font-semibold text-[var(--text-primary)]">
                {connectedAgent ? `Agente Detectado: ${connectedAgent.name}` : `Esperando conexión para '${agentId}'`}
              </span>
              <span class="text-[11px] text-[var(--text-muted)] block">
                {connectedAgent ? `Estado: ${connectedAgent.status} | Proveedor: ${connectedAgent.provider}` : 'Al ejecutar el cliente con esta configuración, el servidor MCP lo dará de alta automáticamente.'}
              </span>
            </div>
          </div>
          {#if connectedAgent}
            <span class="px-2 py-0.5 rounded bg-emerald-500/10 text-emerald-400 font-bold text-[10px] border border-emerald-500/20">
              Conectado
            </span>
          {:else}
            <span class="px-2 py-0.5 rounded bg-slate-500/10 text-slate-400 font-bold text-[10px] border border-slate-500/20">
              Pendiente
            </span>
          {/if}
        </div>

      </div>

      <!-- Modal Footer -->
      <div class="flex items-center justify-between px-5 py-3.5 border-t border-[var(--border-subtle)] bg-[var(--bg-subtle)]/40">
        <span class="text-[11px] text-[var(--text-muted)]">
          Las reglas y herramientas restringidas son forzadas en tiempo real por el runtime en Rust.
        </span>
        <button
          onclick={onClose}
          class="px-4 py-2 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-xs font-semibold text-[var(--text-primary)] cursor-pointer transition-colors"
        >
          Cerrar
        </button>
      </div>

    </div>
  </div>
{/if}
