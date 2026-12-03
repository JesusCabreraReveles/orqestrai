<script lang="ts">
  import { onMount } from 'svelte';
  import type { Agent } from '../types';
  import { BookOpenText, X, UploadCloud, Trash2, Loader2, Eye, EyeOff } from 'lucide-svelte';

  interface ContextImport {
    id: string;
    agent_id: string;
    title: string;
    source_label?: string | null;
    content_md: string;
    char_count: number;
    is_active: boolean;
    created_at?: string | null;
  }

  interface Props {
    agent: Agent;
    onClose: () => void;
  }

  let { agent, onClose }: Props = $props();

  const MAX_CHARS = 400_000;
  const INJECT_LIMIT = 80_000;

  let imports = $state<ContextImport[]>([]);
  let title = $state('');
  let sourceLabel = $state('Sesión maestra de Claude (consola)');
  let content = $state('');
  let isSaving = $state(false);
  let isLoading = $state(true);
  let errorMsg = $state<string | null>(null);
  let okMsg = $state<string | null>(null);
  let fileInput: HTMLInputElement | undefined = $state();

  const charCount = $derived(content.length);
  const activeChars = $derived(imports.filter(i => i.is_active).reduce((a, i) => a + i.char_count, 0));

  async function loadImports() {
    isLoading = true;
    try {
      const res = await fetch(`/api/agents/${agent.id}/context-imports`);
      if (res.ok) imports = await res.json();
    } catch (e) {
      console.warn(e);
    } finally {
      isLoading = false;
    }
  }

  onMount(loadImports);

  async function handleFile(e: Event) {
    const file = (e.target as HTMLInputElement).files?.[0];
    if (!file) return;
    if (file.size > MAX_CHARS * 4) {
      errorMsg = 'El archivo es demasiado grande.';
      return;
    }
    content = await file.text();
    if (!title.trim()) title = file.name.replace(/\.(md|markdown|txt)$/i, '');
    errorMsg = null;
  }

  async function save() {
    errorMsg = null;
    okMsg = null;
    if (!title.trim() || !content.trim()) {
      errorMsg = 'Título y contenido son obligatorios.';
      return;
    }
    if (charCount > MAX_CHARS) {
      errorMsg = `Máximo ${MAX_CHARS.toLocaleString()} caracteres.`;
      return;
    }
    isSaving = true;
    try {
      const res = await fetch(`/api/agents/${agent.id}/context-imports`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ title, content, source_label: sourceLabel })
      });
      if (res.ok) {
        okMsg = `Contexto importado a ${agent.name}.`;
        title = '';
        content = '';
        if (fileInput) fileInput.value = '';
        await loadImports();
      } else {
        errorMsg = await res.text();
      }
    } catch (e) {
      errorMsg = 'Error al conectar con el servidor.';
    } finally {
      isSaving = false;
    }
  }

  async function toggle(item: ContextImport) {
    const res = await fetch(`/api/agents/${agent.id}/context-imports/${item.id}`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ is_active: !item.is_active })
    });
    if (res.ok) await loadImports();
  }

  async function remove(item: ContextImport) {
    if (!confirm(`¿Eliminar "${item.title}"?`)) return;
    const res = await fetch(`/api/agents/${agent.id}/context-imports/${item.id}`, { method: 'DELETE' });
    if (res.ok) await loadImports();
  }
</script>

