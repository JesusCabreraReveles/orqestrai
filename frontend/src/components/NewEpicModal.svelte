<script lang="ts">
  import { X, Plus, Layers, Palette } from 'lucide-svelte';

  interface Props {
    isOpen: boolean;
    projectId: string;
    onClose: () => void;
    onSubmit: (data: {
      title: string;
      description?: string;
      color?: string;
    }) => void;
  }

  let { isOpen, projectId, onClose, onSubmit }: Props = $props();

  let title = $state('');
  let description = $state('');
  let selectedColor = $state('#06b6d4');

  const colorPresets = [
    { label: 'Cian', hex: '#06b6d4' },
    { label: 'Púrpura', hex: '#a855f7' },
    { label: 'Esmeralda', hex: '#10b981' },
    { label: 'Ámbar', hex: '#f59e0b' },
    { label: 'Rosa', hex: '#f43f5e' },
    { label: 'Azul', hex: '#3b82f6' },
  ];

  function handleFormSubmit(e: Event) {
    e.preventDefault();
    if (!title.trim()) return;
    onSubmit({
      title: title.trim(),
      description: description.trim() || undefined,
      color: selectedColor,
    });
    title = '';
    description = '';
    onClose();
  }
</script>

{#if isOpen}
  <div class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4 select-none">
    <div class="w-full max-w-md rounded-2xl bg-[var(--bg-card)] border border-[var(--border-bright)] shadow-2xl p-6 relative">
      <button
        onclick={onClose}
        class="absolute top-4 right-4 text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
      >
        <X size={18} />
      </button>

      <div class="flex items-center gap-2 mb-1">
        <Layers size={18} class="text-[var(--accent-purple)]" />
        <h3 class="text-sm font-bold text-[var(--text-primary)]">Crear Nueva Épica</h3>
      </div>
      <p class="text-xs text-[var(--text-muted)] mb-4">
        Una épica agrupa múltiples historias de usuario bajo un objetivo mayor.
      </p>

      <form onsubmit={handleFormSubmit} class="space-y-3.5">
        <div>
          <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Título de la Épica</label>
          <input
            type="text"
            bind:value={title}
            placeholder="ej: Módulo de Autenticación & Seguridad"
            required
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
          />
        </div>

        <div>
          <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Descripción / Alcance</label>
          <textarea
            bind:value={description}
            rows="3"
            placeholder="Objetivo principal, límites de alcance y resultados esperados..."
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] resize-none"
          ></textarea>
        </div>

        <div>
          <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1.5">Color Identificador</label>
          <div class="flex items-center gap-2">
            {#each colorPresets as preset}
              <button
                type="button"
                onclick={() => (selectedColor = preset.hex)}
                style="background-color: {preset.hex}"
                class="w-7 h-7 rounded-lg transition-transform cursor-pointer border {selectedColor === preset.hex ? 'scale-110 ring-2 ring-white border-white' : 'opacity-80 border-transparent hover:opacity-100'}"
                title={preset.label}
              ></button>
            {/each}
          </div>
        </div>

        <div class="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
          <button
            type="button"
            onclick={onClose}
            class="px-3.5 py-2 rounded-lg text-xs font-semibold text-[var(--text-muted)] hover:bg-[var(--bg-subtle)] transition-colors cursor-pointer"
          >
            Cancelar
          </button>
          <button
            type="submit"
            class="flex items-center gap-1.5 px-4 py-2 rounded-lg btn-primary font-semibold text-xs cursor-pointer active:scale-98"
          >
            <Plus size={14} />
            <span>Crear Épica</span>
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}
