<script lang="ts">
  import { requires } from '../../auth.svelte';
  import { rework } from '../../rework.svelte';
  import { owner } from '../../owner.svelte';
  import { onMount } from 'svelte';
  import { loadCauses, type ReworkCause } from '../../retroCauses';
  import type { Story, Project, Sprint, ProjectReadinessReport, Decision, EgmAuditResult } from '../../types';
  import {
    CheckSquare,
    ShieldCheck,
    AlertTriangle,
    RefreshCw,
    Bot,
    ArrowRight,
    CheckCircle2,
    FileCheck2,
    Clock,
    XCircle,
    ChevronDown,
    ChevronUp,
    Smartphone,
    Terminal,
    Copy,
    Check,
    Sparkles,
    Play,
    Award,
    MessageSquare,
    Send,
    Layers,
    Volume2,
    SquareSlash,
    BrainCircuit
  } from 'lucide-svelte';

  interface Props {
    projectId?: string;
    currentProject?: Project;
    sprint?: Sprint;
    stories?: Story[];
    onStatusChange?: (storyId: string, newStatus: Story['status']) => void;
    onStoryClick?: (story: Story) => void;
    onNavigate?: (view: string) => void;
  }

  let {
    projectId = 'proj-orqestrai',
    currentProject,
    sprint,
    stories = [],
    onStatusChange,
    onStoryClick,
    onNavigate = () => {},
  }: Props = $props();

  let isLoading = $state(false);
  let isAuditingStoryId = $state<string | null>(null);
  let report = $state<ProjectReadinessReport | null>(null);
  let decisions = $state<Decision[]>([]);
  let auditResults = $state<Record<string, EgmAuditResult>>({});
  let expandedFindings = $state<Record<string, boolean>>({});
  let showTechnicalAccordion = $state(false);

  let fetchedStories = $state<Story[]>([]);
  let currentActiveSprint = $state<Sprint | null>(null);
  let allProjectSprints = $state<Sprint[]>([]);
  let selectedSprintId = $state<string | null>(null);

  // Deliverables feedback modal
  let activeObservingDeliverableId = $state<string | null>(null);
  let poObservationText = $state('');
  // Causa del rechazo, para la retrospectiva
  let poObservationCause = $state('');
  let reworkCauses = $state<ReworkCause[]>([]);
  let isSubmittingObservation = $state(false);
  let observationSuccessMsg = $state<string | null>(null);

  let isClosingSprint = $state(false);
  let sprintClosedSuccess = $state(false);

  // Local storage for deliverable statuses & observations
  let deliverableStatuses = $state<Record<string, 'pending' | 'approved' | 'needs_work'>>({});
  let deliverableNotes = $state<Record<string, string>>({});

  function formatLocalTime(ts?: string): string {
    if (!ts) return 'Reciente';
    try {
      const utcStr = ts.includes('Z') || ts.includes('+') ? ts : ts.replace(' ', 'T') + 'Z';
      const d = new Date(utcStr);
      return isNaN(d.getTime()) ? ts : d.toLocaleDateString([], { month: 'short', day: 'numeric' }) + ' ' + d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    } catch {
      return ts;
    }
  }

  async function loadAllSprints() {
    if (!projectId) return;
    try {
      const res = await fetch(`/api/projects/${projectId}/sprints`);
      if (res.ok) {
        allProjectSprints = await res.json();
        if (!selectedSprintId && allProjectSprints.length > 0) {
          const active = allProjectSprints.find(s => s.status === 'active');
          selectedSprintId = active?.id || sprint?.id || allProjectSprints[0].id;
        }
      }
    } catch (e) {
      console.warn('Error loading all sprints in ReviewsView:', e);
    }
  }

  async function loadSprintStories(targetSprintId?: string) {
    if (!projectId) return;
    try {
      const activeSprintRes = await fetch(`/api/projects/${projectId}/sprints/active`);
      if (activeSprintRes.ok) {
        currentActiveSprint = await activeSprintRes.json();
      }
      const sId = targetSprintId || selectedSprintId || sprint?.id || currentActiveSprint?.id;
      const url = sId
        ? `/api/projects/${projectId}/stories?sprint_id=${sId}`
        : `/api/projects/${projectId}/stories`;
      const res = await fetch(url);
      if (res.ok) {
        fetchedStories = await res.json();
      }
    } catch (e) {
      console.warn('Error fetching sprint stories in ReviewsView:', e);
    }
  }

  // Entregables definidos para el sprint (tabla sprint_deliverables). Si no hay, se sintetiza uno genérico.
  interface StoredDeliverable {
    id: string;
    number: number;
    title: string;
    icon_type: string;
    tag: string;
    what_to_evaluate: string;
    test_instruction: string;
    expected_outcome: string;
    linked_story_ids: string[];
    technical_titles: string[];
  }
  let storedDeliverables = $state<StoredDeliverable[]>([]);

  async function loadDeliverables(sprintId: string) {
    try {
      const res = await fetch(`/api/sprints/${encodeURIComponent(sprintId)}/deliverables`);
      storedDeliverables = res.ok ? await res.json() : [];
    } catch (e) {
      console.warn('Error loading sprint deliverables:', e);
      storedDeliverables = [];
    }
  }

  // React to sprint selection change
  $effect(() => {
    if (selectedSprintId) {
      loadSprintStories(selectedSprintId);
    }
  });

  $effect(() => {
    const sId = activeSprint?.id;
    if (sId) {
      loadDeliverables(sId);
    } else {
      storedDeliverables = [];
    }
  });

  async function loadReadinessData() {
    isLoading = true;
    try {
      const res = await fetch(`/api/projects/${projectId}/readiness-gate`);
      if (res.ok) {
        report = await res.json();
      }

      const decRes = await fetch(`/api/projects/${projectId}/decisions`);
      if (decRes.ok) {
        decisions = await decRes.json();
      }
    } catch (e) {
      console.warn('Error loading readiness gate:', e);
    } finally {
      isLoading = false;
    }
  }

  let activeSprint = $derived.by(() => {
    if (selectedSprintId && allProjectSprints.length > 0) {
      const found = allProjectSprints.find(s => s.id === selectedSprintId);
      if (found) return found;
    }
    return currentActiveSprint || sprint || (allProjectSprints.length > 0 ? allProjectSprints[0] : null);
  });

  // Stories belonging to current sprint
  let sprintStories = $derived.by(() => {
    if (fetchedStories.length > 0) return fetchedStories;
    if (activeSprint?.id) {
      const filtered = stories.filter(s => s.sprint_id === activeSprint.id);
      if (filtered.length > 0) return filtered;
    }
    return stories;
  });

  // PRODUCT DELIVERABLES DEFINITION (PO LEVEL)
  interface ProductDeliverable {
    id: string;
    number: number;
    title: string;
    iconType: 'voice' | 'bargein' | 'memory' | 'generic';
    tag: string;
    whatToEvaluate: string;
    testInstruction: string;
    expectedOutcome: string;
    linkedStoryIds: string[];
    technicalTitles: string[];
  }

  let productDeliverables = $derived.by<ProductDeliverable[]>(() => {
    if (storedDeliverables.length > 0) {
      const iconTypes = ['voice', 'bargein', 'memory', 'generic'] as const;
      return storedDeliverables.map(d => ({
        id: d.id,
        number: d.number,
        title: d.title,
        iconType: (iconTypes as readonly string[]).includes(d.icon_type)
          ? (d.icon_type as ProductDeliverable['iconType'])
          : 'generic',
        tag: d.tag,
        whatToEvaluate: d.what_to_evaluate,
        testInstruction: d.test_instruction,
        expectedOutcome: d.expected_outcome,
        linkedStoryIds: d.linked_story_ids,
        technicalTitles: d.technical_titles,
      }));
    }

    // Default synthesis for other projects or generic sprints
    if (sprintStories.length === 0) {
      return [];
    }

    return [
      {
        id: `deliv-${activeSprint?.id || 'gen'}-1`,
        number: 1,
        title: `Incremento Funcional de ${activeSprint?.name || 'Sprint'}`,
        iconType: 'generic',
        tag: '🚀 Entrega de Producto',
        whatToEvaluate: 'Evaluar el comportamiento general del incremento funcional conforme a los requerimientos acordados.',
        testInstruction: 'Prueba el flujo principal de usuario en el cliente correspondiente (web, móvil o API).',
        expectedOutcome: 'El sistema responde de acuerdo a las especificaciones sin errores bloqueantes.',
        linkedStoryIds: sprintStories.map(s => s.id),
        technicalTitles: sprintStories.map(s => s.title)
      }
    ];
  });

  // Check deliverable status
  function getDeliverableStatus(deliv: ProductDeliverable): 'pending' | 'approved' | 'needs_work' {
    if (deliverableStatuses[deliv.id]) {
      return deliverableStatuses[deliv.id];
    }
    // If the entire sprint is completed in DB, all its deliverables are approved
    if (activeSprint?.status === 'completed') {
      return 'approved';
    }
    const linked = sprintStories.filter(s => deliv.linkedStoryIds.includes(s.id));
    if (linked.some(s => s.block_reason && s.block_reason.includes('Observación PO') && s.status !== 'done')) {
      return 'needs_work';
    }
    const dec = decisions.find(d =>
      d.category === 'po_feedback' &&
      d.story_id &&
      deliv.linkedStoryIds.includes(d.story_id) &&
      linked.some(s => s.id === d.story_id && s.status !== 'done')
    );
    if (dec) {
      return 'needs_work';
    }
    // If all linked stories are done in DB, treat as approved
    if (linked.length > 0 && linked.every(s => s.status === 'done')) {
      return 'approved';
    }
    return 'pending';
  }

  // OAI-S1536: retrabajo de las historias vinculadas a un entregable
  function deliverableRework(deliv: ProductDeliverable) {
    const items = deliv.linkedStoryIds.map(id => rework.byStory[id]).filter(Boolean);
    const inCorrection = items.filter(r => r.state === 'in_correction');
    const attended = items.filter(r => r.state === 'attended');
    return { items, inCorrection, attended, readyToRetest: items.length > 0 && inCorrection.length === 0 };
  }

  function getDeliverableActiveObservation(deliv: ProductDeliverable): { text: string; time?: string; decisionId?: string } | null {
    if (getDeliverableStatus(deliv) === 'approved') {
      return null;
    }
    if (deliverableNotes[deliv.id]) {
      return { text: deliverableNotes[deliv.id] };
    }
    const linked = sprintStories.filter(s => deliv.linkedStoryIds.includes(s.id) && s.status !== 'done');
    const storyWithObs = linked.find(s => s.block_reason && s.block_reason.includes('Observación PO'));
    if (storyWithObs?.block_reason) {
      const text = storyWithObs.block_reason.replace(/^\[Observación PO[^\]]*\]:\s*/, '');
      return { text };
    }
    const dec = decisions.find(d =>
      d.category === 'po_feedback' &&
      d.story_id &&
      deliv.linkedStoryIds.includes(d.story_id) &&
      linked.some(s => s.id === d.story_id && s.status !== 'done')
    );
    if (dec) {
      const match = dec.context.match(/reportó:\s*"([^"]+)"/);
      const text = match ? match[1] : dec.context;
      return { text, time: dec.created_at, decisionId: dec.id };
    }
    return null;
  }

  async function handleApproveDeliverable(deliv: ProductDeliverable) {
    deliverableStatuses[deliv.id] = 'approved';
    delete deliverableNotes[deliv.id];

    // Mark all linked stories as done in backend and clear block_reason
    for (const sId of deliv.linkedStoryIds) {
      if (onStatusChange) {
        onStatusChange(sId, 'done');
      }
      const targetStory = sprintStories.find(s => s.id === sId);
      try {
        await fetch(`/api/stories/${sId}/status`, {
          method: 'PATCH',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ status: 'done' }),
        });
        if (targetStory) {
          await fetch(`/api/stories/${sId}`, {
            method: 'PUT',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              title: targetStory.title,
              description: targetStory.description || null,
              story_points: targetStory.story_points,
              estimated_tokens: targetStory.estimated_tokens || 0,
              tags: targetStory.tags || null,
              assigned_agent_id: targetStory.assigned_agent_id || null,
              epic_id: targetStory.epic_id || null,
              is_blocked: false,
              // '' (no null): el backend conserva el valor anterior cuando recibe null
              block_reason: '',
            }),
          });
        }
      } catch (e) {
        console.warn(`Error approving story ${sId}:`, e);
      }
    }
    // Update local list
    fetchedStories = fetchedStories.map(s =>
      deliv.linkedStoryIds.includes(s.id) ? { ...s, status: 'done', block_reason: undefined } : s
    );
  }

  function openObservationModal(delivId: string) {
    activeObservingDeliverableId = delivId;
    poObservationText = deliverableNotes[delivId] || '';
    poObservationCause = '';
    observationSuccessMsg = null;
    loadCauses().then(c => (reworkCauses = c));
  }

  function closeObservationModal() {
    activeObservingDeliverableId = null;
    observationSuccessMsg = null;
  }

  async function submitDeliverableObservation() {
    if (!activeObservingDeliverableId || !poObservationText.trim()) return;
    isSubmittingObservation = true;
    const deliv = productDeliverables.find(d => d.id === activeObservingDeliverableId);

    try {
      deliverableStatuses[activeObservingDeliverableId] = 'needs_work';
      deliverableNotes[activeObservingDeliverableId] = poObservationText.trim();

      // 1. Reopen linked stories back to ready (respecting WIP=1 per agent) with PO block reason
      if (deliv) {
        for (const sId of deliv.linkedStoryIds) {
          const targetStory = sprintStories.find(s => s.id === sId);
          try {
            // Evidencia para la retrospectiva: rechazo del PO con su causa
            await fetch(`/api/stories/${sId}/rework`, {
              method: 'POST',
              headers: { 'Content-Type': 'application/json' },
              body: JSON.stringify({ cause: poObservationCause || null, reason: poObservationText.trim() }),
            });
            // Update status to ready (not in_progress, to avoid WIP saturation)
            await fetch(`/api/stories/${sId}/status`, {
              method: 'PATCH',
              headers: { 'Content-Type': 'application/json' },
              body: JSON.stringify({ status: 'ready' }),
            });
            // Update block_reason via PUT details
            if (targetStory) {
              await fetch(`/api/stories/${sId}`, {
                method: 'PUT',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({
                  title: targetStory.title,
                  description: targetStory.description || null,
                  story_points: targetStory.story_points,
                  estimated_tokens: targetStory.estimated_tokens || 0,
                  tags: targetStory.tags || null,
                  assigned_agent_id: targetStory.assigned_agent_id || null,
                  epic_id: targetStory.epic_id || null,
                  is_blocked: false,
                  block_reason: `[Observación PO]: ${poObservationText.trim()}`,
                }),
              });
            }
            if (onStatusChange) {
              onStatusChange(sId, 'ready');
            }
          } catch (e) {
            console.warn(`Error reopening story ${sId}:`, e);
          }
        }
        fetchedStories = fetchedStories.map(s =>
          deliv.linkedStoryIds.includes(s.id)
            ? { ...s, status: 'ready', block_reason: `[Observación PO]: ${poObservationText.trim()}` }
            : s
        );
      }

      // 2. Generate Failing Oracle in project repository (Lauren Tan Mechanical Feedback Loop)
      try {
        if (deliv && deliv.linkedStoryIds.length > 0) {
          const firstStoryId = deliv.linkedStoryIds[0];
          await fetch(`/api/projects/${projectId}/po-observation-oracle`, {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              story_id: firstStoryId,
              deliverable_title: deliv.title || 'Incremento',
              observation_text: poObservationText.trim(),
            }),
          });
        }
      } catch (e) {
        console.warn('Error generating failing oracle:', e);
      }

      // 3. Record decision / audit trace for Scrum Master & Developers
      try {
        await fetch(`/api/projects/${projectId}/decisions`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            title: `Observación de PO: ${deliv?.title || 'Incremento'}`,
            story_id: deliv?.linkedStoryIds?.[0] || null,
            context: `El Product Owner evaluó el incremento en su celular y reportó: "${poObservationText.trim()}". Oráculo de prueba en rojo generado físicamente en el repositorio.`,
            decision: `Ajuste In-Sprint enrutado al equipo técnico. Historias [${deliv?.linkedStoryIds.join(', ')}] devueltas a 'in_progress'.`,
            category: 'po_feedback'
          }),
        });
      } catch (e) {
        console.warn('Error recording decision:', e);
      }

      observationSuccessMsg = '¡Observación registrada! El Oráculo de prueba en rojo (Failing Oracle) fue generado en el repositorio y las historias técnicas regresaron a construcción.';
      setTimeout(() => {
        closeObservationModal();
      }, 2000);
    } catch (err) {
      console.error('Error submitting deliverable observation:', err);
    } finally {
      isSubmittingObservation = false;
    }
  }

  async function handleCompleteSprint() {
    if (!activeSprint?.id) return;
    isClosingSprint = true;
    try {
      const res = await fetch(`/api/sprints/${activeSprint.id}/close`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
      });
      if (res.ok) {
        sprintClosedSuccess = true;
        setTimeout(() => {
          onNavigate('board');
        }, 1500);
      } else {
        const errJson = await res.json().catch(() => ({}));
        alert(errJson.message || 'El Scrum Master bloqueó el cierre: existen historias o subtareas de integración pendientes en el sprint.');
      }
    } catch (e) {
      console.error('Error completing sprint:', e);
    } finally {
      isClosingSprint = false;
    }
  }

  let allDeliverablesApproved = $derived(
    productDeliverables.length > 0 &&
    productDeliverables.every(d => getDeliverableStatus(d) === 'approved')
  );

  onMount(() => {
    loadAllSprints();
    loadReadinessData();
    loadSprintStories();
  });
