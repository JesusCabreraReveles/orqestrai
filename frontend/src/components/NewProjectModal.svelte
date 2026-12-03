<script lang="ts">
  import { FolderPlus, X } from 'lucide-svelte';

  interface Props {
    isOpen: boolean;
    onClose: () => void;
    onSubmit: (data: { name: string; description: string; methodology: string }) => void;
  }

  let { isOpen, onClose, onSubmit }: Props = $props();

  let name = $state('');
  let description = $state('');
  let methodology = $state('scrum');

  function handleSubmit(e: Event) {
    e.preventDefault();
    if (!name.trim()) return;
    onSubmit({
      name: name.trim(),
      description: description.trim(),
      methodology,
    });
    name = '';
    description = '';
    methodology = 'scrum';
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
        <FolderPlus size={18} class="text-[var(--accent-cyan)]" />
        <h3 class="text-sm font-bold text-[var(--text-primary)]">Crear Nuevo Proyecto</h3>
      </div>
      <p class="text-xs text-[var(--text-muted)] mb-4">
        Crea un workspace de ingeniería con su primer sprint y equipo de agentes.
      </p>

      <form onsubmit={handleSubmit} class="space-y-3.5">
        <div>
          <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Nombre del Proyecto</label>
          <input
            type="text"
            bind:value={name}
            placeholder="e.g. Mi API o MiApp Mobile"
            required
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
          />
        </div>

        <div>
          <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Descripción</label>
          <textarea
            bind:value={description}
            rows="2"
            placeholder="Objetivo principal del proyecto y tecnologías clave..."
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] resize-none"
          ></textarea>
        </div>

        <div>
          <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Metodología de Trabajo</label>
          <select
            bind:value={methodology}
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] cursor-pointer"
          >
            <option value="scrum">Scrum (Sprints, Story Points, Ceremonias)</option>
            <option value="kanban">Kanban (Flujo continuo, Límites WIP)</option>
          </select>
        </div>

        <div class="flex justify-end gap-2 pt-3 border-t border-[var(--border-subtle)]">
          <button
            type="button"
            onclick={onClose}
            class="px-4 py-2 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-xs font-medium text-[var(--text-secondary)] cursor-pointer"
          >
            Cancelar
          </button>
          <button
            type="submit"
            class="px-4 py-2 rounded-lg btn-primary font-semibold text-xs cursor-pointer"
          >
            Crear Proyecto
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}
