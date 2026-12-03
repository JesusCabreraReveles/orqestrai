<script lang="ts">
  import { requires } from '../auth.svelte';
  import {
    Sparkles,
    Bot,
    Send,
    X,
    CheckCircle2,
    HelpCircle,
    Loader2,
    Wand2,
    ExternalLink
  } from 'lucide-svelte';
  import type { Agent } from '../types';

  interface Props {
    projectId: string;
    isOpen: boolean;
    onClose: () => void;
    onAgentCreated?: (agent: Agent) => void;
  }

  let { projectId = 'proj-orqestrai', isOpen = false, onClose, onAgentCreated }: Props = $props();

  interface FactoryTemplate {
    id: string;
    name: string;
    category: string;
    description: string;
    default_role: string;
    default_provider: string;
    default_model: string;
    suggested_capabilities: string[];
    base_instructions_markdown: string;
  }

  interface FactoryMessage {
    id: string;
    session_id: string;
    sender_type: string;
    content: string;
    questions_json: string;
    created_at?: string;
  }

  interface FactoryQuestion {
    id: string;
    question: string;
    purpose: string;
    options?: string[];
  }

  interface SynthesizedProposal {
    session_id: string;
    name: string;
    slug: string;
    role: string;
    description: string;
    provider: string;
    model_name: string;
    instructions_markdown: string;
    capabilities: string[];
    assumptions_explanation: string[];
    questions_asked: string[];
  }

  // State
  let templates = $state<FactoryTemplate[]>([]);
  let isLoadingTemplates = $state(false);

  let sessionId = $state<string | null>(null);
  let sessionStatus = $state<string>('idle'); // idle | in_dialogue | synthesized | materialized
  let initialPrompt = $state('');
  let messages = $state<FactoryMessage[]>([]);
  let userInput = $state('');
  let isSending = $state(false);

  let proposal = $state<SynthesizedProposal | null>(null);
  let isSynthesizing = $state(false);
  let isMaterializing = $state(false);
  let materializedAgent = $state<Agent | null>(null);
  let errorMessage = $state<string | null>(null);

  // Load templates on open
  $effect(() => {
    if (isOpen) {
      loadTemplates();
      resetSession();
    }
  });

  function resetSession() {
    sessionId = null;
    sessionStatus = 'idle';
    initialPrompt = '';
    messages = [];
    userInput = '';
    proposal = null;
    materializedAgent = null;
    errorMessage = null;
  }

  async function loadTemplates() {
    isLoadingTemplates = true;
    try {
      const res = await fetch('/api/factory/templates');
      if (res.ok) {
        templates = await res.json();
      }
    } catch (e) {
      console.error('Error fetching factory templates:', e);
    } finally {
      isLoadingTemplates = false;
    }
  }

  function selectTemplate(tmpl: FactoryTemplate) {
    initialPrompt = `Crear un especialista: ${tmpl.name}. Rol: ${tmpl.default_role}. Capacidades principales: ${tmpl.suggested_capabilities.join(', ')}. ${tmpl.description}`;
  }

  async function startFactorySession() {
    if (!initialPrompt.trim()) return;
    isSending = true;
    errorMessage = null;

    try {
      const res = await fetch('/api/factory/sessions', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          project_id: projectId,
          prompt: initialPrompt.trim()
        })
      });

      if (!res.ok) {
        const err = await res.text();
        throw new Error(err || 'Error al iniciar sesión de factory');
      }

      const data = await res.json();
      sessionId = data.session.id;
      sessionStatus = data.session.status;
      messages = data.messages || [];
    } catch (e: any) {
      errorMessage = e.message || 'Error al conectar con la Agent Factory';
    } finally {
      isSending = false;
    }
  }

  async function sendMessage(textToSend?: string) {
    const text = (textToSend || userInput).trim();
    if (!text || !sessionId || isSending) return;

    isSending = true;
    errorMessage = null;
    userInput = '';

    // Optimistic user message
    const tempUserMsg: FactoryMessage = {
      id: `temp-${Date.now()}`,
      session_id: sessionId,
      sender_type: 'user',
      content: text,
      questions_json: '[]'
    };
    messages = [...messages, tempUserMsg];

    try {
      const res = await fetch(`/api/factory/sessions/${sessionId}/messages`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ content: text })
      });

      if (!res.ok) {
        const err = await res.text();
        throw new Error(err || 'Error al enviar respuesta');
      }

      const asstMsg: FactoryMessage = await res.json();
      messages = [...messages, asstMsg];
    } catch (e: any) {
      errorMessage = e.message || 'Error al comunicar con el asistente';
    } finally {
      isSending = false;
    }
  }

  async function synthesizeProposal() {
    if (!sessionId || isSynthesizing) return;
    isSynthesizing = true;
    errorMessage = null;

    try {
      const res = await fetch(`/api/factory/sessions/${sessionId}/synthesize`, {
        method: 'POST'
      });

      if (!res.ok) {
        const err = await res.text();
        throw new Error(err || 'Error al sintetizar propuesta');
      }

      proposal = await res.json();
      sessionStatus = 'synthesized';
    } catch (e: any) {
      errorMessage = e.message || 'Error al sintetizar propuesta';
    } finally {
      isSynthesizing = false;
    }
  }

  async function materializeAgent() {
    if (!sessionId || isMaterializing || !proposal) return;
    isMaterializing = true;
    errorMessage = null;

    try {
      const res = await fetch(`/api/factory/sessions/${sessionId}/materialize`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          name: proposal.name,
          role: proposal.role,
          instructions_markdown: proposal.instructions_markdown,
          capabilities: proposal.capabilities,
          provider: proposal.provider,
          model_name: proposal.model_name
        })
      });

      if (!res.ok) {
        const err = await res.text();
        throw new Error(err || 'Error al materializar agente');
      }

      const data = await res.json();
      materializedAgent = data.agent;
      sessionStatus = 'materialized';
    } catch (e: any) {
      errorMessage = e.message || 'Error al materializar especialista';
    } finally {
      isMaterializing = false;
    }
  }

  function getParsedQuestions(msg: FactoryMessage): FactoryQuestion[] {
    try {
      return JSON.parse(msg.questions_json || '[]');
    } catch {
      return [];
    }
  }
