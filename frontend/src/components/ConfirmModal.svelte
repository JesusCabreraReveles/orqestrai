<script lang="ts">
  import { AlertTriangle, Info, CheckCircle2, X } from 'lucide-svelte';

  interface Props {
    isOpen: boolean;
    title: string;
    message: string;
    confirmText?: string;
    cancelText?: string;
    variant?: 'danger' | 'warning' | 'primary';
    onConfirm: () => void;
    onCancel: () => void;
  }

  let {
    isOpen = false,
    title,
    message,
    confirmText = 'Confirmar',
    cancelText = 'Cancelar',
    variant = 'danger',
    onConfirm,
    onCancel,
  }: Props = $props();
</script>

{#if isOpen}
  <div class="fixed inset-0 z-[100] flex items-center justify-center bg-black/65 backdrop-blur-xs p-4 select-none animate-in fade-in duration-150">
    <div class="w-full max-w-md rounded-2xl bg-[var(--bg-card)] border border-[var(--border-bright)] shadow-2xl p-6 relative">
      <!-- Close icon button -->
      <button
        onclick={onCancel}
        class="absolute top-4 right-4 text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors cursor-pointer p-1 rounded-lg hover:bg-[var(--bg-subtle)]"
        title="Cerrar"
      >
        <X size={16} />
      </button>

      <div class="flex items-start gap-4">
        <!-- Icon badge based on variant -->
        <div class="w-10 h-10 rounded-xl flex items-center justify-center flex-shrink-0 {
          variant === 'danger'
            ? 'bg-rose-500/15 text-rose-400 border border-rose-500/30'
            : variant === 'warning'
            ? 'bg-amber-500/15 text-amber-400 border border-amber-500/30'
            : 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] border border-[var(--border-subtle)]'
        }">
          {#if variant === 'danger' || variant === 'warning'}
            <AlertTriangle size={20} />
          {:else}
            <Info size={20} />
          {/if}
        </div>

        <div class="flex-1 pr-4">
          <h3 class="text-sm font-bold text-[var(--text-primary)] mb-1 leading-snug">
            {title}
          </h3>
          <p class="text-xs text-[var(--text-secondary)] leading-relaxed">
            {message}
          </p>
        </div>
      </div>

      <!-- Action buttons -->
      <div class="flex items-center justify-end gap-2.5 mt-6 pt-3 border-t border-[var(--border-subtle)]">
        <button
          type="button"
          onclick={onCancel}
          class="px-4 py-2 rounded-xl bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-xs font-semibold text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
        >
          {cancelText}
        </button>

        <button
          type="button"
          onclick={onConfirm}
          class="px-4 py-2 rounded-xl text-xs font-bold transition-all shadow-sm cursor-pointer {
            variant === 'danger'
              ? 'bg-rose-600 hover:bg-rose-500 text-white'
              : variant === 'warning'
              ? 'bg-amber-600 hover:bg-amber-500 text-white'
              : 'btn-primary'
          }"
        >
          {confirmText}
        </button>
      </div>
    </div>
  </div>
{/if}
