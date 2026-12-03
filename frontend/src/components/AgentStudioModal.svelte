<script lang="ts">
  import { requires } from '../auth.svelte';
  import { owner } from '../owner.svelte';
  import type { Agent, AgentDraft, AgentRevision } from '../types';
  import {
    X,
    Save,
    UploadCloud,
    RotateCcw,
    AlertTriangle,
    CheckCircle2,
    History,
    FileDiff,
    Code,
    Bot,
    User,
    Sparkles,
    Shield,
    Cpu,
    Hash,
    Layers,
    Tag,
    Clock,
    RefreshCw,
    ShieldCheck,
    Download,
    Play
  } from 'lucide-svelte';

  interface Props {
    agent: Agent | null;
    isOpen: boolean;
    onClose: () => void;
    onAgentUpdated?: () => void;
  }

  let { agent, isOpen, onClose, onAgentUpdated }: Props = $props();

  // Active Tab in Studio
  let activeTab = $state<'identity' | 'instructions' | 'runtime' | 'capabilities' | 'evaluations' | 'diff' | 'history'>('identity');

  // Evaluation & Portability State
  let evaluations = $state<any[]>([]);
  let evaluationSummary = $state<any | null>(null);
  let latestReport = $state<any | null>(null);
  let isEvaluating = $state(false);

  // Draft State
  let draft = $state<AgentDraft | null>(null);
  let activeRevision = $state<AgentRevision | null>(null);
  let revisions = $state<AgentRevision[]>([]);
  let isLoading = $state(false);
  let isSaving = $state(false);
  let isPublishing = $state(false);
  let isRestoring = $state(false);
  let errorMessage = $state<string | null>(null);
  let successMessage = $state<string | null>(null);

  // Revision History expansion state
  let expandedRevId = $state<string | null>(null);

  // Editable Form Fields
  let formName = $state('');
  let formRole = $state('');
  let formProvider = $state('google');
  let formModelName = $state('gemini-2.5-pro');
  let formPrompt = $state('');
  let formCapabilities = $state<string[]>([]);
  let newCapInput = $state('');
  let instructionsMode = $state<'edit' | 'preview'>('edit');
  let formTemperature = $state(0.2);
  let formTimeoutSeconds = $state(45);
  let formEffectivePolicy = $state('default');

  // Conflict state (409)
  let showConflictModal = $state(false);
  let conflictRemoteContent = $state<any>(null);
  let conflictRemoteEtag = $state<number>(1);

  // Autosave and Sync state
  let hasUnsavedChanges = $state(false);
  let autosaveEnabled = $state(true);
  let autosaveTimer: any = null;
  let isReadyForTracking = $state(false);

  // Validation state
  let isValidating = $state(false);
  let validationResult = $state<{
    valid: boolean;
    errors: string[];
    warnings: string[];
    estimated_tokens: number;
  } | null>(null);

  // Estimated tokens for instructions
  let estimatedTokens = $derived(Math.ceil((formPrompt.length + 3) / 4));

  // Visual Diff state and computations
  let diffViewMode = $state<'unified' | 'split'>('unified');

  interface DiffLine {
    type: 'added' | 'removed' | 'unchanged';
    text: string;
    oldNum?: number;
    newNum?: number;
  }

  function computeLineDiff(oldText: string, newText: string): DiffLine[] {
    const oldLines = oldText ? oldText.split('\n') : [];
    const newLines = newText ? newText.split('\n') : [];
    const m = oldLines.length;
    const n = newLines.length;

    if (m === 0 && n === 0) return [];
    if (m === 0) {
      return newLines.map((l, i) => ({ type: 'added', text: l, newNum: i + 1 }));
    }
    if (n === 0) {
      return oldLines.map((l, i) => ({ type: 'removed', text: l, oldNum: i + 1 }));
    }

    if (m * n > 250000) {
      return newLines.map((line, idx) => ({
        type: 'unchanged' as const,
        text: line,
        newNum: idx + 1
      }));
    }

    const dp: number[][] = Array.from({ length: m + 1 }, () => new Array(n + 1).fill(0));
    for (let i = 0; i < m; i++) {
      for (let j = 0; j < n; j++) {
        if (oldLines[i] === newLines[j]) {
          dp[i + 1][j + 1] = dp[i][j] + 1;
        } else {
          dp[i + 1][j + 1] = Math.max(dp[i + 1][j], dp[i][j + 1]);
        }
      }
    }

    const result: DiffLine[] = [];
    let i = m;
    let j = n;
    while (i > 0 || j > 0) {
      if (i > 0 && j > 0 && oldLines[i - 1] === newLines[j - 1]) {
        result.unshift({
          type: 'unchanged',
          text: oldLines[i - 1],
          oldNum: i,
          newNum: j
        });
        i--;
        j--;
      } else if (j > 0 && (i === 0 || dp[i][j - 1] >= dp[i - 1][j])) {
        result.unshift({
          type: 'added',
          text: newLines[j - 1],
          newNum: j
        });
        j--;
      } else if (i > 0 && (j === 0 || dp[i][j - 1] < dp[i - 1][j])) {
        result.unshift({
          type: 'removed',
          text: oldLines[i - 1],
          oldNum: i
        });
        i--;
      }
    }

    return result;
  }

  let lineDiff = $derived(computeLineDiff(activeRevision?.instructions_markdown || '', formPrompt));
  let diffStats = $derived({
    added: lineDiff.filter(l => l.type === 'added').length,
    removed: lineDiff.filter(l => l.type === 'removed').length,
    unchanged: lineDiff.filter(l => l.type === 'unchanged').length
  });

  let originalManifest = $derived((() => {
    if (!activeRevision) return null;
    try {
      return JSON.parse(activeRevision.manifest_json);
    } catch {
      return null;
    }
  })());

  // Determine change impact for visual diff
  let changeImpact = $derived((() => {
    if (!activeRevision) return { level: 'Bajo', color: 'text-emerald-400 bg-emerald-500/10 border-emerald-500/30' };
    
    let originalManifest: any = {};
    try {
      originalManifest = JSON.parse(activeRevision.manifest_json);
    } catch {}

    const providerChanged = formProvider !== (originalManifest.provider || agent?.provider);
    const modelChanged = formModelName !== (originalManifest.model_name || agent?.model_name);
    const promptChanged = formPrompt.trim() !== (activeRevision.instructions_markdown || '').trim();

    if (providerChanged || modelChanged) {
      return { level: 'Alto', color: 'text-rose-400 bg-rose-500/10 border-rose-500/30', reason: 'Cambio de motor o proveedor LLM' };
    }
    if (promptChanged || formCapabilities.length > 0) {
      return { level: 'Medio', color: 'text-amber-400 bg-amber-500/10 border-amber-500/30', reason: 'Ajuste de instrucciones o competencias' };
    }
    return { level: 'Bajo', color: 'text-emerald-400 bg-emerald-500/10 border-emerald-500/30', reason: 'Cambios menores de metadatos' };
  })());

  // Load draft & revisions whenever modal opens for an agent
  $effect(() => {
    if (isOpen && agent) {
      loadDraftAndRevisions(agent.id);
    }
  });

  async function loadDraftAndRevisions(agentId: string, overrideRevisionId?: string, clearMessages = true) {
    isLoading = true;
    if (clearMessages) {
      errorMessage = null;
      successMessage = null;
    }
    try {
      // 1. Fetch revisions first to determine the latest active published revision
      let loadedRevisions: AgentRevision[] = [];
      const revListRes = await fetch(`/api/agents/${agentId}/revisions`);
      if (revListRes.ok) {
        loadedRevisions = await revListRes.json();
        revisions = loadedRevisions;
      }

      // Determine active published revision (either explicit override, or first with status 'PUBLISHED')
      let publishedRev: AgentRevision | undefined;
      if (overrideRevisionId) {
        publishedRev = loadedRevisions.find(r => r.revision_id === overrideRevisionId);
      }
      if (!publishedRev) {
        publishedRev = loadedRevisions.find(r => r.status === 'PUBLISHED') || loadedRevisions[0];
      }

      if (publishedRev) {
        activeRevision = publishedRev;
        if (agent) {
          agent.current_revision_id = publishedRev.revision_id;
        }
      } else if (agent?.current_revision_id) {
        const revRes = await fetch(`/api/agents/${agentId}/revisions/${agent.current_revision_id}`);
        if (revRes.ok) {
          activeRevision = await revRes.json();
        }
      }

      // 2. Load or open draft based on the resolved active revision
      const baseRevId = publishedRev?.revision_id || agent?.current_revision_id;
      const draftRes = await fetch(`/api/agents/${agentId}/drafts`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ base_revision_id: baseRevId, updated_by: owner.id })
      });

      if (draftRes.ok) {
        const d: AgentDraft = await draftRes.json();
        draft = d;
        populateFormFromDraft(d);
      }

      // 3. Load evaluation records & active certification summary
      await loadEvaluations(agentId);
    } catch (err: any) {
      errorMessage = `Error al cargar borrador: ${err.message}`;
    } finally {
      isLoading = false;
    }
  }

  async function loadEvaluations(agentId: string) {
    try {
      const res = await fetch(`/api/agents/${agentId}/evaluations`);
      if (res.ok) {
        const data = await res.json();
        evaluations = data.evaluations || [];
        evaluationSummary = data.summary || null;
      }
    } catch (e) {
      console.error('Error cargando evaluaciones:', e);
    }
  }

  async function handleRunEvaluation(dryRun = false) {
    if (!agent) return;
    isEvaluating = true;
    errorMessage = null;
    successMessage = null;
    try {
      const res = await fetch(`/api/agents/${agent.id}/evaluations/run`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          dry_run: dryRun,
          draft_id: dryRun && draft ? draft.draft_id : undefined,
          revision_id: !dryRun && activeRevision ? activeRevision.revision_id : undefined,
        })
      });
      if (!res.ok) {
        const errText = await res.text();
        throw new Error(errText || 'Error ejecutando evaluación');
      }
      latestReport = await res.json();
      if (latestReport.status === 'PASSED') {
        successMessage = `Evaluación Aprobada (${Math.round(latestReport.overall_score * 100)}%). Capacidades certificadas por 30 días.`;
      } else {
        errorMessage = `Evaluación Fallida (${Math.round(latestReport.overall_score * 100)}%). Revise los casos con advertencias o fallos.`;
      }
      await loadEvaluations(agent.id);
      onAgentUpdated?.();
    } catch (e: any) {
      errorMessage = e.message;
    } finally {
      isEvaluating = false;
    }
  }

  function handleExportBundle(format: 'yaml' | 'json' = 'yaml') {
    if (!agent) return;
    const url = `/api/agents/${agent.id}/export?format=${format}`;
    const a = document.createElement('a');
    a.href = url;
    a.download = `${agent.id}-bundle.${format}`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    successMessage = `Paquete portable descargado en formato ${format.toUpperCase()}.`;
    setTimeout(() => (successMessage = null), 4000);
  }

  function populateFormFromDraft(d: AgentDraft) {
    isReadyForTracking = false;
    try {
      const content = JSON.parse(d.content_json);
      formName = content.name || agent?.name || '';
      formRole = content.role || agent?.role || '';
      formProvider = content.provider || agent?.provider || 'google';
      formModelName = content.model_name || agent?.model_name || 'gemini-2.5-pro';
      formPrompt = content.system_prompt || agent?.system_prompt || '';
      formCapabilities = Array.isArray(content.capabilities) ? content.capabilities : [];
      formTemperature = typeof content.temperature === 'number' ? content.temperature : 0.2;
      formTimeoutSeconds = typeof content.timeout_seconds === 'number' ? content.timeout_seconds : 45;
      formEffectivePolicy = content.effective_policy || 'default';
    } catch {
      formName = agent?.name || '';
      formRole = agent?.role || '';
      formProvider = agent?.provider || 'google';
      formModelName = agent?.model_name || 'gemini-2.5-pro';
      formPrompt = agent?.system_prompt || '';
      formCapabilities = [];
      formTemperature = 0.2;
      formTimeoutSeconds = 45;
      formEffectivePolicy = 'default';
    }
    setTimeout(() => {
      isReadyForTracking = true;
      hasUnsavedChanges = false;
    }, 150);
  }

  // Autosave Debounced Tracker (2s)
  $effect(() => {
    // Read reactive variables to track changes
    const _1 = formName;
    const _2 = formRole;
    const _3 = formProvider;
    const _4 = formModelName;
    const _5 = formPrompt;
    const _6 = formCapabilities;
    const _7 = formTemperature;
    const _8 = formTimeoutSeconds;
    const _9 = formEffectivePolicy;

    if (isReadyForTracking && draft) {
      hasUnsavedChanges = true;
      if (autosaveEnabled) {
        if (autosaveTimer) clearTimeout(autosaveTimer);
        autosaveTimer = setTimeout(() => {
          if (hasUnsavedChanges && !isSaving && !isPublishing && !showConflictModal) {
            handleSaveDraft(true);
          }
        }, 2000);
      }
    }

    return () => {
      if (autosaveTimer) clearTimeout(autosaveTimer);
    };
  });

  function addCapability() {
    const trimmed = newCapInput.trim().toLowerCase().replace(/\s+/g, '_');
    if (trimmed && !formCapabilities.includes(trimmed)) {
      formCapabilities = [...formCapabilities, trimmed];
      newCapInput = '';
    }
  }

  function removeCapability(cap: string) {
    formCapabilities = formCapabilities.filter(c => c !== cap);
  }

  async function handleValidate() {
    if (!draft || !agent) return;
    isValidating = true;
    try {
      const payload = {
        name: formName,
        role: formRole,
        provider: formProvider,
        model_name: formModelName,
        system_prompt: formPrompt,
        capabilities: formCapabilities
      };

      const res = await fetch(`/api/agents/${agent.id}/drafts/${draft.draft_id}/validate`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload)
      });

      if (res.ok) {
        validationResult = await res.json();
      }
    } catch (e: any) {
      errorMessage = `Error en validación: ${e.message}`;
    } finally {
      isValidating = false;
    }
  }

  async function handleSaveDraft(isAutosave = false) {
    if (!draft || !agent) return;
    isSaving = true;
    if (!isAutosave) {
      errorMessage = null;
      successMessage = null;
    }

    const payload = {
      content: {
        name: formName,
        role: formRole,
        provider: formProvider,
        model_name: formModelName,
        system_prompt: formPrompt,
        capabilities: formCapabilities,
        temperature: formTemperature,
        timeout_seconds: formTimeoutSeconds,
        effective_policy: formEffectivePolicy
      },
      updated_by: owner.id
    };

    try {
      const res = await fetch(`/api/agents/${agent.id}/drafts/${draft.draft_id}`, {
        method: 'PATCH',
        headers: {
          'Content-Type': 'application/json',
          'If-Match': `"${draft.etag}"`
        },
        body: JSON.stringify(payload)
      });

      if (res.status === 409) {
        const conflictData = await res.json();
        conflictRemoteEtag = conflictData.current_etag;
        conflictRemoteContent = conflictData.parsed_content || conflictData.current_draft;
        showConflictModal = true;
        return;
      }

      if (!res.ok) {
        const err = await res.json().catch(() => ({ error: 'Error desconocido' }));
        errorMessage = err.error || 'Error al guardar el borrador';
        return;
      }

      const updatedDraft: AgentDraft = await res.json();
      draft = updatedDraft;
      hasUnsavedChanges = false;
      if (!isAutosave) {
        successMessage = `Borrador guardado exitosamente (ETag ${updatedDraft.etag})`;
        setTimeout(() => (successMessage = null), 4000);
      }
      onAgentUpdated?.();
    } catch (e: any) {
      errorMessage = `Error de red al guardar: ${e.message}`;
    } finally {
      isSaving = false;
    }
  }

  async function handlePublish() {
    if (!draft || !agent) return;
    if (!confirm(`¿Confirmas la publicación de este borrador como una nueva revisión inmutable?`)) return;

    isPublishing = true;
    errorMessage = null;
    successMessage = null;

    try {
      // Primero aseguramos guardado
      await handleSaveDraft();

      const res = await fetch(`/api/agents/${agent.id}/drafts/${draft.draft_id}/publish`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ published_by: owner.id })
      });

      if (!res.ok) {
        const err = await res.json().catch(() => ({ error: 'Error al publicar' }));
        errorMessage = err.error || 'Fallo en la publicación de la revisión';
        return;
      }

      const newRev: AgentRevision = await res.json();
      activeRevision = newRev;
      if (agent) {
        agent.current_revision_id = newRev.revision_id;
      }
      
      // Recargar lista de revisiones y abrir nuevo borrador preservando mensaje
      await loadDraftAndRevisions(agent.id, newRev.revision_id, false);
      successMessage = `🎉 Revisión v${newRev.version} publicada exitosamente.`;
      setTimeout(() => (successMessage = null), 5000);
      onAgentUpdated?.();
    } catch (e: any) {
      errorMessage = `Error al publicar: ${e.message}`;
    } finally {
      isPublishing = false;
    }
  }

  async function handleRestore(revision: AgentRevision) {
    if (!agent) return;
    if (!confirm(`¿Restaurar la revisión v${revision.version}? Esto creará un nuevo borrador de trabajo con el contenido de esa versión.`)) return;

    isRestoring = true;
    errorMessage = null;
    successMessage = null;

    try {
      const res = await fetch(`/api/agents/${agent.id}/revisions/${revision.revision_id}/restore`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ restored_by: owner.id })
      });

      if (!res.ok) {
        const err = await res.json().catch(() => ({ error: 'Error al restaurar' }));
        errorMessage = err.error || 'Error al restaurar la versión';
        return;
      }

      const restored: AgentDraft = await res.json();
      draft = restored;
      populateFormFromDraft(restored);
      if (agent) {
        agent.current_revision_id = revision.revision_id;
      }
      await loadDraftAndRevisions(agent.id, revision.revision_id, false);
      successMessage = `Versión v${revision.version} restaurada en borrador activo (ETag 1).`;
      setTimeout(() => (successMessage = null), 5000);
      activeTab = 'instructions';
      onAgentUpdated?.();
    } catch (e: any) {
      errorMessage = `Error al restaurar: ${e.message}`;
    } finally {
      isRestoring = false;
    }
  }

  function resolveConflictAcceptRemote() {
    if (conflictRemoteContent) {
      formName = conflictRemoteContent.name || formName;
      formRole = conflictRemoteContent.role || formRole;
      formProvider = conflictRemoteContent.provider || formProvider;
      formModelName = conflictRemoteContent.model_name || formModelName;
      formPrompt = conflictRemoteContent.system_prompt || formPrompt;
      formCapabilities = Array.isArray(conflictRemoteContent.capabilities) ? conflictRemoteContent.capabilities : formCapabilities;
      if (typeof conflictRemoteContent.temperature === 'number') formTemperature = conflictRemoteContent.temperature;
      if (typeof conflictRemoteContent.timeout_seconds === 'number') formTimeoutSeconds = conflictRemoteContent.timeout_seconds;
      if (conflictRemoteContent.effective_policy) formEffectivePolicy = conflictRemoteContent.effective_policy;
    }
    if (draft) {
      draft.etag = conflictRemoteEtag;
    }
    showConflictModal = false;
    successMessage = 'Se cargó el contenido remoto. Puedes continuar editando.';
  }

  function resolveConflictOverwrite() {
    if (draft) {
      draft.etag = conflictRemoteEtag;
    }
    showConflictModal = false;
    handleSaveDraft();
  }
