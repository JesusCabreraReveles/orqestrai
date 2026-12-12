<script lang="ts">
  import { requires } from '../../auth.svelte';
  import { onMount } from 'svelte';
  import type { ProjectRole } from '../../types';
  import { lineDiff } from '../../lineDiff';
  import {
    Shield,
    Bot,
    Save,
    RotateCcw,
    Check,
    AlertCircle,
    Cpu,
    ExternalLink,
    Lock,
    Key,
    Sliders,
    Sparkles,
    CheckCircle2,
    History,
  } from 'lucide-svelte';

  interface RoleVersion {
    id: string;
    role_id: string;
    version: number;
    name: string;
    description: string;
    rules_markdown: string;
    allowed_tools_json: string;
    system_prompt_template: string;
    author_id: string | null;
    note: string | null;
    created_at: string;
  }

  interface Props {
    projectId?: string;
    onOpenMcpWizard?: (roleId: string) => void;
  }

  let { projectId = 'proj-orqestrai', onOpenMcpWizard }: Props = $props();

  let roles = $state<ProjectRole[]>([]);
  let selectedRoleId = $state('developer');
  let isLoading = $state(false);
  let isSaving = $state(false);
  let saveSuccess = $state(false);
  let errorMessage = $state<string | null>(null);

  // Editable fields for active role
  let editName = $state('');
  let editDescription = $state('');
  let editRules = $state('');
  let editAllowedTools = $state('');
  let editPromptTemplate = $state('');

  let activeRole = $derived(roles.find(r => r.id === selectedRoleId));

  // Historial de versiones del rol seleccionado
  let versions = $state<RoleVersion[]>([]);
  let showHistory = $state(false);
  let viewedVersion = $state<number | null>(null);
  let changeNote = $state('');
  let isRestoring = $state(false);

  let currentVersion = $derived(versions.length > 0 ? versions[0].version : null);
  let viewed = $derived(versions.find(v => v.version === viewedVersion) ?? null);
  let viewedPrev = $derived(viewed ? versions.find(v => v.version === viewed.version - 1) ?? null : null);
  const FIELDS: { key: keyof RoleVersion; label: string }[] = [
    { key: 'rules_markdown', label: 'Reglas' },
    { key: 'allowed_tools_json', label: 'Herramientas MCP' },
    { key: 'system_prompt_template', label: 'Plantilla de prompt' },
    { key: 'name', label: 'Nombre' },
    { key: 'description', label: 'Descripción' },
  ];
  let viewedChanges = $derived(
    viewed
      ? FIELDS.filter(f => !viewedPrev || viewedPrev[f.key] !== viewed[f.key]).map(f => ({
          label: f.label,
          lines: lineDiff(viewedPrev ? String(viewedPrev[f.key]) : '', String(viewed[f.key])),
        }))
      : []
  );

  async function loadVersions(roleId: string) {
    try {
      const res = await fetch(`/api/roles/${encodeURIComponent(roleId)}/versions`);
      if (res.ok) {
        versions = await res.json();
        if (viewedVersion !== null && !versions.some(v => v.version === viewedVersion)) viewedVersion = null;
      }
    } catch {
      versions = [];
    }
  }

  async function restoreVersion(version: number) {
    if (!activeRole) return;
    isRestoring = true;
    errorMessage = null;
    try {
      const res = await fetch(`/api/roles/${encodeURIComponent(activeRole.id)}/versions/${version}/restore`, { method: 'POST' });
      if (res.ok) {
        const data: { role: ProjectRole; version: number } = await res.json();
        roles = roles.map(r => (r.id === data.role.id ? data.role : r));
        selectRole(data.role);
        await loadVersions(data.role.id);
        viewedVersion = data.version;
        saveSuccess = true;
        setTimeout(() => (saveSuccess = false), 3000);
      } else {
        errorMessage = `No se pudo restaurar: ${await res.text()}`;
      }
    } catch {
      errorMessage = 'Error de conexión al restaurar la versión.';
    } finally {
      isRestoring = false;
    }
  }

  function fmtDate(s: string): string {
    const d = new Date(/[zZ]|[+-]\d\d:?\d\d$/.test(s) ? s : s.replace(' ', 'T') + 'Z');
    return isNaN(d.getTime()) ? s : d.toLocaleString();
  }

  async function loadRoles() {
    isLoading = true;
    errorMessage = null;
    try {
      const res = await fetch(`/api/roles?project_id=${projectId}`);
      if (res.ok) {
        roles = await res.json();
        if (roles.length > 0 && !roles.some(r => r.id === selectedRoleId)) {
          selectRole(roles[0]);
        } else if (activeRole) {
          selectRole(activeRole);
        }
      } else {
        errorMessage = 'No se pudieron cargar los roles del proyecto.';
      }
    } catch (e) {
      errorMessage = 'Error de conexión al cargar roles.';
    } finally {
      isLoading = false;
    }
  }

  function selectRole(role: ProjectRole) {
    selectedRoleId = role.id;
    editName = role.name;
    editDescription = role.description;
    editRules = role.rules_markdown;
    editAllowedTools = role.allowed_tools_json;
    editPromptTemplate = role.system_prompt_template;
    saveSuccess = false;
    errorMessage = null;
    changeNote = '';
    if (viewedVersion !== null && versions[0]?.role_id !== role.id) viewedVersion = null;
    loadVersions(role.id);
  }

  async function saveRole() {
    if (!activeRole) return;
    isSaving = true;
    saveSuccess = false;
    errorMessage = null;

    try {
      const payload = {
        name: editName,
        description: editDescription,
        rules_markdown: editRules,
        allowed_tools_json: editAllowedTools,
        system_prompt_template: editPromptTemplate,
        change_note: changeNote.trim() || null,
      };

      const res = await fetch(`/api/roles/${activeRole.id}?project_id=${projectId}`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });

      if (res.ok) {
        const updated: ProjectRole = await res.json();
        roles = roles.map(r => r.id === updated.id ? updated : r);
        changeNote = '';
        await loadVersions(updated.id);
        saveSuccess = true;
        setTimeout(() => {
          saveSuccess = false;
        }, 3000);
      } else {
        const err = await res.text();
        errorMessage = `Error al guardar: ${err}`;
      }
    } catch (e) {
      errorMessage = 'Error de conexión al guardar cambios.';
    } finally {
      isSaving = false;
    }
  }

  onMount(() => {
    loadRoles();
  });