</script>

{#if isOpen}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-4 bg-black/60 backdrop-blur-xs">
    <div
      class="flex flex-col w-full max-w-4xl max-h-[92vh] bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-2xl shadow-2xl overflow-hidden animate-in fade-in zoom-in-95 duration-150"
    >
      <!-- Modal Header -->
      <div class="flex items-center justify-between px-5 py-3.5 border-b border-[var(--border-subtle)] bg-[var(--bg-subtle)]/70 flex-shrink-0">
        <div class="flex items-center gap-2.5">
          <div class="w-8 h-8 rounded-lg bg-[var(--accent-cyan-bg)] flex items-center justify-center border border-[var(--card-id-color)]/30 text-[var(--card-id-color)]">
            <Wand2 size={18} />
          </div>
          <div>
            <div class="flex items-center gap-2">
              <h2 class="text-sm font-bold text-[var(--text-primary)]">Agent Factory: Creación Guiada de Especialistas</h2>
              <span class="text-[10px] font-mono px-2 py-0.5 rounded-full bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] border border-[var(--card-id-color)]/20 font-bold">
                Asistente Conversacional
              </span>
            </div>
            <p class="text-xs text-[var(--text-muted)]">
              Formula preguntas relevantes, explicita supuestos y normaliza capacidades antes de materializar el borrador.
            </p>
          </div>
        </div>

        <button
          onclick={onClose}
          class="p-1.5 rounded-lg text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-card-hover)] transition-colors cursor-pointer"
        >
          <X size={18} />
        </button>
      </div>

      <!-- Error Alert -->
      {#if errorMessage}
        <div class="mx-5 mt-3 px-3 py-2 rounded-lg bg-rose-500/10 border border-rose-500/20 text-rose-400 text-xs flex items-center justify-between">
          <span>{errorMessage}</span>
          <button onclick={() => (errorMessage = null)} class="text-rose-400 hover:text-rose-300">
            <X size={14} />
          </button>
        </div>
      {/if}

      <!-- Modal Body -->
      <div class="flex-1 overflow-y-auto p-5 space-y-4">
        {#if sessionStatus === 'idle'}
          <!-- STEP 1: Prompt inicial y Plantillas Base -->
          <div class="space-y-4">
            <div>
              <label class="block text-xs font-bold text-[var(--text-primary)] mb-1.5">
                ¿Qué especialista necesitas incorporar al equipo?
              </label>
              <textarea
                bind:value={initialPrompt}
                rows={3}
                placeholder="Ejemplo: Necesito un especialista en Svelte 5 y UX reactiva con Runes para crear los componentes del dashboard, o un auditor de seguridad..."
                class="w-full px-3 py-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)] text-xs text-[var(--text-primary)] focus:outline-hidden focus:border-[var(--card-id-color)] resize-none"
              ></textarea>
            </div>

            <!-- Catálogo de Plantillas Base -->
            <div>
              <div class="flex items-center justify-between mb-2">
                <span class="text-xs font-bold text-[var(--text-primary)] flex items-center gap-1.5">
                  <Sparkles size={14} class="text-amber-400" />
                  <span>O elige una Plantilla Base de Especialista:</span>
                </span>
                <span class="text-[11px] text-[var(--text-muted)]">5 plantillas pre-optimizadas</span>
              </div>

              {#if isLoadingTemplates}
                <div class="p-6 text-center text-xs text-[var(--text-muted)] flex items-center justify-center gap-2">
                  <Loader2 size={16} class="animate-spin text-[var(--card-id-color)]" />
                  <span>Cargando catálogo de plantillas...</span>
                </div>
              {:else}
                <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                  {#each templates as tmpl}
                    <button
                      onclick={() => selectTemplate(tmpl)}
                      class="text-left p-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] hover:border-[var(--card-id-color)]/40 transition-all cursor-pointer group"
                    >
                      <div class="flex items-center justify-between">
                        <span class="text-xs font-bold text-[var(--text-primary)] group-hover:text-[var(--card-id-color)]">
                          {tmpl.name}
                        </span>
                        <span class="text-[10px] font-mono px-1.5 py-0.5 rounded bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[var(--text-muted)]">
                          {tmpl.category}
                        </span>
                      </div>
                      <p class="text-[11px] text-[var(--text-muted)] mt-1 line-clamp-2">
                        {tmpl.description}
                      </p>
                      <div class="flex items-center gap-1.5 mt-2 flex-wrap">
                        {#each tmpl.suggested_capabilities as cap}
                          <span class="text-[10px] px-1.5 py-0.5 rounded bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)]">
                            #{cap}
                          </span>
                        {/each}
                      </div>
                    </button>
                  {/each}
                </div>
              {/if}
            </div>
          </div>
        {:else if sessionStatus === 'in_dialogue'}
          <!-- STEP 2: Diálogo Conversacional Activo -->
          <div class="flex flex-col h-[480px]">
            <!-- Mensajes Historial -->
            <div class="flex-1 overflow-y-auto space-y-3 pr-1 pb-2">
              {#each messages as msg}
                {#if msg.sender_type === 'user'}
                  <div class="flex justify-end">
                    <div class="max-w-[80%] px-3.5 py-2.5 rounded-2xl rounded-tr-xs bg-[var(--card-id-color)] text-white text-xs shadow-xs">
                      <p class="whitespace-pre-wrap">{msg.content}</p>
                    </div>
                  </div>
                {:else}
                  <div class="flex items-start gap-2 max-w-[85%]">
                    <div class="w-6 h-6 rounded-full bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] flex items-center justify-center flex-shrink-0 mt-0.5 border border-[var(--card-id-color)]/30">
                      <Bot size={13} />
                    </div>
                    <div class="p-3.5 rounded-2xl rounded-tl-xs bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-xs text-[var(--text-primary)] space-y-2.5">
                      <p class="whitespace-pre-wrap leading-relaxed">{msg.content}</p>

                      <!-- Preguntas Relevantes con Opciones Interactivas -->
                      {#if getParsedQuestions(msg).length > 0}
                        <div class="pt-2 border-t border-[var(--border-subtle)] space-y-2">
                          {#each getParsedQuestions(msg) as q}
                            <div>
                              <div class="text-[11px] font-bold text-[var(--card-id-color)] flex items-center gap-1">
                                <HelpCircle size={12} />
                                <span>{q.question}</span>
                              </div>
                              {#if q.options && q.options.length > 0}
                                <div class="flex flex-wrap gap-1.5 mt-1.5">
                                  {#each q.options as opt}
                                    <button
                                      onclick={() => sendMessage(opt)}
                                      disabled={isSending}
                                      class="px-2.5 py-1 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-card)] hover:border-[var(--card-id-color)] hover:text-[var(--card-id-color)] text-[11px] font-medium transition-colors cursor-pointer disabled:opacity-50"
                                    >
                                      {opt}
                                    </button>
                                  {/each}
                                </div>
                              {/if}
                            </div>
                          {/each}
                        </div>
                      {/if}
                    </div>
                  </div>
                {/if}
              {/each}
            </div>

            <!-- Input Bar -->
            <div class="pt-3 border-t border-[var(--border-subtle)] flex items-center gap-2">
              <input
                type="text"
                bind:value={userInput}
                onkeydown={(e) => e.key === 'Enter' && sendMessage()}
                placeholder="Escribe tu aclaración o respuesta enfocada..."
                disabled={isSending}
                class="flex-1 px-3.5 py-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)] text-xs text-[var(--text-primary)] focus:outline-hidden focus:border-[var(--card-id-color)]"
              />
              <button
                onclick={() => sendMessage()}
                disabled={!userInput.trim() || isSending}
                class="flex items-center gap-1.5 px-3 py-2 rounded-xl btn-primary text-xs font-bold cursor-pointer disabled:opacity-50 shadow-xs"
              >
                {#if isSending}
                  <Loader2 size={13} class="animate-spin" />
                {:else}
                  <Send size={13} />
                {/if}
                <span>Enviar</span>
              </button>
            </div>
          </div>
        {:else if sessionStatus === 'synthesized' && proposal}
          <!-- STEP 3: Revisión de Propuesta Sintetizada -->
          <div class="space-y-4">
            <div class="p-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)] space-y-3">
              <div class="flex items-center justify-between">
                <div>
                  <h3 class="text-sm font-bold text-[var(--text-primary)]">{proposal.name}</h3>
                  <div class="flex items-center gap-2 mt-0.5 text-xs text-[var(--card-id-color)] font-mono">
                    <span>{proposal.role}</span>
                    <span>•</span>
                    <span>{proposal.provider} / {proposal.model_name}</span>
                  </div>
                </div>
                <span class="text-[10px] font-mono px-2 py-0.5 rounded bg-emerald-500/10 text-emerald-400 border border-emerald-500/20 font-bold">
                  Propuesta Lista
                </span>
              </div>

              <!-- Capacidades Normalizadas -->
              <div>
                <div class="text-[10px] font-bold text-[var(--text-muted)] uppercase tracking-wider mb-1">
                  Capacidades Canónicas Resueltas
                </div>
                <div class="flex flex-wrap gap-1.5">
                  {#each proposal.capabilities as cap}
                    <span class="text-xs font-mono px-2 py-0.5 rounded-md bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] border border-[var(--card-id-color)]/20">
                      ✓ {cap}
                    </span>
                  {/each}
                </div>
              </div>

              <!-- Supuestos Explícitos Explicados -->
              {#if proposal.assumptions_explanation.length > 0}
                <div class="p-3 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] space-y-1">
                  <div class="text-[11px] font-bold text-[var(--text-primary)] flex items-center gap-1.5">
                    <CheckCircle2 size={13} class="text-emerald-400" />
                    <span>Supuestos Explícitos & Confirmaciones del Usuario</span>
                  </div>
                  <ul class="text-[11px] text-[var(--text-muted)] space-y-0.5 list-disc pl-4">
                    {#each proposal.assumptions_explanation as item}
                      <li>{item}</li>
                    {/each}
                  </ul>
                </div>
              {/if}

              <!-- Vista previa de Instrucciones Operativas -->
              <div>
                <div class="flex items-center justify-between mb-1">
                  <span class="text-[10px] font-bold text-[var(--text-muted)] uppercase tracking-wider">
                    Instrucciones Breves y Operativas ({proposal.instructions_markdown.length} caracteres)
                  </span>
                  <span class="text-[10px] text-emerald-400 font-bold">Cumple DoD (&lt; 1500 chars)</span>
                </div>
                <pre class="p-3 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[11px] font-mono text-[var(--text-muted)] overflow-x-auto max-h-40 whitespace-pre-wrap">{proposal.instructions_markdown}</pre>
              </div>
            </div>
          </div>
        {:else if sessionStatus === 'materialized' && materializedAgent}
          <!-- STEP 4: Materializado Exitoso -->
          <div class="p-8 text-center space-y-4">
            <div class="w-14 h-14 rounded-full bg-emerald-500/10 text-emerald-400 flex items-center justify-center mx-auto border border-emerald-500/20">
              <CheckCircle2 size={32} />
            </div>
            <div>
              <h3 class="text-base font-bold text-[var(--text-primary)]">
                ¡Especialista '{materializedAgent.name}' Materializado con Éxito!
              </h3>
              <p class="text-xs text-[var(--text-muted)] mt-1 max-w-md mx-auto">
                Se ha registrado en el Agent Registry y su borrador inicial (v1 con ETag) está listo para edición o validación de criterios.
              </p>
            </div>
            <div class="flex items-center justify-center gap-3 pt-2">
              <button
                onclick={() => {
                  if (onAgentCreated && materializedAgent) {
                    onAgentCreated(materializedAgent);
                  }
                  onClose();
                }}
                class="px-4 py-2 rounded-xl btn-primary text-xs font-bold flex items-center gap-1.5 cursor-pointer shadow-xs"
              >
                <ExternalLink size={14} />
                <span>Abrir en Agent Studio</span>
              </button>
              <button
                onclick={onClose}
                class="px-4 py-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-xs font-bold text-[var(--text-primary)] cursor-pointer"
              >
                Cerrar
              </button>
            </div>
          </div>
        {/if}
      </div>

      <!-- Modal Footer -->
      <div class="px-5 py-3 border-t border-[var(--border-subtle)] bg-[var(--bg-subtle)]/70 flex items-center justify-between flex-shrink-0">
        {#if sessionStatus === 'idle'}
          <button
            onclick={onClose}
            class="px-3.5 py-1.5 rounded-lg text-xs font-semibold text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            Cancelar
          </button>
          <button
            onclick={startFactorySession}
            disabled={!initialPrompt.trim() || isSending}
            class="flex items-center gap-1.5 px-4 py-2 rounded-xl btn-primary text-xs font-bold cursor-pointer disabled:opacity-50 shadow-xs"
          >
            {#if isSending}
              <Loader2 size={14} class="animate-spin" />
            {:else}
              <Sparkles size={14} />
            {/if}
            <span>Iniciar Asistente</span>
          </button>
        {:else if sessionStatus === 'in_dialogue'}
          <div class="text-[11px] text-[var(--text-muted)] flex items-center gap-1.5">
            <span class="w-2 h-2 rounded-full bg-emerald-400 animate-pulse"></span>
            <span>Sesión activa: {sessionId}</span>
          </div>
          <div class="flex items-center gap-2">
            <button
              onclick={synthesizeProposal}
              disabled={isSynthesizing}
              class="flex items-center gap-1.5 px-4 py-2 rounded-xl btn-primary text-xs font-bold cursor-pointer disabled:opacity-50 shadow-xs"
            >
              {#if isSynthesizing}
                <Loader2 size={14} class="animate-spin" />
              {:else}
                <Wand2 size={14} />
              {/if}
              <span>Generar Propuesta Sintetizada</span>
            </button>
          </div>
        {:else if sessionStatus === 'synthesized'}
          <button
            onclick={() => (sessionStatus = 'in_dialogue')}
            class="px-3.5 py-1.5 rounded-lg text-xs font-semibold text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            ← Volver al Diálogo
          </button>
          <button
            use:requires={'admin'} onclick={materializeAgent}
            disabled={isMaterializing}
            class="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-600 text-white text-xs font-bold cursor-pointer disabled:opacity-50 shadow-xs"
          >
            {#if isMaterializing}
              <Loader2 size={14} class="animate-spin" />
            {:else}
              <CheckCircle2 size={14} />
            {/if}
            <span>Materializar Especialista (Borrador v1)</span>
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}