</script>

{#if isOpen && agent}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-5 bg-black/75 backdrop-blur-xs select-none">
    <div class="bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-2xl w-full max-w-5xl max-h-[92vh] flex flex-col shadow-2xl overflow-hidden animate-in fade-in zoom-in-95 duration-150">
      
      <!-- Studio Header -->
      <div class="p-4 border-b border-[var(--border-subtle)] flex items-center justify-between gap-3 bg-[var(--bg-subtle)]/40 flex-wrap">
        <div class="flex items-center gap-3">
          <div class="w-10 h-10 rounded-xl {agent.provider === 'human' || agent.id.startsWith('user-') ? 'bg-emerald-500/15 text-emerald-400 border border-emerald-500/30' : 'bg-[var(--accent-cyan-bg)] text-[var(--accent-cyan)] border border-[var(--border-subtle)]'} flex items-center justify-center flex-shrink-0 shadow-xs">
            {#if agent.provider === 'human' || agent.id.startsWith('user-')}
              <User size={20} />
            {:else}
              <Bot size={20} />
            {/if}
          </div>
          <div>
            <div class="flex items-center gap-2">
              <h3 class="text-base font-bold text-[var(--text-primary)]">{formName || agent.name}</h3>
              <span class="text-[10px] font-mono px-2 py-0.5 rounded-full border font-bold {activeRevision ? 'bg-emerald-500/15 text-emerald-400 border-emerald-500/30' : 'bg-amber-500/15 text-amber-400 border-amber-500/30'}">
                {activeRevision ? `v${activeRevision.version}` : 'Borrador'}
              </span>
              {#if isSaving}
                <span class="text-[10px] font-medium px-2 py-0.5 rounded-full bg-cyan-500/15 text-cyan-400 border border-cyan-500/30 flex items-center gap-1">
                  <RefreshCw size={10} class="animate-spin" />
                  <span>Guardando...</span>
                </span>
              {:else if hasUnsavedChanges}
                <span class="text-[10px] font-medium px-2 py-0.5 rounded-full bg-amber-500/15 text-amber-400 border border-amber-500/30 flex items-center gap-1">
                  <span class="w-1.5 h-1.5 rounded-full bg-amber-400 animate-pulse"></span>
                  <span>Cambios pendientes</span>
                </span>
              {:else if draft}
                <span class="text-[10px] font-mono px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-400 border border-emerald-500/30 flex items-center gap-1">
                  <CheckCircle2 size={10} />
                  <span>Sincronizado (ETag {draft.etag})</span>
                </span>
              {/if}
            </div>
            <p class="text-xs text-[var(--text-muted)] flex items-center gap-2 mt-0.5">
              <span>{formRole || agent.role}</span>
              <span>•</span>
              <span class="font-mono text-[var(--card-id-color)]">{formProvider} / {formModelName}</span>
            </p>
          </div>
        </div>

        <!-- Action Buttons -->
        <div class="flex items-center gap-2 flex-wrap">
          <button
            onclick={() => handleExportBundle('yaml')}
            class="px-2.5 py-1.5 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-xs font-semibold text-[var(--text-primary)] border border-[var(--border-subtle)] flex items-center gap-1.5 cursor-pointer transition-colors shadow-xs"
            title="Exportar agente como paquete portable YAML sanitizado"
          >
            <Download size={13} />
            <span>Exportar</span>
          </button>

          <button
            onclick={handleValidate}
            disabled={isValidating}
            class="px-2.5 py-1.5 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-xs font-semibold text-[var(--text-primary)] border border-[var(--border-subtle)] flex items-center gap-1.5 cursor-pointer transition-colors shadow-xs"
            title="Validar sintaxis y configuración"
          >
            <Shield size={13} class={isValidating ? 'animate-spin' : ''} />
            <span>Validar</span>
          </button>

          <button
            onclick={handleSaveDraft}
            disabled={isSaving}
            class="px-3 py-1.5 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-xs font-semibold text-[var(--text-primary)] border border-[var(--border-subtle)] flex items-center gap-1.5 cursor-pointer transition-colors shadow-xs"
          >
            <Save size={13} class={isSaving ? 'animate-spin' : ''} />
            <span>{isSaving ? 'Guardando...' : 'Guardar Borrador'}</span>
          </button>

          <button
            use:requires={'admin'} onclick={handlePublish}
            disabled={isPublishing}
            class="px-3.5 py-1.5 rounded-lg btn-primary font-bold text-xs flex items-center gap-1.5 cursor-pointer shadow-xs active:scale-98 transition-all"
          >
            <UploadCloud size={13} class={isPublishing ? 'animate-spin' : ''} />
            <span>{isPublishing ? 'Publicando...' : 'Publicar Revisión'}</span>
          </button>

          <button
            onclick={onClose}
            class="p-1.5 rounded-lg hover:bg-[var(--bg-subtle)] text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
          >
            <X size={18} />
          </button>
        </div>
      </div>

      <!-- Alerts / Feedback -->
      {#if errorMessage}
        <div class="mx-4 mt-3 p-3 rounded-xl bg-rose-500/10 border border-rose-500/30 text-rose-400 text-xs flex items-center gap-2">
          <AlertTriangle size={15} class="flex-shrink-0" />
          <span>{errorMessage}</span>
        </div>
      {/if}

      {#if successMessage}
        <div class="mx-4 mt-3 p-3 rounded-xl bg-emerald-500/10 border border-emerald-500/30 text-emerald-400 text-xs flex items-center gap-2 animate-in fade-in">
          <CheckCircle2 size={15} class="flex-shrink-0" />
          <span>{successMessage}</span>
        </div>
      {/if}

      {#if validationResult}
        <div class="mx-4 mt-3 p-3 rounded-xl border text-xs {validationResult.valid ? 'bg-emerald-500/10 border-emerald-500/30 text-emerald-300' : 'bg-amber-500/10 border-amber-500/30 text-amber-300'}">
          <div class="font-bold flex items-center gap-1.5 mb-1">
            {#if validationResult.valid}
              <CheckCircle2 size={14} class="text-emerald-400" />
              <span>Configuración Válida ({validationResult.estimated_tokens} tokens estimados)</span>
            {:else}
              <AlertTriangle size={14} class="text-amber-400" />
              <span>Errores de Validación ({validationResult.errors.length})</span>
            {/if}
          </div>
          {#each validationResult.errors as err}
            <div class="text-rose-400 text-[11px] ml-5">• {err}</div>
          {/each}
          {#each validationResult.warnings as warn}
            <div class="text-amber-400 text-[11px] ml-5">• Advertencia: {warn}</div>
          {/each}
        </div>
      {/if}

      <!-- Studio Body (2-Column Layout: Left Vertical Nav + Right Content Area) -->
      <div class="flex-1 flex min-h-0 overflow-hidden">
        <!-- Left Vertical Navigation Sidebar -->
        <aside class="w-56 sm:w-60 border-r border-[var(--border-subtle)] bg-[var(--bg-subtle)]/30 p-2.5 flex flex-col gap-1 overflow-y-auto flex-shrink-0 select-none">
          <div class="text-[10px] font-bold uppercase tracking-wider text-[var(--text-muted)] px-3 py-1.5 mb-0.5">
            Secciones del Studio
          </div>

          <button
            onclick={() => (activeTab = 'identity')}
            class="w-full flex items-center justify-between px-3 py-2.5 rounded-xl text-xs font-semibold transition-all cursor-pointer {activeTab === 'identity'
              ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold border border-[var(--card-id-color)]/20 shadow-xs'
              : 'text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] border border-transparent'}"
          >
            <div class="flex items-center gap-2 min-w-0">
              <Bot size={15} class="flex-shrink-0" />
              <span class="truncate">Identidad</span>
            </div>
          </button>

          <button
            onclick={() => (activeTab = 'instructions')}
            class="w-full flex items-center justify-between px-3 py-2.5 rounded-xl text-xs font-semibold transition-all cursor-pointer {activeTab === 'instructions'
              ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold border border-[var(--card-id-color)]/20 shadow-xs'
              : 'text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] border border-transparent'}"
          >
            <div class="flex items-center gap-2 min-w-0">
              <Code size={15} class="flex-shrink-0" />
              <span class="truncate">Instrucciones & Prompt</span>
            </div>
            <span class="text-[9px] font-mono px-1.5 py-0.2 rounded bg-[var(--bg-card)] text-[var(--card-id-color)] font-bold border border-[var(--border-subtle)]">
              ~{estimatedTokens}t
            </span>
          </button>

          <button
            onclick={() => (activeTab = 'runtime')}
            class="w-full flex items-center justify-between px-3 py-2.5 rounded-xl text-xs font-semibold transition-all cursor-pointer {activeTab === 'runtime'
              ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold border border-[var(--card-id-color)]/20 shadow-xs'
              : 'text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] border border-transparent'}"
          >
            <div class="flex items-center gap-2 min-w-0">
              <Cpu size={15} class="flex-shrink-0" />
              <span class="truncate">Runtime & Modelo</span>
            </div>
          </button>

          <button
            onclick={() => (activeTab = 'capabilities')}
            class="w-full flex items-center justify-between px-3 py-2.5 rounded-xl text-xs font-semibold transition-all cursor-pointer {activeTab === 'capabilities'
              ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold border border-[var(--card-id-color)]/20 shadow-xs'
              : 'text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] border border-transparent'}"
          >
            <div class="flex items-center gap-2 min-w-0">
              <Sparkles size={15} class="flex-shrink-0" />
              <span class="truncate">Capacidades</span>
            </div>
            <span class="text-[9px] font-mono px-1.5 py-0.2 rounded bg-[var(--bg-card)] text-[var(--text-secondary)] font-bold border border-[var(--border-subtle)]">
              {formCapabilities.length}
            </span>
          </button>

          <button
            onclick={() => (activeTab = 'evaluations')}
            class="w-full flex items-center justify-between px-3 py-2.5 rounded-xl text-xs font-semibold transition-all cursor-pointer {activeTab === 'evaluations'
              ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold border border-[var(--card-id-color)]/20 shadow-xs'
              : 'text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] border border-transparent'}"
          >
            <div class="flex items-center gap-2 min-w-0">
              <ShieldCheck size={15} class="flex-shrink-0 {evaluationSummary?.has_active_certification ? 'text-emerald-400' : ''}" />
              <span class="truncate">Evaluaciones</span>
            </div>
            {#if evaluationSummary?.has_active_certification}
              <span class="px-1.5 py-0.2 rounded-full text-[9px] font-bold bg-emerald-500/20 text-emerald-300">
                Certificado
              </span>
            {:else if evaluations.length > 0}
              <span class="px-1.5 py-0.2 rounded-full text-[9px] font-bold bg-amber-500/20 text-amber-300">
                {evaluations.length}
              </span>
            {/if}
          </button>

          <button
            onclick={() => (activeTab = 'diff')}
            class="w-full flex items-center justify-between px-3 py-2.5 rounded-xl text-xs font-semibold transition-all cursor-pointer {activeTab === 'diff'
              ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold border border-[var(--card-id-color)]/20 shadow-xs'
              : 'text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] border border-transparent'}"
          >
            <div class="flex items-center gap-2 min-w-0">
              <FileDiff size={15} class="flex-shrink-0" />
              <span class="truncate">Visual Diff</span>
            </div>
            <span class="text-[9px] px-1.5 py-0.2 rounded border font-bold {changeImpact.color}">
              {changeImpact.level}
            </span>
          </button>

          <button
            onclick={() => (activeTab = 'history')}
            class="w-full flex items-center justify-between px-3 py-2.5 rounded-xl text-xs font-semibold transition-all cursor-pointer {activeTab === 'history'
              ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold border border-[var(--card-id-color)]/20 shadow-xs'
              : 'text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] border border-transparent'}"
          >
            <div class="flex items-center gap-2 min-w-0">
              <History size={15} class="flex-shrink-0" />
              <span class="truncate">Revisiones</span>
            </div>
            <span class="text-[9px] font-mono px-1.5 py-0.2 rounded bg-[var(--bg-card)] text-[var(--text-secondary)] font-bold border border-[var(--border-subtle)]">
              {revisions.length}
            </span>
          </button>
        </aside>

        <!-- Right Content Area -->
        <main class="flex-1 overflow-y-auto p-4 sm:p-6 min-w-0">
        {#if isLoading}
          <div class="h-48 flex flex-col items-center justify-center gap-2 text-[var(--text-muted)]">
            <RefreshCw size={24} class="animate-spin text-[var(--accent-cyan)]" />
            <span class="text-xs">Cargando borrador y telemetría de Agent Studio...</span>
          </div>

        {:else if activeTab === 'identity'}
          <div class="space-y-4 max-w-2xl">
            <div>
              <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Nombre del Agente</label>
              <input
                type="text"
                bind:value={formName}
                class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
                placeholder="Ej. Claude Fullstack Architect"
              />
            </div>

            <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div>
                <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Rol Operativo</label>
                <select
                  bind:value={formRole}
                  class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] cursor-pointer"
                >
                  <option value="developer">Developer (Fullstack / Backend)</option>
                  <option value="architect">Software Architect</option>
                  <option value="qa">QA / Quality Auditor</option>
                  <option value="tech_lead">Tech Lead / PO</option>
                  <option value="devops">DevOps / SRE</option>
                  <option value="security">Security Auditor</option>
                </select>
              </div>

              <div>
                <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Slug / Identificador</label>
                <input
                  type="text"
                  disabled
                  value={agent.slug || agent.id}
                  class="w-full bg-[var(--bg-subtle)]/50 border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs font-mono text-[var(--text-muted)] cursor-not-allowed"
                />
              </div>
            </div>

            <div class="p-3.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/30 text-xs space-y-1">
              <div class="font-bold text-[var(--text-primary)] flex items-center gap-1.5">
                <Shield size={14} class="text-[var(--accent-cyan)]" />
                <span>Gobernanza de Identidad Persistente</span>
              </div>
              <p class="text-[11px] text-[var(--text-muted)] leading-relaxed">
                El ID y Slug del especialista son estables y desacoplados del modelo LLM subyacente. Los cambios guardados se conservan en un borrador concurrente aislado con control de versiones atómico.
              </p>
            </div>
          </div>

        {:else if activeTab === 'instructions'}
          <div class="space-y-3">
            <div class="flex items-center justify-between text-xs text-[var(--text-muted)] flex-wrap gap-2">
              <div class="flex items-center gap-2">
                <span>Instrucciones del Sistema (System Prompt)</span>
                <!-- Mode Switcher -->
                <div class="flex items-center bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-md p-0.5 text-[11px]">
                  <button
                    type="button"
                    onclick={() => (instructionsMode = 'edit')}
                    class="px-2 py-0.5 rounded font-semibold cursor-pointer {instructionsMode === 'edit' ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold shadow-2xs' : 'text-[var(--text-muted)]'}"
                  >
                    Editor
                  </button>
                  <button
                    type="button"
                    onclick={() => (instructionsMode = 'preview')}
                    class="px-2 py-0.5 rounded font-semibold cursor-pointer {instructionsMode === 'preview' ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold shadow-2xs' : 'text-[var(--text-muted)]'}"
                  >
                    Vista Previa
                  </button>
                </div>
              </div>

              <div class="flex items-center gap-2">
                <span class="font-mono text-[11px] {estimatedTokens > 32000 ? 'text-rose-400 font-bold' : 'text-[var(--card-id-color)]'}">
                  ~{estimatedTokens.toLocaleString()} tokens
                </span>
                {#if estimatedTokens > 32000}
                  <span class="text-rose-400 font-bold text-[10px]">⚠️ Excede límite 32k</span>
                {/if}
              </div>
            </div>

            {#if instructionsMode === 'edit'}
              <textarea
                bind:value={formPrompt}
                rows={14}
                class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl p-3 text-xs font-mono text-[var(--text-primary)] leading-relaxed focus:outline-none focus:border-[var(--accent-cyan)] resize-y"
                placeholder="Instrucciones detalladas de comportamiento, restricciones de arquitectura, comandos permitidos y estándares de código..."
              ></textarea>
            {:else}
              <div class="w-full bg-[var(--bg-subtle)]/70 border border-[var(--border-subtle)] rounded-xl p-4 text-xs font-mono text-[var(--text-primary)] leading-relaxed max-h-[420px] overflow-y-auto whitespace-pre-wrap">
                {formPrompt || 'Sin instrucciones redactadas en el borrador.'}
              </div>
            {/if}
          </div>

        {:else if activeTab === 'runtime'}
          <div class="space-y-4 max-w-xl">
            <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div>
                <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Proveedor de LLM</label>
                <select
                  bind:value={formProvider}
                  class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] cursor-pointer"
                >
                  <option value="google">Google Gemini</option>
                  <option value="anthropic">Anthropic Claude</option>
                  <option value="openai">OpenAI GPT</option>
                  <option value="ollama">Ollama (Local)</option>
                  <option value="human">Humano (Operador)</option>
                </select>
              </div>

              <div>
                <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Modelo Específico</label>
                <input
                  type="text"
                  bind:value={formModelName}
                  class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs font-mono text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
                  placeholder="gemini-2.5-pro, claude-3-5-sonnet, etc."
                />
              </div>
            </div>

            <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div>
                <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">
                  Temperatura ({formTemperature.toFixed(1)})
                </label>
                <div class="flex items-center gap-2">
                  <input
                    type="range"
                    min="0"
                    max="2"
                    step="0.1"
                    bind:value={formTemperature}
                    class="w-full accent-[var(--accent-cyan)] cursor-pointer"
                  />
                  <span class="text-xs font-mono font-bold text-[var(--card-id-color)] w-7 text-right">
                    {formTemperature.toFixed(1)}
                  </span>
                </div>
              </div>

              <div>
                <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Timeout de Ejecución (seg)</label>
                <select
                  bind:value={formTimeoutSeconds}
                  class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)] cursor-pointer font-mono"
                >
                  <option value={15}>15 segundos (Micro-tasks)</option>
                  <option value={30}>30 segundos (Estándar Dead-Man)</option>
                  <option value={45}>45 segundos (Recomendado)</option>
                  <option value={60}>60 segundos</option>
                  <option value={120}>120 segundos (Complejas)</option>
                </select>
              </div>
            </div>

            <div class="p-3.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/30 text-xs space-y-1">
              <span class="font-bold text-[var(--text-primary)]">Política de Gobernanza y FinOps</span>
              <p class="text-[11px] text-[var(--text-muted)]">
                Este especialista operará en sandbox aislado con dead-man switch de {formTimeoutSeconds}s y límite de tokens controlado por el sprint activo.
              </p>
            </div>
          </div>

        {:else if activeTab === 'capabilities'}
          <div class="space-y-4 max-w-2xl">
            <div>
              <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-1">Añadir Nueva Capacidad / Competencia</label>
              <div class="flex gap-2">
                <input
                  type="text"
                  bind:value={newCapInput}
                  onkeydown={(e) => e.key === 'Enter' && (e.preventDefault(), addCapability())}
                  placeholder="Ej. rust_backend, svelte5, sqlx_migrations, k8s"
                  class="flex-1 bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-cyan)]"
                />
                <button
                  type="button"
                  onclick={addCapability}
                  class="px-3 py-2 rounded-lg btn-primary text-xs font-semibold cursor-pointer"
                >
                  + Añadir
                </button>
              </div>
            </div>

            <div>
              <label class="block text-xs font-semibold text-[var(--text-secondary)] mb-2">Capacidades Declaradas ({formCapabilities.length})</label>
              <div class="flex flex-wrap gap-2">
                {#each formCapabilities as cap}
                  <span class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-xs font-medium bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] border border-[var(--accent-cyan)]/30 shadow-2xs">
                    <Sparkles size={11} />
                    <span>{cap}</span>
                    <button
                      type="button"
                      onclick={() => removeCapability(cap)}
                      class="hover:text-rose-400 cursor-pointer ml-1"
                    >
                      ×
                    </button>
                  </span>
                {/each}
                {#if formCapabilities.length === 0}
                  <span class="text-xs text-[var(--text-muted)] italic">No se han declarado competencias explícitas para este agente.</span>
                {/if}
              </div>
            </div>
          </div>

        {:else if activeTab === 'evaluations'}
          <div class="space-y-4">
            <!-- Certification Banner -->
            <div class="p-4 rounded-xl border flex items-center justify-between gap-4 flex-wrap {evaluationSummary?.has_active_certification ? 'bg-emerald-500/10 border-emerald-500/30 text-emerald-300' : 'bg-[var(--bg-subtle)] border-[var(--border-subtle)] text-[var(--text-secondary)]'}">
              <div class="flex items-center gap-3">
                <div class="p-2.5 rounded-xl {evaluationSummary?.has_active_certification ? 'bg-emerald-500/20 text-emerald-400' : 'bg-[var(--bg-card)] text-[var(--text-muted)]'}">
                  <ShieldCheck size={24} />
                </div>
                <div>
                  <div class="text-sm font-bold flex items-center gap-2">
                    {#if evaluationSummary?.has_active_certification}
                      <span>CERTIFICADO EGM</span>
                      <span class="px-2 py-0.5 rounded-full text-[10px] font-bold bg-emerald-500/20 text-emerald-300 border border-emerald-500/40">
                        Score {(evaluationSummary.avg_score * 100).toFixed(0)}%
                      </span>
                    {:else}
                      <span>NO CERTIFICADO / EVALUACIÓN PENDIENTE</span>
                    {/if}
                  </div>
                  <p class="text-xs opacity-85 mt-0.5">
                    {#if evaluationSummary?.has_active_certification}
                      Especialista verificado en sandbox aislado. Confiabilidad empírica activa con vigencia de 30 días.
                    {:else}
                      Ejecute la suite de evaluación en sandbox para verificar capacidades declaradas, robustez adversarial y calidad de contratos.
                    {/if}
                  </p>
                </div>
              </div>

              <!-- Runner Buttons -->
              <div class="flex items-center gap-2 flex-wrap">
                <button
                  onclick={() => handleRunEvaluation(true)}
                  disabled={isEvaluating}
                  class="px-3 py-1.5 rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] text-xs font-semibold text-[var(--text-primary)] border border-[var(--border-subtle)] flex items-center gap-1.5 cursor-pointer shadow-xs"
                  title="Ejecutar prueba rápida en seco sobre el borrador actual sin alterar certificaciones públicas"
                >
                  <Play size={12} class={isEvaluating ? 'animate-spin' : ''} />
                  <span>Dry-Run (Borrador)</span>
                </button>

                <button
                  onclick={() => handleRunEvaluation(false)}
                  disabled={isEvaluating || !activeRevision}
                  class="px-3.5 py-1.5 rounded-lg btn-primary font-bold text-xs flex items-center gap-1.5 cursor-pointer shadow-xs active:scale-98"
                  title="Ejecutar suite completa y certificar capacidades de la revisión publicada"
                >
                  <ShieldCheck size={14} class={isEvaluating ? 'animate-spin text-white' : ''} />
                  <span>{isEvaluating ? 'Evaluando...' : 'Evaluar & Certificar Sandbox'}</span>
                </button>
              </div>
            </div>

            <!-- Latest Evaluation Details if available -->
            {#if latestReport}
              <div class="p-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] space-y-3">
                <div class="flex items-center justify-between text-xs border-b border-[var(--border-subtle)] pb-2 flex-wrap gap-2">
                  <div class="flex items-center gap-2 font-bold">
                    <span>Resultado de Última Evaluación:</span>
                    <span class="px-2 py-0.5 rounded font-mono font-bold {latestReport.status === 'PASSED' ? 'bg-emerald-500/20 text-emerald-300' : 'bg-rose-500/20 text-rose-300'}">
                      {latestReport.status} ({(latestReport.overall_score * 100).toFixed(0)}%)
                    </span>
                  </div>
                  <div class="text-[11px] text-[var(--text-muted)] font-mono">
                    {latestReport.runtime_fingerprint} • ~{latestReport.tokens_used} tokens (${latestReport.cost_usd})
                  </div>
                </div>

                <!-- Test Cases Breakdown -->
                <div class="grid grid-cols-1 md:grid-cols-2 gap-2.5">
                  {#each latestReport.cases as c}
                    <div class="p-3 rounded-lg border text-xs {c.passed ? 'bg-emerald-500/5 border-emerald-500/20 text-[var(--text-primary)]' : 'bg-rose-500/5 border-rose-500/20 text-[var(--text-primary)]'}">
                      <div class="flex items-center justify-between font-semibold mb-1">
                        <span class="flex items-center gap-1.5">
                          {#if c.passed}
                            <CheckCircle2 size={13} class="text-emerald-400" />
                          {:else}
                            <AlertTriangle size={13} class="text-rose-400" />
                          {/if}
                          <span>{c.name}</span>
                        </span>
                        <span class="font-mono font-bold text-[11px] {c.passed ? 'text-emerald-400' : 'text-rose-400'}">
                          {(c.score * 100).toFixed(0)}%
                        </span>
                      </div>
                      <p class="text-[11px] text-[var(--text-muted)] leading-relaxed mt-1">{c.details}</p>
                    </div>
                  {/each}
                </div>

                {#if latestReport.certified_capabilities?.length > 0}
                  <div class="pt-1 text-xs">
                    <span class="font-semibold text-emerald-400">Capacidades Certificadas: </span>
                    {#each latestReport.certified_capabilities as cap}
                      <span class="inline-block mr-1.5 px-2 py-0.5 rounded bg-emerald-500/10 text-emerald-300 font-mono text-[10px] border border-emerald-500/30">
                        ✓ {cap}
                      </span>
                    {/each}
                  </div>
                {/if}
              </div>
            {/if}

            <!-- Historical Evaluations List -->
            <div class="p-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] space-y-3">
              <div class="flex items-center justify-between text-xs">
                <span class="font-semibold text-[var(--text-primary)]">Historial de Evaluaciones y Evidencias</span>
                <span class="text-[var(--text-muted)] font-mono text-[11px]">{evaluations.length} ejecuciones registradas</span>
              </div>

              {#if evaluations.length === 0}
                <div class="p-6 text-center text-xs text-[var(--text-muted)]">
                  No se han registrado evaluaciones para este especialista todavía. Presione "Evaluar & Certificar Sandbox" para comenzar.
                </div>
              {:else}
                <div class="space-y-2">
                  {#each evaluations as ev}
                    <div class="p-3 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] flex items-center justify-between gap-3 text-xs flex-wrap">
                      <div class="flex items-center gap-2.5">
                        <span class="px-2 py-0.5 rounded text-[10px] font-bold font-mono {ev.status === 'PASSED' ? 'bg-emerald-500/20 text-emerald-300' : 'bg-rose-500/20 text-rose-300'}">
                          {ev.status}
                        </span>
                        <div>
                          <span class="font-mono font-semibold">{ev.evaluation_id}</span>
                          <span class="text-[var(--text-muted)] ml-2 text-[11px]">{ev.created_at || 'Reciente'}</span>
                        </div>
                      </div>
                      <div class="flex items-center gap-3">
                        {#if ev.score !== null && ev.score !== undefined}
                          <span class="font-mono font-bold text-xs {ev.score >= 0.85 ? 'text-emerald-400' : 'text-amber-400'}">
                            Score: {(ev.score * 100).toFixed(0)}%
                          </span>
                        {/if}
                        <span class="text-[11px] text-[var(--text-muted)] font-mono">
                          {ev.tokens_used || 0}t
                        </span>
                        {#if ev.evidence_uri}
                          <a
                            href={ev.evidence_uri}
                            target="_blank"
                            class="text-[11px] font-semibold text-[var(--card-id-color)] hover:underline"
                          >
                            Ver Evidencia
                          </a>
                        {/if}
                      </div>
                    </div>
                  {/each}
                </div>
              {/if}
            </div>

            <!-- Export / Portability Section -->
            <div class="p-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] flex items-center justify-between gap-3 flex-wrap">
              <div>
                <div class="text-xs font-bold text-[var(--text-primary)]">Portabilidad Declarativa Sanitizada</div>
                <p class="text-[11px] text-[var(--text-muted)] mt-0.5">
                  Exporta este especialista como paquete estándar (manifiesto, instrucciones limpias, capacidades y telemetría) sin credenciales privadas ni secretos.
                </p>
              </div>
              <div class="flex items-center gap-2">
                <button
                  onclick={() => handleExportBundle('yaml')}
                  class="px-3 py-1.5 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-xs font-semibold text-[var(--text-primary)] border border-[var(--border-subtle)] flex items-center gap-1.5 cursor-pointer shadow-xs"
                >
                  <Download size={13} />
                  <span>Descargar YAML</span>
                </button>
                <button
                  onclick={() => handleExportBundle('json')}
                  class="px-3 py-1.5 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-xs font-semibold text-[var(--text-primary)] border border-[var(--border-subtle)] flex items-center gap-1.5 cursor-pointer shadow-xs"
                >
                  <Download size={13} />
                  <span>Descargar JSON</span>
                </button>
              </div>
            </div>
          </div>

        {:else if activeTab === 'diff'}
          <div class="space-y-4">
            <!-- Impact Assessment Banner -->
            <div class="p-3.5 rounded-xl border flex items-center justify-between gap-3 flex-wrap {changeImpact.color}">
              <div class="flex items-center gap-2.5">
                <FileDiff size={18} class="flex-shrink-0" />
                <div>
                  <div class="text-xs font-bold flex items-center gap-2">
                    <span>Clasificación de Impacto: {changeImpact.level}</span>
                    {#if (changeImpact as any).reason}
                      <span class="opacity-80 font-normal">• {(changeImpact as any).reason}</span>
                    {/if}
                  </div>
                  <p class="text-[11px] opacity-90 mt-0.5">
                    Comparación entre el borrador de trabajo y la revisión publicada activa ({activeRevision ? `v${activeRevision.version}` : 'Ninguna'}).
                  </p>
                </div>
              </div>

              <!-- Diff Stats Badges -->
              <div class="flex items-center gap-2 text-xs font-mono">
                <span class="px-2 py-0.5 rounded bg-emerald-500/20 text-emerald-300 font-bold border border-emerald-500/30">
                  +{diffStats.added}
                </span>
                <span class="px-2 py-0.5 rounded bg-rose-500/20 text-rose-300 font-bold border border-rose-500/30">
                  -{diffStats.removed}
                </span>
                <span class="px-2 py-0.5 rounded bg-[var(--bg-subtle)] text-[var(--text-muted)] border border-[var(--border-subtle)]">
                  {diffStats.unchanged} =
                </span>
              </div>
            </div>

            <!-- Configuration Metadata Diffs -->
            <div class="grid grid-cols-2 sm:grid-cols-4 gap-2.5 text-xs">
              <div class="p-2.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/40">
                <span class="text-[10px] text-[var(--text-muted)] block font-semibold mb-1">PROVEEDOR / MODELO</span>
                <div class="font-mono text-[11px] truncate">
                  {#if originalManifest && (originalManifest.provider !== formProvider || originalManifest.model_name !== formModelName)}
                    <span class="text-rose-400 line-through mr-1">{originalManifest.provider}/{originalManifest.model_name}</span>
                    <span class="text-emerald-400 font-bold">{formProvider}/{formModelName}</span>
                  {:else}
                    <span class="text-[var(--text-secondary)]">{formProvider}/{formModelName}</span>
                  {/if}
                </div>
              </div>

              <div class="p-2.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/40">
                <span class="text-[10px] text-[var(--text-muted)] block font-semibold mb-1">TEMPERATURA</span>
                <div class="font-mono text-[11px]">
                  {#if originalManifest && originalManifest.temperature !== formTemperature}
                    <span class="text-rose-400 line-through mr-1">{originalManifest.temperature ?? 0.2}</span>
                    <span class="text-emerald-400 font-bold">{formTemperature}</span>
                  {:else}
                    <span class="text-[var(--text-secondary)]">{formTemperature}</span>
                  {/if}
                </div>
              </div>

              <div class="p-2.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/40">
                <span class="text-[10px] text-[var(--text-muted)] block font-semibold mb-1">TIMEOUT</span>
                <div class="font-mono text-[11px]">
                  {#if originalManifest && originalManifest.timeout_seconds !== formTimeoutSeconds}
                    <span class="text-rose-400 line-through mr-1">{originalManifest.timeout_seconds ?? 45}s</span>
                    <span class="text-emerald-400 font-bold">{formTimeoutSeconds}s</span>
                  {:else}
                    <span class="text-[var(--text-secondary)]">{formTimeoutSeconds}s</span>
                  {/if}
                </div>
              </div>

              <div class="p-2.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/40">
                <span class="text-[10px] text-[var(--text-muted)] block font-semibold mb-1">CAPACIDADES</span>
                <div class="font-mono text-[11px] flex items-center gap-1 flex-wrap">
                  <span class="text-[var(--text-secondary)]">{formCapabilities.length} declaradas</span>
                </div>
              </div>
            </div>

            <!-- View Mode Switcher -->
            <div class="flex items-center justify-between gap-2 border-b border-[var(--border-subtle)] pb-2">
              <span class="text-xs font-semibold text-[var(--text-secondary)]">Instrucciones / System Prompt</span>
              <div class="flex items-center rounded-lg bg-[var(--bg-subtle)] p-0.5 border border-[var(--border-subtle)] text-xs">
                <button
                  type="button"
                  onclick={() => (diffViewMode = 'unified')}
                  class="px-2.5 py-1 rounded-md font-semibold cursor-pointer transition-colors {diffViewMode === 'unified'
                    ? 'bg-[var(--bg-card)] text-[var(--text-primary)] shadow-xs'
                    : 'text-[var(--text-muted)] hover:text-[var(--text-secondary)]'}"
                >
                  Unificada
                </button>
                <button
                  type="button"
                  onclick={() => (diffViewMode = 'split')}
                  class="px-2.5 py-1 rounded-md font-semibold cursor-pointer transition-colors {diffViewMode === 'split'
                    ? 'bg-[var(--bg-card)] text-[var(--text-primary)] shadow-xs'
                    : 'text-[var(--text-muted)] hover:text-[var(--text-secondary)]'}"
                >
                  Lado a Lado
                </button>
              </div>
            </div>

            <!-- Diff Display Panels -->
            {#if diffViewMode === 'unified'}
              <div class="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] font-mono text-xs overflow-hidden shadow-xs">
                <div class="p-2 border-b border-[var(--border-subtle)] bg-[var(--bg-subtle)] text-[11px] font-bold text-[var(--text-muted)] flex items-center justify-between">
                  <span>Línea a línea resaltado (+ Verde / - Rojo)</span>
                  <span>{lineDiff.length} líneas evaluadas</span>
                </div>
                <div class="max-h-80 overflow-y-auto divide-y divide-[var(--border-subtle)]/30">
                  {#each lineDiff as line}
                    <div class="flex items-start text-[11px] py-1 px-2.5 font-mono leading-relaxed transition-colors {line.type === 'added'
                      ? 'bg-emerald-500/15 text-emerald-300 border-l-3 border-emerald-500 font-semibold'
                      : line.type === 'removed'
                      ? 'bg-rose-500/15 text-rose-300 border-l-3 border-rose-500 line-through opacity-85'
                      : 'text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)]/40'}">
                      <div class="w-12 text-right pr-3 select-none text-[10px] text-[var(--text-muted)] flex-shrink-0">
                        {line.oldNum || ''} {line.newNum ? (line.oldNum ? '/' : '+') + line.newNum : ''}
                      </div>
                      <div class="w-5 text-center select-none font-bold flex-shrink-0 {line.type === 'added' ? 'text-emerald-400' : line.type === 'removed' ? 'text-rose-400' : 'text-transparent'}">
                        {line.type === 'added' ? '+' : line.type === 'removed' ? '-' : ' '}
                      </div>
                      <pre class="flex-1 whitespace-pre-wrap font-mono break-all">{line.text || ' '}</pre>
                    </div>
                  {/each}
                  {#if lineDiff.length === 0}
                    <div class="p-6 text-center text-xs text-[var(--text-muted)] italic">
                      No hay diferencias en las instrucciones del sistema.
                    </div>
                  {/if}
                </div>
              </div>
            {:else}
              <!-- Split / Side-by-side View -->
              <div class="grid grid-cols-1 md:grid-cols-2 gap-3 text-xs font-mono">
                <div class="p-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/50">
                  <div class="font-bold text-[var(--text-muted)] mb-2 pb-1 border-b border-[var(--border-subtle)] flex items-center justify-between">
                    <span>PUBLICADO ({activeRevision ? `v${activeRevision.version}` : 'Ninguno'})</span>
                    <span class="text-[10px]">SHA256: {activeRevision?.instructions_sha256?.substring(0, 8) || 'N/A'}</span>
                  </div>
                  <pre class="whitespace-pre-wrap text-[11px] text-[var(--text-secondary)] max-h-72 overflow-y-auto leading-relaxed">{activeRevision?.instructions_markdown || 'Sin instrucciones previas'}</pre>
                </div>

                <div class="p-3 rounded-xl border border-emerald-500/30 bg-emerald-500/5">
                  <div class="font-bold text-emerald-400 mb-2 pb-1 border-b border-emerald-500/20 flex items-center justify-between">
                    <span>BORRADOR ACTUAL (ETag: {draft?.etag || 1})</span>
                    <span class="text-[10px]">~{estimatedTokens} tokens</span>
                  </div>
                  <pre class="whitespace-pre-wrap text-[11px] text-[var(--text-primary)] max-h-72 overflow-y-auto leading-relaxed">{formPrompt}</pre>
                </div>
              </div>
            {/if}
          </div>

        {:else if activeTab === 'history'}
          <div class="space-y-3">
            <div class="flex items-center justify-between text-xs text-[var(--text-muted)] mb-1">
              <span>Historial Cronológico de Revisiones Inmutables</span>
              <span>{revisions.length} revisiones registradas</span>
            </div>

            <div class="space-y-2">
              {#each revisions as rev}
                <div class="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] overflow-hidden transition-all hover:border-[var(--border-bright)]">
                  <div class="p-3 flex items-center justify-between gap-3 flex-wrap">
                    <div class="flex items-center gap-3">
                      <span class="w-8 h-8 rounded-lg font-mono font-bold text-xs flex items-center justify-center {rev.status === 'PUBLISHED' ? 'bg-emerald-500/15 text-emerald-400 border border-emerald-500/30' : 'bg-slate-500/15 text-slate-400 border border-slate-500/30'}">
                        v{rev.version}
                      </span>
                      <div>
                        <div class="flex items-center gap-2">
                          <span class="text-xs font-bold text-[var(--text-primary)]">{rev.revision_id}</span>
                          <span class="text-[9px] font-bold px-1.5 py-0.2 rounded border {rev.status === 'PUBLISHED' ? 'bg-emerald-500/15 text-emerald-400 border-emerald-500/30' : 'bg-slate-500/15 text-slate-400 border-slate-500/30'}">
                            {rev.status}
                          </span>
                        </div>
                        <div class="text-[11px] text-[var(--text-muted)] flex items-center gap-2 mt-0.5">
                          <span>Por {rev.created_by}</span>
                          <span>•</span>
                          <span class="font-mono text-[10px]">SHA: {rev.instructions_sha256?.substring(0, 12)}...</span>
                          {#if rev.published_at || rev.created_at}
                            <span>•</span>
                            <span class="text-[10px]">{new Date(rev.published_at || rev.created_at || '').toLocaleString()}</span>
                          {/if}
                        </div>
                      </div>
                    </div>

                    <div class="flex items-center gap-2">
                      <button
                        type="button"
                        onclick={() => (expandedRevId = expandedRevId === rev.revision_id ? null : rev.revision_id)}
                        class="px-2 py-1 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-xs text-[var(--text-secondary)] border border-[var(--border-subtle)] cursor-pointer transition-colors"
                      >
                        {expandedRevId === rev.revision_id ? 'Ocultar Detalle' : 'Ver Detalle'}
                      </button>

                      {#if rev.status !== 'PUBLISHED'}
                        <button
                          type="button"
                          use:requires={'admin'} onclick={() => handleRestore(rev)}
                          disabled={isRestoring}
                          class="px-2.5 py-1 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-xs font-semibold text-[var(--text-primary)] border border-[var(--border-subtle)] flex items-center gap-1 cursor-pointer transition-colors shadow-2xs"
                          title="Restaurar esta versión como borrador activo"
                        >
                          <RotateCcw size={12} class={isRestoring ? 'animate-spin' : ''} />
                          <span>Restaurar (Rollback)</span>
                        </button>
                      {:else}
                        <span class="text-xs text-emerald-400 font-semibold flex items-center gap-1 px-2 py-1 rounded-lg bg-emerald-500/10 border border-emerald-500/30">
                          <CheckCircle2 size={13} />
                          <span>Activa</span>
                        </span>
                      {/if}
                    </div>
                  </div>

                  <!-- Expanded Details Inspection Panel -->
                  {#if expandedRevId === rev.revision_id}
                    <div class="p-3 border-t border-[var(--border-subtle)] bg-[var(--bg-subtle)]/40 space-y-2 text-xs font-mono animate-in fade-in duration-100">
                      <div>
                        <span class="font-bold text-[var(--text-muted)] text-[10px] block mb-1">MANIFEST JSON:</span>
                        <pre class="p-2 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[11px] max-h-36 overflow-y-auto whitespace-pre-wrap">{rev.manifest_json}</pre>
                      </div>
                      <div>
                        <span class="font-bold text-[var(--text-muted)] text-[10px] block mb-1">INSTRUCCIONES / SYSTEM PROMPT:</span>
                        <pre class="p-2 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] text-[11px] max-h-48 overflow-y-auto whitespace-pre-wrap text-[var(--text-secondary)]">{rev.instructions_markdown || 'Sin instrucciones'}</pre>
                      </div>
                    </div>
                  {/if}
                </div>
              {/each}

              {#if revisions.length === 0}
                <div class="p-6 text-center text-xs text-[var(--text-muted)] border border-dashed border-[var(--border-subtle)] rounded-xl">
                  No hay revisiones publicadas todavía para este agente.
                </div>
              {/if}
            </div>
          </div>
        {/if}
        </main>
      </div>

    </div>
  </div>

  <!-- Concurrency Conflict Resolution Modal (409) -->
  {#if showConflictModal}
    <div class="fixed inset-0 z-60 flex items-center justify-center p-4 bg-black/80 backdrop-blur-xs select-none">
      <div class="bg-[var(--bg-card)] border border-rose-500/40 rounded-2xl p-5 max-w-lg w-full shadow-2xl animate-in zoom-in-95 duration-150 space-y-4">
        <div class="flex items-center gap-2.5 text-rose-400">
          <AlertTriangle size={20} class="flex-shrink-0" />
          <h3 class="text-base font-bold text-[var(--text-primary)]">Conflicto de Concurrencia (409 Conflict)</h3>
        </div>

        <p class="text-xs text-[var(--text-muted)] leading-relaxed">
          El borrador fue modificado concurrentemente por otro usuario o proceso mientras editabas. Tu ETag local quedó desfasado.
        </p>

        <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-xs font-mono text-[var(--text-secondary)] max-h-36 overflow-y-auto">
          <div class="font-bold text-[var(--text-primary)] mb-1">Contenido Remoto Actual:</div>
          <pre class="whitespace-pre-wrap text-[11px]">{JSON.stringify(conflictRemoteContent, null, 2)}</pre>
        </div>

        <div class="flex items-center justify-end gap-2 pt-2">
          <button
            onclick={resolveConflictAcceptRemote}
            class="px-3 py-1.5 rounded-lg bg-[var(--bg-subtle)] hover:bg-[var(--bg-card-hover)] text-xs font-semibold text-[var(--text-primary)] border border-[var(--border-subtle)] cursor-pointer"
          >
            Cargar Versión Remota
          </button>
          <button
            onclick={resolveConflictOverwrite}
            class="px-3.5 py-1.5 rounded-lg bg-rose-600 hover:bg-rose-500 text-white font-bold text-xs cursor-pointer shadow-xs"
          >
            Forzar Sobrescritura
          </button>
        </div>
      </div>
    </div>
  {/if}
{/if}