</script>

<div class="flex-1 flex flex-col min-h-0 select-none overflow-y-auto pr-1 space-y-4">
  <!-- Header -->
  <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)] flex-wrap gap-2">
    <div>
      <div class="flex items-center gap-2">
        <Shield size={20} class="text-[var(--accent-cyan)]" />
        <h2 class="text-base font-bold text-[var(--text-primary)]">Roles & Motor de Reglas de Gobernanza ScrumAI</h2>
      </div>
      <p class="text-xs text-[var(--text-muted)] mt-0.5">
        Configura responsabilidades, reglas estrictas de ejecución, límites de herramientas y prompts de sistema para cada rol.
      </p>
    </div>

    <div class="flex items-center gap-2">
      {#if onOpenMcpWizard}
        <button
          onclick={() => onOpenMcpWizard(selectedRoleId)}
          class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[var(--accent-cyan-bg)] hover:bg-[var(--accent-cyan)]/20 border border-[var(--accent-cyan)]/30 font-bold text-xs text-[var(--card-id-color)] cursor-pointer active:scale-98 shadow-xs"
          title="Conectar agentes externos (Claude, agy, Cursor) a este rol por MCP"
        >
          <Cpu size={14} />
          <span>🔌 Conectar MCP para este Rol</span>
        </button>
      {/if}
    </div>
  </div>

  {#if errorMessage}
    <div class="p-3 rounded-xl border border-rose-500/30 bg-rose-500/10 text-rose-400 text-xs flex items-center justify-between">
      <div class="flex items-center gap-2">
        <AlertCircle size={15} />
        <span>{errorMessage}</span>
      </div>
      <button onclick={() => (errorMessage = null)} class="hover:underline font-bold text-[11px]">Descartar</button>
    </div>
  {/if}

  {#if saveSuccess}
    <div class="p-3 rounded-xl border border-emerald-500/30 bg-emerald-500/10 text-emerald-400 text-xs flex items-center gap-2 animate-in fade-in">
      <CheckCircle2 size={15} />
      <span>¡Gobernanza y reglas del rol guardadas exitosamente en la base de datos!</span>
    </div>
  {/if}

  <!-- Main 2-Column Layout -->
  <div class="grid grid-cols-1 md:grid-cols-12 gap-4 flex-1">
    
    <!-- Roles Column (Left 4 cols) -->
    <div class="md:col-span-4 space-y-2">
      <div class="text-xs font-bold text-[var(--text-secondary)] uppercase tracking-wider px-1">
        Roles Canónicos del Sistema ({roles.length})
      </div>

      <div class="space-y-1.5">
        {#each roles as r}
          <button
            type="button"
            onclick={() => selectRole(r)}
            class="w-full p-3 rounded-xl border text-left transition-all cursor-pointer {selectedRoleId === r.id
              ? 'border-[var(--accent-cyan)] bg-[var(--accent-cyan-bg)] text-[var(--text-primary)] shadow-sm'
              : 'border-[var(--border-subtle)] bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] text-[var(--text-secondary)]'}"
          >
            <div class="flex items-center justify-between mb-1">
              <span class="text-xs font-bold {selectedRoleId === r.id ? 'text-[var(--card-id-color)]' : 'text-[var(--text-primary)]'}">
                {r.name}
              </span>
              <span class="text-[9px] font-mono px-1.5 py-0.5 rounded bg-[var(--bg-subtle)] text-[var(--text-muted)] border border-[var(--border-subtle)]">
                {r.id}
              </span>
            </div>
            <p class="text-[11px] text-[var(--text-muted)] line-clamp-2 leading-relaxed">
              {r.description}
            </p>
          </button>
        {/each}
      </div>
    </div>

    <!-- Role Detail & Editor Column (Right 8 cols) -->
    <div class="md:col-span-8 flex flex-col space-y-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] p-4 shadow-sm">
      {#if activeRole}
        <div class="flex items-start justify-between gap-3 border-b border-[var(--border-subtle)] pb-3 flex-wrap">
          <div class="min-w-0 flex-1">
            <div class="flex items-center gap-2">
              <span class="font-mono text-xs px-2 py-0.5 rounded bg-cyan-500/10 text-[var(--accent-cyan)] border border-[var(--accent-cyan)]/20 font-bold">
                {activeRole.id}
              </span>
              <h3 class="text-sm font-bold text-[var(--text-primary)]">{editName}</h3>
            </div>
            <p class="text-xs text-[var(--text-muted)] mt-0.5">
              Edita las restricciones de comportamiento, herramientas MCP expuestas y el prompt de alineación Scrum.
            </p>
            <div class="flex items-center gap-2 mt-2">
                {#if currentVersion !== null}
                  <span class="text-[10px] font-bold px-1.5 py-0.5 rounded bg-[var(--bg-subtle)] text-[var(--text-secondary)] border border-[var(--border-subtle)]" title="Versión vigente de las reglas">
                    v{currentVersion}
                  </span>
                {/if}
                <button
                  type="button"
                  onclick={() => (showHistory = !showHistory)}
                  class="flex items-center gap-1 text-[10px] font-semibold px-2 py-0.5 rounded border border-[var(--border-subtle)] hover:bg-[var(--bg-card-hover)] text-[var(--text-secondary)] cursor-pointer"
                >
                  <History size={11} />
                  Historial ({versions.length})
                </button>
            </div>
          </div>

          <div class="flex flex-col items-end gap-2">
          <input
            type="text"
            bind:value={changeNote}
            placeholder="Motivo del cambio (opcional)"
            class="w-48 bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-2 text-[11px] text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
          />
          <button
            use:requires={'admin'} onclick={saveRole}
            disabled={isSaving}
            class="flex items-center gap-1.5 px-4 py-2 rounded-lg bg-[var(--accent-cyan-bg)] hover:bg-[var(--accent-cyan)]/20 text-[var(--card-id-color)] border border-[var(--accent-cyan)]/30 font-bold text-xs cursor-pointer transition-all active:scale-95 disabled:opacity-50"
          >
            {#if isSaving}
              <div class="w-3.5 h-3.5 border-2 border-cyan-400 border-t-transparent rounded-full animate-spin"></div>
              <span>Guardando...</span>
            {:else}
              <Save size={14} />
              <span>Guardar Gobernanza</span>
            {/if}
          </button>
          </div>
        </div>

        {#if showHistory}
          <div class="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] p-3 space-y-3">
            <p class="text-[11px] text-[var(--text-muted)]">
              Cada cambio a este rol crea una versión. Restaurar una versión anterior también crea una nueva, así el historial nunca se pierde.
              Los turnos de los agentes guardan con qué versión trabajaron, para la retrospectiva.
            </p>
            <div class="grid grid-cols-1 lg:grid-cols-5 gap-3">
              <ul class="lg:col-span-2 space-y-1 max-h-72 overflow-y-auto pr-1">
                {#each versions as v (v.id)}
                  <li>
                    <button
                      type="button"
                      onclick={() => (viewedVersion = viewedVersion === v.version ? null : v.version)}
                      class="w-full text-left px-2.5 py-2 rounded-lg border cursor-pointer {viewedVersion === v.version
                        ? 'border-[var(--accent-cyan)] bg-[var(--accent-cyan-bg)]'
                        : 'border-[var(--border-subtle)] bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)]'}"
                    >
                      <div class="flex items-center justify-between gap-2">
                        <span class="text-[11px] font-bold text-[var(--text-primary)]">
                          v{v.version}{#if v.version === currentVersion}<span class="ml-1 font-semibold text-[var(--card-id-color)]">· vigente</span>{/if}
                        </span>
                        <span class="text-[10px] text-[var(--text-muted)] whitespace-nowrap">{fmtDate(v.created_at)}</span>
                      </div>
                      <div class="text-[10px] text-[var(--text-muted)] truncate">
                        {v.note ?? 'Sin nota'}{#if v.author_id}<span>&nbsp;· {v.author_id}</span>{/if}
                      </div>
                    </button>
                  </li>
                {/each}
              </ul>
              <div class="lg:col-span-3 min-w-0">
                {#if viewed}
                  <div class="flex items-center justify-between mb-2 gap-2">
                    <span class="text-[11px] font-bold text-[var(--text-primary)]">
                      {viewedPrev ? `Cambios de v${viewedPrev.version} a v${viewed.version}` : `Contenido de v${viewed.version}`}
                    </span>
                    {#if viewed.version !== currentVersion}
                      <button
                        type="button"
                        use:requires={'admin'}
                        onclick={() => restoreVersion(viewed!.version)}
                        disabled={isRestoring}
                        class="flex items-center gap-1 text-[10px] font-bold px-2 py-1 rounded border border-[var(--accent-cyan)]/30 bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] cursor-pointer disabled:opacity-50"
                      >
                        <RotateCcw size={11} />
                        Restaurar v{viewed.version}
                      </button>
                    {/if}
                  </div>
                  {#if viewedChanges.length === 0}
                    <p class="text-[11px] text-[var(--text-muted)]">Sin cambios de contenido respecto a la versión anterior.</p>
                  {/if}
                  {#each viewedChanges as ch (ch.label)}
                    <div class="mb-2">
                      <div class="text-[10px] font-bold text-[var(--text-secondary)] uppercase tracking-wider mb-1">{ch.label}</div>
                      <pre class="text-[10.5px] font-mono leading-relaxed rounded border border-[var(--border-subtle)] bg-[var(--bg-card)] p-2 overflow-x-auto max-h-56">{#each ch.lines as l}<div
                          class={l.kind === 'add' ? 'text-emerald-400 bg-emerald-500/10' : l.kind === 'del' ? 'text-rose-400 bg-rose-500/10 line-through' : 'text-[var(--text-muted)]'}>{l.kind === 'add' ? '+ ' : l.kind === 'del' ? '- ' : '  '}{l.text}</div>{/each}</pre>
                    </div>
                  {/each}
                {:else}
                  <p class="text-[11px] text-[var(--text-muted)] p-2">Elige una versión para ver qué cambió.</p>
                {/if}
              </div>
            </div>
          </div>
        {/if}

        <div class="space-y-3.5 flex-1 overflow-y-auto">
          <!-- Role Name & Description -->
          <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div>
              <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Nombre del Rol</label>
              <input
                type="text"
                bind:value={editName}
                class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] font-medium"
              />
            </div>
            <div>
              <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Descripción Breve</label>
              <input
                type="text"
                bind:value={editDescription}
                class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] font-medium"
              />
            </div>
          </div>

          <!-- Rules Markdown (Governance & Boundaries) -->
          <div>
            <div class="flex items-center justify-between mb-1">
              <label class="block text-xs font-bold text-[var(--text-primary)] flex items-center gap-1.5">
                <Lock size={12} class="text-[var(--accent-cyan)]" />
                <span>Reglas Fundamentales de Gobernanza (Markdown)</span>
              </label>
              <span class="text-[10px] text-[var(--text-muted)]">Inyectadas a MCP prompts y verificadas por el Hub</span>
            </div>
            <textarea
              bind:value={editRules}
              rows="6"
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg p-3 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] font-mono leading-relaxed resize-y"
              placeholder="- Escribe las reglas que este rol debe acatar..."
            ></textarea>
          </div>

          <!-- Allowed Tools JSON -->
          <div>
            <div class="flex items-center justify-between mb-1">
              <label class="block text-xs font-bold text-[var(--text-primary)] flex items-center gap-1.5">
                <Key size={12} class="text-amber-400" />
                <span>Herramientas MCP Permitidas (Filtrado de tools/list y tools/call)</span>
              </label>
              <span class="text-[10px] font-mono text-[var(--text-muted)]">Formato JSON Array</span>
            </div>
            <input
              type="text"
              bind:value={editAllowedTools}
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] font-mono"
              placeholder='["stories_next", "tasks_list", "decisions_create"] o ["*"]'
            />
            <p class="text-[10px] text-[var(--text-muted)] mt-1">
              Si un cliente MCP con este rol intenta llamar una herramienta fuera de este listado, el servidor rechazará la ejecución por Gobernanza ScrumAI.
            </p>
          </div>

          <!-- Canonical System Prompt Template -->
          <div>
            <div class="flex items-center justify-between mb-1">
              <label class="block text-xs font-bold text-[var(--text-primary)] flex items-center gap-1.5">
                <Sparkles size={12} class="text-indigo-400" />
                <span>Plantilla de System Prompt Canónico</span>
              </label>
              <span class="text-[10px] text-[var(--text-muted)]">Disponible en <code>prompts/get</code> para agentes</span>
            </div>
            <textarea
              bind:value={editPromptTemplate}
              rows="5"
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg p-3 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] font-mono leading-relaxed resize-y"
              placeholder="Instrucciones base de personalidad y metodología Scrum..."
            ></textarea>
          </div>
        </div>
      {:else}
        <div class="flex-1 flex flex-col items-center justify-center text-center p-8 text-[var(--text-muted)]">
          <Shield size={32} class="opacity-40 mb-2" />
          <p class="text-xs">Selecciona un rol en el panel lateral para inspeccionar y editar sus reglas de gobernanza.</p>
        </div>
      {/if}
    </div>

  </div>
</div>
