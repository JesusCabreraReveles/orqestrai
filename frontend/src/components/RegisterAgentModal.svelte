<script lang="ts">
  import { Bot, Plus, X, Zap } from 'lucide-svelte';

  interface Props {
    isOpen: boolean;
    projectId?: string;
    onClose: () => void;
    onSubmit: (data: {
      name: string;
      role: string;
      provider: string;
      model_name: string;
      system_prompt?: string;
    }) => void;
  }

  let { isOpen, projectId, onClose, onSubmit }: Props = $props();

  let name = $state('');
  let role = $state('developer');
  let provider = $state('anthropic');
  let modelName = $state('claude-3-5-sonnet-20241022');
  let systemPrompt = $state('');

  const templates = [
    { name: 'Claude Frontend Specialist', role: 'developer', provider: 'anthropic', model: 'claude-3-5-sonnet-20241022', prompt: 'Especialista en interfaces Svelte 5, Tailwind CSS y componentes accesibles.' },
    { name: 'Codex Rust Architect', role: 'tech_lead', provider: 'openai', model: 'gpt-4o', prompt: 'Especialista en sistemas concurrentes Axum, SQLx con SQLite WAL y binarios autocontenidos.' },
    { name: 'Gemini EGM Auditor', role: 'qa', provider: 'google', model: 'gemini-2.0-flash', prompt: 'Auditor ciego imparcial de Definition of Done (DoD) y mitigación de contradicciones TRIZ.' },
    { name: 'DeepSeek Local Runner', role: 'developer', provider: 'local', model: 'deepseek-r1:14b', prompt: 'Agente local ejecutado sobre Ollama para tareas de refactorización y pruebas offline.' },
  ];

  function applyTemplate(tpl: typeof templates[0]) {
    name = tpl.name;
    role = tpl.role;
    provider = tpl.provider;
    modelName = tpl.model;
    systemPrompt = tpl.prompt;
  }

  const roles = [
    { id: 'architect', label: 'Architect (Diseño de Sistemas)' },
    { id: 'tech_lead', label: 'Tech Lead (Arquitectura & Rust)' },
    { id: 'developer', label: 'Developer (Implementación Frontend & Backend)' },
    { id: 'qa', label: 'QA Tester (Auditoría EGM & Criterios)' },
    { id: 'scrum_master', label: 'Scrum Master (Facilitación & Métricas)' },
  ];

  function handleFormSubmit(e: Event) {
    e.preventDefault();
    if (!name.trim()) return;
    onSubmit({
      name: name.trim(),
      role,
      provider,
      model_name: modelName.trim(),
      system_prompt: systemPrompt.trim() || undefined,
    });
    name = '';
    systemPrompt = '';
    onClose();
  }
</script>

{#if isOpen}
  <div class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4 select-none">
    <div class="w-full max-w-lg rounded-2xl bg-[var(--bg-card)] border border-[var(--border-bright)] shadow-2xl p-6 relative max-h-[92vh] overflow-y-auto">
      <button
        onclick={onClose}
        class="absolute top-4 right-4 text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
      >
        <X size={18} />
      </button>

      <div class="flex items-center gap-2 mb-1">
        <Bot size={18} class="text-[var(--accent-cyan)]" />
        <h3 class="text-sm font-bold text-[var(--text-primary)]">Registrar Agente de IA</h3>
      </div>
      <p class="text-xs text-[var(--text-muted)] mb-3">Conecta un nuevo agente autónomo para colaborar con el equipo.</p>

      <!-- Quick Templates -->
      <div class="mb-4 p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
        <div class="flex items-center gap-1.5 text-[11px] font-bold text-[var(--text-secondary)] mb-2">
          <Zap size={12} class="text-[var(--accent-cyan)]" />
          <span>Plantillas Rápidas de Agentes (Clic para auto-completar):</span>
        </div>
        <div class="grid grid-cols-2 gap-1.5">
          {#each templates as tpl}
            <button
              type="button"
              onclick={() => applyTemplate(tpl)}
              class="p-2 rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] hover:border-[var(--accent-cyan)] text-left transition-colors cursor-pointer group"
            >
              <div class="text-[11px] font-bold text-[var(--text-primary)] group-hover:text-[var(--accent-cyan)] truncate">
                {tpl.name}
              </div>
              <div class="text-[9px] text-[var(--text-muted)] uppercase tracking-wider font-mono">
                {tpl.provider} • {tpl.role}
              </div>
            </button>
          {/each}
        </div>
      </div>

      <form onsubmit={handleFormSubmit} class="space-y-3.5">
        <div>
          <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Nombre del Agente</label>
          <input
            type="text"
            bind:value={name}
            placeholder="ej: Antigravity Worker / Claude Specialist"
            required
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
          />
        </div>

        <div class="grid grid-cols-2 gap-3">
          <div>
            <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Rol</label>
            <select
              bind:value={role}
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] cursor-pointer"
            >
              {#each roles as r}
                <option value={r.id}>{r.label}</option>
              {/each}
            </select>
          </div>
          <div>
            <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Proveedor</label>
            <select
              bind:value={provider}
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] cursor-pointer"
            >
              <option value="anthropic">Anthropic (Claude)</option>
              <option value="openai">OpenAI (GPT / Codex)</option>
              <option value="google">Google (Gemini)</option>
              <option value="local">Local (Ollama / DeepSeek)</option>
            </select>
          </div>
        </div>

        <div>
          <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Identificador del Modelo</label>
          <input
            type="text"
            bind:value={modelName}
            placeholder="ej: claude-3-5-sonnet-20241022 / gpt-4o / gemini-2.0-flash"
            required
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
          />
        </div>

        <div>
          <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Instrucciones o Prompt Base (Opcional)</label>
          <textarea
            bind:value={systemPrompt}
            rows="2"
            placeholder="Responsabilidades y directrices del agente..."
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] resize-none"
          ></textarea>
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
            <span>Registrar Agente</span>
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}