</script>

<div class="flex-1 flex flex-col min-h-0 select-none overflow-y-auto pr-1 space-y-4">
  
  <!-- Header: Ceremonia de Entrega (PO Perspective) -->
  <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)] flex-wrap gap-3">
    <div>
      <div class="flex items-center gap-2 flex-wrap">
        <CheckSquare size={20} class="text-[var(--accent-cyan)]" />
        <h2 class="text-base font-bold text-[var(--text-primary)]">
          Paso 6: Sprint Review (Ceremonia de Entrega de Producto)
        </h2>
        {#if allProjectSprints.length > 0}
          <div class="flex items-center gap-1.5 ml-1">
            <span class="text-[11px] font-semibold text-[var(--text-muted)]">Sprint a revisar:</span>
            <select
              bind:value={selectedSprintId}
              class="text-xs font-bold font-mono px-2.5 py-1 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-[var(--accent-cyan)] focus:border-cyan-400 outline-none cursor-pointer shadow-xs"
            >
              {#each allProjectSprints as s}
                <option value={s.id}>
                  {s.name} ({s.status === 'active' ? '⚡ Activo' : 'Completado ✓'})
                </option>
              {/each}
            </select>
          </div>
        {:else if activeSprint?.name}
          <span class="text-xs font-mono font-bold text-cyan-400 bg-cyan-500/10 border border-cyan-500/30 px-2.5 py-0.5 rounded-full">
            {activeSprint.name}
          </span>
        {/if}
      </div>
      <p class="text-xs text-[var(--text-muted)] mt-0.5">
        Evalúa únicamente las <strong>Capacidades de Producto</strong> en tu celular. El desglose técnico vive en el taller de ingeniería (Paso 5).
      </p>
    </div>

    <div class="flex items-center gap-2">
      {#if allDeliverablesApproved}
        <button
          use:requires={'product_owner'} onclick={handleCompleteSprint}
          disabled={isClosingSprint}
          class="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-black font-bold text-xs transition-all cursor-pointer shadow-md disabled:opacity-50"
        >
          <Award size={14} class={isClosingSprint ? 'animate-spin' : ''} />
          <span>{isClosingSprint ? 'Cerrando Sprint...' : sprintClosedSuccess ? '¡Sprint Cerrado!' : `🏆 Concluir y Cerrar ${activeSprint?.name || 'Sprint'}`}</span>
        </button>
      {/if}

      <button
        onclick={() => { loadReadinessData(); loadSprintStories(); }}
        disabled={isLoading}
        class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg btn-primary font-semibold text-xs transition-all cursor-pointer disabled:opacity-50"
      >
        <RefreshCw size={13} class={isLoading ? 'animate-spin' : ''} />
        <span>{isLoading ? 'Actualizando...' : 'Recargar'}</span>
      </button>
    </div>
  </div>

  <!-- SPRINT REVIEW OVERVIEW BANNER -->
  <div class="p-3.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] flex items-center justify-between gap-3 text-xs shadow-xs flex-wrap">
    <div class="flex items-center gap-3">
      <div class="p-2 rounded-lg bg-cyan-500/15 text-cyan-400">
        <Smartphone size={20} />
      </div>
      <div>
        <div class="font-bold text-sm text-[var(--text-primary)] flex items-center gap-2">
          <span>Incremento de Producto a Evaluar por {owner.name} (PO)</span>
          <span class="text-[10px] font-mono px-2 py-0.5 rounded bg-[var(--bg-subtle)] text-[var(--text-muted)] border border-[var(--border-subtle)]">
            {productDeliverables.filter(d => getDeliverableStatus(d) === 'approved').length} de {productDeliverables.length} aprobadas
          </span>
        </div>
        <div class="text-[11px] text-[var(--text-muted)] mt-0.5">
          Tú solo pruebas la experiencia en tu iPhone. Si algo no responde, dejas tu comentario y los agentes de ingeniería reciben la corrección en el Sprint Board.
        </div>
      </div>
    </div>

    {#if allDeliverablesApproved}
      <span class="px-3 py-1 rounded-full text-xs font-bold text-emerald-400 bg-emerald-500/15 border border-emerald-500/30 flex items-center gap-1">
        <CheckCircle2 size={13} />
        <span>Incremento 100% Validado por PO</span>
      </span>
    {:else}
      <span class="px-3 py-1 rounded-full text-xs font-bold text-cyan-400 bg-cyan-500/15 border border-cyan-500/30 flex items-center gap-1 animate-pulse">
        <Clock size={13} />
        <span>Esperando tu evaluación en celular</span>
      </span>
    {/if}
  </div>

  <!-- LAS 3 CAPACIDADES DE PRODUCTO (VISTA PRINCIPAL DEL PO) -->
  <div class="space-y-3.5">
    {#each productDeliverables as deliv}
      {@const status = getDeliverableStatus(deliv)}
      {@const activeObs = getDeliverableActiveObservation(deliv)}

      <div class="p-4 rounded-xl border transition-all space-y-3 {
        status === 'approved'
          ? 'border-emerald-500/60 bg-emerald-950/20 ring-1 ring-emerald-500/40 shadow-[0_0_15px_rgba(16,185,129,0.12)]'
          : status === 'needs_work'
            ? 'border-amber-500/40 bg-amber-500/5 shadow-sm'
            : 'border-[var(--border-subtle)] bg-[var(--bg-card)]'
      }">
        
        <!-- Header of the Deliverable Card -->
        <div class="flex items-start justify-between gap-3 flex-wrap">
          <div class="flex items-start gap-3 min-w-0 flex-1">
            <div class="w-9 h-9 rounded-xl flex items-center justify-center font-bold text-base shrink-0 {
              status === 'approved'
                ? 'bg-emerald-500/20 text-emerald-400 border border-emerald-500/30'
                : status === 'needs_work'
                  ? 'bg-amber-500/20 text-amber-400 border border-amber-500/30'
                  : 'bg-cyan-500/20 text-cyan-400 border border-cyan-500/30'
            }">
              {#if status === 'approved'}
                <CheckCircle2 size={18} />
              {:else if deliv.iconType === 'voice'}
                <Volume2 size={18} />
              {:else if deliv.iconType === 'bargein'}
                <SquareSlash size={18} />
              {:else}
                <BrainCircuit size={18} />
              {/if}
            </div>

            <div class="space-y-1 min-w-0 flex-1">
              <div class="flex items-center gap-2 flex-wrap">
                <span class="text-xs font-bold text-[var(--card-id-color)] bg-[var(--accent-cyan-bg)] px-2 py-0.5 rounded border border-[var(--border-subtle)]">
                  Capacidad #{deliv.number}
                </span>

                <span class="text-[10px] font-bold px-2 py-0.5 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-subtle)] text-[var(--text-secondary)]">
                  {deliv.tag}
                </span>

                <!-- Status badge -->
                <span class="text-[10px] font-bold px-2.5 py-0.5 rounded-full border {
                  status === 'approved'
                    ? 'bg-emerald-500/15 text-emerald-400 border-emerald-500/30'
                    : status === 'needs_work'
                      ? 'bg-amber-500/20 text-amber-400 border-amber-500/40 animate-pulse'
                      : 'bg-cyan-500/15 text-cyan-400 border-cyan-500/30'
                }">
                  {status === 'approved'
                    ? '✓ Validado por el PO'
                    : status === 'needs_work' && deliverableRework(deliv).readyToRetest
                    ? '✅ Corrección lista para probar'
                    : status === 'needs_work'
                    ? '🛠️ Observación en corrección'
                    : 'Pendiente de tu prueba'}
                </span>
              </div>

              <h3 class="text-sm font-bold text-[var(--text-primary)] pt-0.5">
                {deliv.title}
              </h3>

              <p class="text-xs text-[var(--text-muted)] leading-relaxed">
                {deliv.whatToEvaluate}
              </p>

              {#if status !== 'approved' && deliverableRework(deliv).items.length > 0}
                {@const rw = deliverableRework(deliv)}
                <div class="mt-2 p-2.5 rounded-lg border text-[11px] space-y-1.5 {rw.readyToRetest
                  ? 'bg-emerald-500/10 border-emerald-500/30'
                  : 'bg-amber-500/10 border-amber-500/30'}">
                  <div class="font-bold {rw.readyToRetest ? 'text-emerald-300' : 'text-amber-300'}">
                    {#if rw.readyToRetest}
                      ✅ Corrección lista para probar: los agentes atendieron tu observación
                    {:else}
                      🛠️ En corrección: {rw.inCorrection.length} de {rw.items.length} {rw.items.length === 1 ? 'historia' : 'historias'} todavía en curso
                    {/if}
                  </div>
                  {#each rw.attended as a (a.story_id)}
                    {@const st = sprintStories.find(x => x.id === a.story_id)}
                    <div class="text-[var(--text-secondary)]">
                      <span class="font-semibold text-[var(--text-primary)]">{st?.title ?? a.story_id}:</span>
                      {a.remediation ? a.remediation.summary.slice(0, 220) : 'corrección entregada'}{a.remediation && a.remediation.summary.length > 220 ? '…' : ''}
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          </div>

          <!-- PO Action Buttons -->
          <div class="flex items-center gap-2 shrink-0 flex-wrap">
            <button
              onclick={() => openObservationModal(deliv.id)}
              class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg border text-xs font-bold transition-all cursor-pointer shadow-xs {
                status === 'needs_work'
                  ? 'bg-amber-500/20 text-amber-300 border-amber-500/40 hover:bg-amber-500/30'
                  : 'bg-rose-500/10 hover:bg-rose-500/20 border-rose-500/30 text-rose-400'
              }"
              title="Si al probar en tu celular algo no funciona, deja tu comentario aquí"
            >
              <MessageSquare size={13} />
              <span>{status === 'needs_work' ? 'Modificar Observación' : '💬 Dejar Observación'}</span>
            </button>

            {#if status === 'needs_work'}
              <button
                onclick={() => handleApproveDeliverable(deliv)}
                class="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg font-bold text-xs cursor-pointer shadow-xs transition-all bg-emerald-500 hover:bg-emerald-400 text-black border border-emerald-400"
                title="Aprobar adecuación en mi celular"
              >
                <CheckCircle2 size={13} />
                <span>Aprobar Adecuación ✓</span>
              </button>
            {:else if status === 'approved'}
              <div
                class="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg font-bold text-xs bg-emerald-500/20 text-emerald-400 border border-emerald-500/40 cursor-default"
                title="Validado y aprobado por el Product Owner"
              >
                <CheckCircle2 size={13} />
                <span>✓ Validado por PO</span>
              </div>
            {:else}
              <button
                onclick={() => handleApproveDeliverable(deliv)}
                class="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg font-bold text-xs cursor-pointer shadow-xs transition-all bg-zinc-800 hover:bg-zinc-700 text-zinc-200 border border-zinc-600"
                title="Probar y validar en mi iPhone físico"
              >
                <CheckCircle2 size={13} />
                <span>Validar en mi Celular</span>
              </button>
            {/if}
          </div>
        </div>

        <!-- How to test in my iPhone (Clear PO instructions) -->
        <div class="p-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/70 space-y-2 text-xs">
          <div class="flex items-start gap-2 text-[var(--text-secondary)]">
            <Smartphone size={14} class="text-cyan-400 shrink-0 mt-0.5" />
            <div>
              <strong class="text-[var(--text-primary)]">Cómo probarlo en tu celular:</strong>
              <span class="pl-1">{deliv.testInstruction}</span>
            </div>
          </div>

          <div class="flex items-start gap-2 text-[var(--text-secondary)]">
            <CheckCircle2 size={14} class="text-emerald-400 shrink-0 mt-0.5" />
            <div>
              <strong class="text-[var(--text-primary)]">Resultado esperado:</strong>
              <span class="pl-1">{deliv.expectedOutcome}</span>
            </div>
          </div>

          {#if activeObs}
            <div class="p-3 rounded-xl bg-amber-500/15 border border-amber-500/40 text-amber-300 text-xs space-y-1.5 shadow-sm">
              <div class="flex items-center justify-between gap-2 flex-wrap">
                <div class="flex items-center gap-2 font-bold text-amber-300">
                  <AlertTriangle size={15} class="shrink-0 text-amber-400" />
                  <span class="uppercase tracking-wider text-[11px]">Ticket de Observación Activo del PO (En Atención)</span>
                  {#if activeObs.decisionId}
                    <span class="font-mono text-[10px] px-1.5 py-0.2 rounded bg-amber-500/25 text-amber-200 border border-amber-500/40">
                      {activeObs.decisionId}
                    </span>
                  {/if}
                </div>
                {#if activeObs.time}
                  <span class="text-[10px] text-zinc-400 font-mono">{formatLocalTime(activeObs.time)}</span>
                {/if}
              </div>

              <div class="text-[12px] font-semibold text-white pl-5 leading-relaxed bg-black/30 p-2.5 rounded-lg border border-amber-500/20">
                "{activeObs.text}"
              </div>

              <div class="text-[10px] text-[var(--text-muted)] pl-5 flex items-center gap-2">
                <span class="w-1.5 h-1.5 rounded-full bg-amber-400 animate-ping"></span>
                <span>Reabierto en el Tablero de Construcción (Paso 5) para que los agentes resuelvan el enlace.</span>
              </div>

              <!-- Quick action bar to Approve fix or Reiterate observation -->
              <div class="pt-2 mt-1 flex items-center justify-between gap-2 flex-wrap border-t border-amber-500/25">
                <span class="text-[11px] text-amber-200/90 font-medium">¿El equipo ya corrigió esto en tu celular?</span>
                <div class="flex items-center gap-2">
                  <button
                    type="button"
                    onclick={() => openObservationModal(deliv.id)}
                    class="px-2.5 py-1 rounded-md bg-amber-500/20 hover:bg-amber-500/30 border border-amber-500/40 text-amber-300 text-xs font-semibold cursor-pointer transition-colors"
                  >
                    ✏️ Ajustar / Reiterar
                  </button>
                  <button
                    type="button"
                    onclick={() => handleApproveDeliverable(deliv)}
                    class="px-3 py-1 rounded-md bg-emerald-500 hover:bg-emerald-400 text-black text-xs font-bold cursor-pointer shadow-xs flex items-center gap-1 transition-colors"
                  >
                    <CheckCircle2 size={12} />
                    <span>Aprobar Adecuación ✓</span>
                  </button>
                </div>
              </div>
            </div>
          {/if}

          <!-- INLINE OBSERVATION DRAWER DIRECTLY INSIDE THE CARD -->
          {#if activeObservingDeliverableId === deliv.id}
            <div class="p-3.5 rounded-xl border border-amber-500/50 bg-[var(--bg-card)] shadow-lg space-y-3 mt-2">
              <div class="flex items-center justify-between">
                <div class="flex items-center gap-2">
                  <MessageSquare size={15} class="text-amber-400" />
                  <h4 class="text-xs font-bold text-[var(--text-primary)]">
                    Reportar Observación de PO sobre: {deliv.title}
                  </h4>
                </div>
                <button
                  type="button"
                  onclick={closeObservationModal}
                  class="p-1 text-[var(--text-muted)] hover:text-[var(--text-primary)] rounded cursor-pointer"
                >
                  <XCircle size={15} />
                </button>
              </div>

              <!-- Scrum Master Context -->
              <div class="p-2.5 rounded-lg bg-indigo-500/10 border border-indigo-500/25 space-y-1 text-xs">
                <div class="flex items-center gap-1.5 font-bold text-indigo-300 text-[11px]">
                  <Bot size={13} class="text-indigo-400" />
                  <span>Gobernanza Scrum Master: Enrutamiento de Corrección In-Sprint</span>
                </div>
                <p class="text-[10px] text-[var(--text-secondary)] leading-relaxed">
                  Tu observación se enviará de inmediato al Scrum Master. Las historias técnicas asociadas ({deliv.linkedStoryIds.join(', ')}) regresarán a <code>In Progress</code> en el Tablero de Construcción (Paso 5) para que los agentes resuelvan el problema sin que tú tengas que tocar código.
                </p>
              </div>

              <div>
                <label for="po-obs-{deliv.id}" class="block text-xs font-bold text-[var(--text-primary)] mb-1">
                  ¿Qué viste al probar en tu teléfono? (Lenguaje de usuario libre):
                </label>
                <textarea
                  id="po-obs-{deliv.id}"
                  bind:value={poObservationText}
                  rows="3"
                  placeholder="Ej.: Abrí la app con el backend corriendo y el botón de guardar no responde."
                  class="w-full text-xs p-2.5 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-subtle)] focus:border-amber-400 text-[var(--text-primary)] outline-none resize-y"
                ></textarea>
              </div>

              <div>
                <label for="po-cause-{deliv.id}" class="block text-xs font-bold text-[var(--text-primary)] mb-1">
                  ¿A qué se debe, sobre todo?
                </label>
                <select
                  id="po-cause-{deliv.id}"
                  bind:value={poObservationCause}
                  class="w-full text-xs p-2 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-subtle)] focus:border-amber-400 text-[var(--text-primary)] outline-none cursor-pointer"
                >
                  <option value="">No lo sé (sin clasificar)</option>
                  {#each reworkCauses as c (c.key)}
                    <option value={c.key}>{c.label}</option>
                  {/each}
                </select>
                <p class="text-[10px] text-[var(--text-muted)] mt-1">Se usa en la retrospectiva para ver de dónde viene el retrabajo.</p>
              </div>

              {#if observationSuccessMsg}
                <div class="p-2.5 rounded-lg bg-emerald-500/15 border border-emerald-500/30 text-emerald-400 text-xs flex items-center gap-2">
                  <CheckCircle2 size={14} class="shrink-0" />
                  <span>{observationSuccessMsg}</span>
                </div>
              {/if}

              <div class="flex items-center justify-end gap-2 pt-1">
                <button
                  type="button"
                  onclick={closeObservationModal}
                  class="px-3 py-1.5 rounded-lg text-xs font-semibold text-[var(--text-secondary)] hover:text-[var(--text-primary)] border border-[var(--border-subtle)] cursor-pointer"
                >
                  Cancelar
                </button>

                <button
                  type="button"
                  onclick={submitDeliverableObservation}
                  disabled={isSubmittingObservation || poObservationText.trim().length < 4}
                  class="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-amber-500 hover:bg-amber-400 text-black font-bold text-xs cursor-pointer shadow-xs disabled:opacity-50 disabled:cursor-not-allowed"
                >
                  <Send size={12} class={isSubmittingObservation ? 'animate-spin' : ''} />
                  <span>{isSubmittingObservation ? 'Enviando a Agentes...' : 'Enviar Observación al Equipo'}</span>
                </button>
              </div>
            </div>
          {/if}

          <!-- Micro indicator of underlying engineering tasks -->
          <div class="pt-1 flex items-center justify-between text-[10px] text-[var(--text-muted)] border-t border-[var(--border-subtle)]/60">
            <span class="flex items-center gap-1">
              <Layers size={11} class="text-[var(--accent-cyan)]" />
              <span>Mapea internamente a {deliv.technicalTitles.length} historias de ingeniería en el Sprint Board</span>
            </span>
            <span class="font-mono text-zinc-500 truncate max-w-[280px]">
              {deliv.technicalTitles.join(' • ')}
            </span>
          </div>
        </div>

      </div>
    {/each}
  </div>



  <!-- OPTIONAL ACCORDION: DESGLOSE TÉCNICO DE INGENIERÍA -->
  <div class="pt-2 border-t border-[var(--border-subtle)]">
    <button
      type="button"
      onclick={() => (showTechnicalAccordion = !showTechnicalAccordion)}
      class="w-full flex items-center justify-between text-xs font-bold text-[var(--text-muted)] hover:text-[var(--text-primary)] p-2 rounded-lg bg-[var(--bg-subtle)]/40 border border-[var(--border-subtle)] cursor-pointer transition-colors"
    >
      <span class="flex items-center gap-2">
        <Terminal size={13} class="text-[var(--accent-cyan)]" />
        <span>Desglose de Historias Técnicas en el Taller de Ingeniería ({sprintStories.length})</span>
      </span>
      <div class="flex items-center gap-1 text-[11px] font-mono">
        <span>{showTechnicalAccordion ? 'Ocultar' : 'Ver micro-historias'}</span>
        {#if showTechnicalAccordion}
          <ChevronUp size={14} />
        {:else}
          <ChevronDown size={14} />
        {/if}
      </div>
    </button>

    {#if showTechnicalAccordion}
      <div class="mt-2.5 space-y-2">
        {#each sprintStories as story}
          <div class="p-2.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-card)] text-xs flex items-center justify-between gap-2 flex-wrap">
            <div class="flex items-center gap-2 min-w-0">
              <span class="font-mono font-bold text-[10px] text-[var(--card-id-color)] bg-[var(--accent-cyan-bg)] px-1.5 py-0.5 rounded border border-[var(--border-subtle)]">
                {story.id}
              </span>
              <span class="font-semibold text-[var(--text-primary)] truncate max-w-[340px]">
                {story.title}
              </span>
            </div>
            <div class="flex items-center gap-2">
              <span class="text-[10px] font-mono text-[var(--text-muted)]">{story.story_points} SP</span>
              <span class="text-[10px] font-bold px-2 py-0.5 rounded-full border {
                story.status === 'done'
                  ? 'bg-emerald-500/15 text-emerald-400 border-emerald-500/30'
                  : story.status === 'in_progress'
                    ? 'bg-amber-500/15 text-amber-400 border-amber-500/30'
                    : 'bg-cyan-500/15 text-cyan-400 border-cyan-500/30'
              }">
                {story.status}
              </span>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>

</div>