<div class="fixed inset-0 z-50 bg-black/60 backdrop-blur-xs flex items-center justify-center p-4">
  <div class="bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-2xl p-5 max-w-2xl w-full max-h-[90vh] overflow-y-auto shadow-2xl space-y-4">
    <div class="flex items-start justify-between">
      <div class="flex items-center gap-2.5">
        <div class="p-2 rounded-xl bg-indigo-500/15 border border-indigo-500/30 text-indigo-300">
          <BookOpenText size={18} />
        </div>
        <div>
          <h3 class="text-sm font-bold text-[var(--text-primary)]">Importar Contexto Externo</h3>
          <p class="text-[11px] text-[var(--text-muted)]">Destino: {agent.name} · {agent.role}</p>
        </div>
      </div>
      <button onclick={onClose} class="text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer">
        <X size={18} />
      </button>
    </div>

    <p class="text-xs text-[var(--text-secondary)] leading-relaxed">
      Pega o sube un <code>.md</code> con el conocimiento de otro agente (p. ej. tu sesión maestra de Claude). Se
      antepondrá al prompt de este agente en cada turno del Runner y en Refinement Studio.
    </p>

    <div class="space-y-3 text-xs">
      <div class="grid grid-cols-2 gap-3">
        <div>
          <label for="ctx-title" class="font-semibold text-[var(--text-secondary)] block mb-1">Título *</label>
          <input id="ctx-title" bind:value={title} placeholder="ej. Mi producto: arquitectura y decisiones"
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl px-3 py-2 text-[var(--text-primary)] focus:outline-none focus:border-indigo-500" />
        </div>
        <div>
          <label for="ctx-source" class="font-semibold text-[var(--text-secondary)] block mb-1">Origen</label>
          <input id="ctx-source" bind:value={sourceLabel}
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl px-3 py-2 text-[var(--text-primary)] focus:outline-none focus:border-indigo-500" />
        </div>
      </div>

      <div>
        <div class="flex items-center justify-between mb-1">
          <label for="ctx-content" class="font-semibold text-[var(--text-secondary)]">Contenido (Markdown) *</label>
          <button type="button" onclick={() => fileInput?.click()}
            class="flex items-center gap-1 px-2 py-1 rounded-lg border border-[var(--border-subtle)] hover:bg-[var(--bg-subtle)] text-[var(--text-secondary)] cursor-pointer">
            <UploadCloud size={12} /> Subir .md
          </button>
          <input bind:this={fileInput} type="file" accept=".md,.markdown,.txt,text/markdown,text/plain" class="hidden" onchange={handleFile} />
        </div>
        <textarea id="ctx-content" bind:value={content} rows={10}
          placeholder="# Mi producto — contexto maestro&#10;..."
          class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl px-3 py-2 text-[var(--text-primary)] focus:outline-none focus:border-indigo-500 font-mono text-[11px] resize-y"></textarea>
        <div class="text-[10px] mt-1 {charCount > MAX_CHARS ? 'text-rose-400' : 'text-[var(--text-muted)]'}">
          {charCount.toLocaleString()} / {MAX_CHARS.toLocaleString()} caracteres
        </div>
      </div>
    </div>

    {#if errorMsg}
      <div class="text-xs text-rose-300 bg-rose-500/10 border border-rose-500/30 rounded-lg px-3 py-2">{errorMsg}</div>
    {/if}
    {#if okMsg}
      <div class="text-xs text-emerald-300 bg-emerald-500/10 border border-emerald-500/30 rounded-lg px-3 py-2">{okMsg}</div>
    {/if}

    <div class="flex justify-end">
      <button onclick={save} disabled={isSaving || !title.trim() || !content.trim()}
        class="px-4 py-2 rounded-xl text-xs font-semibold bg-indigo-600 hover:bg-indigo-500 text-white disabled:opacity-50 cursor-pointer flex items-center gap-1.5">
        {#if isSaving}<Loader2 size={13} class="animate-spin" />{:else}<UploadCloud size={13} />{/if}
        Importar a {agent.name}
      </button>
    </div>

    <div class="border-t border-[var(--border-subtle)] pt-3 space-y-2">
      <div class="flex items-center justify-between text-[11px]">
        <span class="font-bold text-[var(--text-primary)] uppercase tracking-wider">Importaciones del agente</span>
        <span class="{activeChars > INJECT_LIMIT ? 'text-amber-400' : 'text-[var(--text-muted)]'}">
          Activo: {activeChars.toLocaleString()} car. (se inyectan máx. {INJECT_LIMIT.toLocaleString()})
        </span>
      </div>
      {#if isLoading}
        <div class="text-xs text-[var(--text-muted)]">Cargando...</div>
      {:else if imports.length === 0}
        <div class="text-xs text-[var(--text-muted)]">Aún no hay contexto importado para este agente.</div>
      {:else}
        {#each imports as item}
          <div class="flex items-center justify-between gap-2 px-3 py-2 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-xs">
            <button
              type="button"
              onclick={() => {
                title = item.title;
                sourceLabel = item.source_label || '';
                content = item.content_md || '';
                okMsg = `Visualizando "${item.title}" (${item.char_count.toLocaleString()} caracteres guardados).`;
              }}
              class="min-w-0 text-left flex-1 cursor-pointer hover:opacity-85"
              title="Clic para ver el contenido guardado arriba"
            >
              <div class="font-semibold truncate {item.is_active ? 'text-[var(--text-primary)]' : 'text-[var(--text-muted)] line-through'}">{item.title}</div>
              <div class="text-[10px] text-[var(--text-muted)] truncate">
                {item.source_label || 'Sin origen'} · {item.char_count.toLocaleString()} car. · <span class="text-indigo-400 underline">Ver contenido</span>
              </div>
            </button>
            <div class="flex items-center gap-1 flex-shrink-0">
              <button onclick={() => toggle(item)} title={item.is_active ? 'Desactivar' : 'Activar'}
                class="p-1.5 rounded-md hover:bg-[var(--bg-card-hover)] text-[var(--text-secondary)] cursor-pointer">
                {#if item.is_active}<Eye size={13} />{:else}<EyeOff size={13} />{/if}
              </button>
              <button onclick={() => remove(item)} title="Eliminar"
                class="p-1.5 rounded-md hover:bg-rose-500/15 text-rose-400 cursor-pointer">
                <Trash2 size={13} />
              </button>
            </div>
          </div>
        {/each}
      {/if}
    </div>
  </div>
</div>
