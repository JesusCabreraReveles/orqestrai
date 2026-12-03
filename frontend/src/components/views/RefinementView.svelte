<script lang="ts">
  import { requires } from '../../auth.svelte';
  import { subscribe } from '../../events';
  import { owner, ownerMentionKeys } from '../../owner.svelte';
  import type {
    Agent,
    RefinementSession,
    RefinementParticipant,
    RefinementMessage,
    RefinementStoryDraft,
    RefinementSessionDetail,
    RefinementRoundResult
  } from '../../types';
  import {
    MessagesSquare,
    Play,
    Plus,
    Send,
    Bot,
    User,
    Shield,
    DollarSign,
    CheckCircle2,
    XCircle,
    AlertTriangle,
    RefreshCw,
    Layers,
    FileText,
    Sparkles,
    Check,
    Pause,
    Award,
    Hash,
    Zap,
    RotateCcw,
    Clock,
    AtSign,
    Users,
    Trash2,
    CheckCheck,
    PanelLeftClose,
    PanelLeftOpen,
    ChevronRight
  } from 'lucide-svelte';

  interface Props {
    projectId: string;
    agents: Agent[];
    onStoryApproved?: () => void;
  }

  let { projectId = 'proj-orqestrai', agents = [], onStoryApproved }: Props = $props();

  // State
  let sessions = $state<RefinementSession[]>([]);
  let currentSession = $state<RefinementSession | null>(null);
  let participants = $state<RefinementParticipant[]>([]);
  let messages = $state<RefinementMessage[]>([]);
  let drafts = $state<RefinementStoryDraft[]>([]);
  let isLoading = $state(false);
  let isExecutingRound = $state(false);
  let deliberationMode = $state<'quick' | 'deep'>('quick');
  let chatInput = $state('');
  let isMentionMenuOpen = $state(false);
  let mentionQuery = $state('');
  let mentionIndex = $state(0);
  let chatInputElement = $state<HTMLTextAreaElement | null>(null);
  let chatMessagesContainer = $state<HTMLDivElement | null>(null);

  // Modals & Panels
  let isNewSessionModalOpen = $state(false);
  let isAddParticipantModalOpen = $state(false);
  let isNewDraftModalOpen = $state(false);
  let newDraftTitle = $state('');
  let newDraftDescription = $state('');
  let newDraftAcceptanceCriteria = $state('');
  let newDraftStoryPoints = $state(5);
  let isSubmittingDraft = $state(false);
  let newSessionTitle = $state('');
  let newSessionGoal = $state('');
  let newSessionBudget = $state(0.50);
  let newSessionMaxTurns = $state(3);
  let selectedParticipantAgentId = $state('');
  let selectedParticipantRole = $state('Specialist');

  // UI Feedback
  let feedbackMessage = $state<string | null>(null);
  let feedbackType = $state<'success' | 'warning' | 'error'>('success');

  // OAI-S1527: Collapsible Mesa Panel
  let isMesaCollapsed = $state(false);

  // OAI-S1526: PO Dependency Detection & 1-Click Story Creation
  let isCreatingPOStory = $state(false);

  function detectPODependency(content: string): { hasDep: boolean; reason?: string } {
    if (!content) return { hasDep: false };
    const lower = content.toLowerCase();
    const patterns = [
      { trigger: 'pendiente del po', reason: 'Decisión o entrega pendiente del Product Owner' },
      { trigger: 'decisiones pendientes tuyas', reason: 'Decisiones pendientes del Product Owner para desbloquear historias' },
      { trigger: 'tu decisión', reason: 'Decisión requerida del Product Owner (merges / alcance)' },
      { trigger: 'tu decision', reason: 'Decisión requerida del Product Owner (merges / alcance)' },
      { trigger: 'si el po no decide', reason: 'Riesgo de bloqueo si el PO no decide previamente' },
      { trigger: 'necesito la decisión', reason: 'Decisión del PO requerida antes del PR' },
      { trigger: 'depende del po', reason: 'Dependencia directa del Product Owner' },
      { trigger: 'bloqueado por el po', reason: 'Bloqueo pendiente de acción del PO' },
      { trigger: 'necesitamos que el po', reason: 'Acción requerida del Product Owner' },
      { trigger: 'esperando al po', reason: 'Esperando definición o credenciales del PO' },
      { trigger: 'esperando definicion del po', reason: 'Definición de negocio requerida del PO' },
      { trigger: 'esperando al product owner', reason: 'Acción requerida del Product Owner' },
      { trigger: 'cuenta de desarrollador', reason: 'Gestión de cuenta de desarrollador externa requerida' },
      { trigger: 'credenciales de produccion', reason: 'Suministro de credenciales / acceso requerido' },
      { trigger: 'tarea de po', reason: 'Tarea de gestión del Product Owner sugerida' },
      { trigger: 'tarjeta de po', reason: 'Creación de tarjeta del PO recomendada' },
      { trigger: 'tarjeta para el po', reason: 'Creación de tarjeta para el PO recomendada' },
      { trigger: 'tarea para el po', reason: 'Tarea requerida para el Product Owner' },
    ];

    for (const p of patterns) {
      if (lower.includes(p.trigger)) {
        return { hasDep: true, reason: p.reason };
      }
    }
    return { hasDep: false };
  }

  async function createPOStoryFromDep(msg: RefinementMessage, reason: string) {
    if (isCreatingPOStory) return;
    isCreatingPOStory = true;
    try {
      const res = await fetch('/api/stories', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          project_id: projectId,
          title: `[PO Action] ${reason}`,
          description: `Acción requerida por el Product Owner derivada de la deliberación en Refinement Studio:\n\nContexto: "${msg.content.slice(0, 250)}..."`,
          story_points: 1,
          estimated_tokens: 50000,
          assigned_agent_id: owner.id,
          tags: 'po-dependency,human',
          status: 'ready'
        })
      });
      if (res.ok) {
        showFeedback('¡Tarjeta de acción del PO creada exitosamente en el Backlog!', 'success');
        if (onStoryApproved) onStoryApproved();
      } else {
        showFeedback('No se pudo crear la tarjeta del PO', 'error');
      }
    } catch (e) {
      console.error('Error creating PO story:', e);
      showFeedback('Error de comunicación con el servidor', 'error');
    } finally {
      isCreatingPOStory = false;
    }
  }

  // Calculations
  let budgetPercentage = $derived.by(() => {
    if (!currentSession || currentSession.cost_budget_usd <= 0) return 0;
    return Math.min(100, Math.round((currentSession.consumed_cost_usd / currentSession.cost_budget_usd) * 100));
  });

  let isBudgetExceeded = $derived.by(() => {
    if (!currentSession) return false;
    return currentSession.consumed_cost_usd >= currentSession.cost_budget_usd;
  });

  // OAI-S1525: Semantic Consensus State Widget
  let consensusState = $derived.by(() => {
    if (!currentSession) {
      return { label: 'Sin Sesión', color: 'zinc', badgeClass: 'bg-zinc-500/10 text-zinc-400 border-zinc-500/30' };
    }
    if (currentSession.status === 'completed') {
      return { label: 'Consenso Aplicado', color: 'emerald', badgeClass: 'bg-emerald-500/10 text-emerald-400 border-emerald-500/30' };
    }
    const approvedDrafts = drafts.filter(d => d.status === 'approved').length;
    const pendingDrafts = drafts.filter(d => d.status === 'draft').length;

    // Check last messages for PO prompt or open disputes
    const lastMsgs = messages.slice(-3);
    const hasDiscrepancy = lastMsgs.some(m => {
      const c = (m.content || '').toLowerCase();
      return c.includes('discrepan') || c.includes('disiento') || c.includes('objeción') || c.includes('inconsistencia');
    });

    if (hasDiscrepancy) {
      return { label: 'Discrepancia Técnica', color: 'rose', badgeClass: 'bg-rose-500/15 text-rose-400 border-rose-500/40' };
    }

    if (pendingDrafts > 0) {
      const asksPO = lastMsgs.some(m => {
        const c = (m.content || '').toLowerCase();
        return c.includes('aprob') || c.includes('po') || c.includes('criterios') || c.includes('visto bueno');
      });
      if (asksPO || pendingDrafts >= 2) {
        return { label: 'Esperando Aprobación PO', color: 'amber', badgeClass: 'bg-amber-500/15 text-amber-300 border-amber-500/40 animate-pulse' };
      }
      return { label: 'Borradores Listos', color: 'emerald', badgeClass: 'bg-emerald-500/15 text-emerald-300 border-emerald-500/40' };
    }

    if (approvedDrafts > 0) {
      return { label: 'Consenso Aprobado', color: 'emerald', badgeClass: 'bg-emerald-500/15 text-emerald-400 border-emerald-500/30' };
    }

    if (isExecutingRound) {
      return { label: 'En Deliberación Activa', color: 'indigo', badgeClass: 'bg-indigo-500/15 text-indigo-300 border-indigo-500/40' };
    }

    return { label: 'Mesa en Debate', color: 'cyan', badgeClass: 'bg-cyan-500/10 text-cyan-300 border-cyan-500/30' };
  });

  let mentionableList = $derived.by(() => {
    const list = [
      { id: owner.id, name: `${owner.name} (Product Owner)`, role: 'Product Owner' },
    ];

    for (const a of agents) {
      if (!list.some(item => item.id === a.id)) {
        list.push({ id: a.id, name: a.name, role: a.role });
      }
    }

    if (!mentionQuery) return list;
    const q = mentionQuery.toLowerCase();
    return list.filter(m => m.id.toLowerCase().includes(q) || m.name.toLowerCase().includes(q) || m.role.toLowerCase().includes(q));
  });

  // OAI-S1404: si el usuario está leyendo mensajes anteriores no se le mueve el scroll;
  // se muestra un aviso de mensajes nuevos.
  let unseenCount = $state(0);
  function isNearBottom(): boolean {
    const el = chatMessagesContainer;
    return !el || el.scrollHeight - el.scrollTop - el.clientHeight < 120;
  }
  function onNewMessages(count: number) {
    if (count <= 0) return;
    if (isNearBottom()) {
      unseenCount = 0;
      scrollToBottom(true);
    } else {
      unseenCount += count;
    }
  }
  function onChatScroll() {
    if (isNearBottom()) unseenCount = 0;
  }

  // OAI-S1522: Auto-scroll suave
  function scrollToBottom(smooth = true) {
    if (typeof window === 'undefined') return;
    setTimeout(() => {
      if (chatMessagesContainer) {
        chatMessagesContainer.scrollTo({
          top: chatMessagesContainer.scrollHeight,
          behavior: smooth ? 'smooth' : 'auto'
        });
      }
    }, 40);
  }

  // OAI-S1522: Formateo de fecha y hora local
  function formatMessageTime(isoString?: string): string {
    if (!isoString) return '';
    try {
      const normalized = isoString.endsWith('Z') || isoString.includes('+') ? isoString : `${isoString}Z`;
      const date = new Date(normalized);
      if (isNaN(date.getTime())) return isoString;
      return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    } catch {
      return '';
    }
  }

  function getSenderDisplay(senderId: string, senderType: string): { name: string; idCode?: string } {
    if (senderType === 'human' || senderId === owner.id || senderId.startsWith('user-')) {
      return { name: 'Product Owner' };
    }
    // Check participants first
    const participant = participants.find(p => p.agent_id === senderId);
    if (participant && participant.role_alias) {
      return {
        name: participant.role_alias,
        idCode: senderId,
      };
    }
    // Check agents list
    const agent = agents.find(a => a.id === senderId);
    if (agent) {
      return {
        name: agent.role || agent.name,
        idCode: senderId,
      };
    }
    return { name: senderId };
  }

  // OAI-S1523: Detección de mención al PO (@<owner_id>, @PO, @<nombre> o referencias directas en español)
  function isMentioningPO(content: string, mentions?: string[], senderType?: string): boolean {
    if (senderType === 'human') return false;
    const c = (content || '').toLowerCase();
    const ownerKeys = ownerMentionKeys();
    if (
      ownerKeys.some(k => c.includes(`@${k}`)) ||
      c.includes('@po') ||
      c.includes('@product-owner') ||
      c.includes('@product_owner')
    ) {
      return true;
    }
    // También detectar cuando los agentes mencionan o piden confirmación al PO sin usar '@'
    if (
      /\b(el po|del po|al po|para el po|product owner)\b/i.test(c) ||
      c.includes('decisiones pendientes tuyas') ||
      c.includes('tu decisión') ||
      c.includes('tu decision') ||
      c.includes('confírmame') ||
      c.includes('confirmame')
    ) {
      return true;
    }
    if (mentions && mentions.length > 0) {
      return mentions.some(m => {
        const lower = m.toLowerCase();
        return ownerKeys.includes(lower) || lower === 'po' || lower.includes('product');
      });
    }
    return false;
  }

  // OAI-S1520: Auto-ajuste de altura de textarea (hasta 6 renglones / 144px)
  function autoResizeTextarea() {
    if (!chatInputElement) return;
    chatInputElement.style.height = 'auto';
    chatInputElement.style.height = `${Math.min(chatInputElement.scrollHeight, 144)}px`;
  }

  function handleChatInput(e: Event) {
    autoResizeTextarea();
    const target = e.target as HTMLTextAreaElement;
    const val = target.value;
    const cursor = target.selectionStart || val.length;
    
    const textBeforeCursor = val.slice(0, cursor);
    const lastAtIndex = textBeforeCursor.lastIndexOf('@');

    if (lastAtIndex !== -1) {
      const textAfterAt = textBeforeCursor.slice(lastAtIndex + 1);
      if (!textAfterAt.includes(' ')) {
        mentionQuery = textAfterAt;
        mentionIndex = 0;
        isMentionMenuOpen = true;
        return;
      }
    }

    isMentionMenuOpen = false;
  }

  // OAI-S1520: Manejo de teclado (Enter para enviar, Shift+Enter para salto de línea)
  function handleKeyDown(e: KeyboardEvent) {
    if (isMentionMenuOpen && mentionableList.length > 0) {
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        mentionIndex = (mentionIndex + 1) % mentionableList.length;
        return;
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        mentionIndex = (mentionIndex - 1 + mentionableList.length) % mentionableList.length;
        return;
      } else if (e.key === 'Enter' || e.key === 'Tab') {
        if (mentionableList[mentionIndex]) {
          e.preventDefault();
          insertMention(mentionableList[mentionIndex].id);
          return;
        }
      } else if (e.key === 'Escape') {
        isMentionMenuOpen = false;
        return;
      }
    }

    // Enter sin Shift envía el mensaje y dispara ronda de debate
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      sendMessage();
    }
  }

  function insertMention(mentionId: string) {
    const val = chatInput;
    const cursor = chatInputElement?.selectionStart || val.length;
    const textBeforeCursor = val.slice(0, cursor);
    const textAfterCursor = val.slice(cursor);
    const lastAtIndex = textBeforeCursor.lastIndexOf('@');

    if (lastAtIndex !== -1) {
      const prefix = textBeforeCursor.slice(0, lastAtIndex);
      chatInput = `${prefix}@${mentionId} ${textAfterCursor}`;
    } else {
      chatInput = `${chatInput}@${mentionId} `;
    }

    isMentionMenuOpen = false;
    setTimeout(() => {
      chatInputElement?.focus();
      autoResizeTextarea();
    }, 10);
  }

  $effect(() => {
    if (projectId) {
      loadSessions();
    }

    const sse = subscribe();

    sse.addEventListener('refinement_message_added', (e: MessageEvent) => {
      try {
        const data = JSON.parse(e.data);
        const msg: RefinementMessage = data.payload;
        if (currentSession && msg.session_id === currentSession.id) {
          if (!messages.some(m => m.id === msg.id)) {
            messages = [...messages, msg];
            onNewMessages(1);
          }
        }
      } catch (err) {
        console.error('Error handling SSE refinement message:', err);
      }
    });

    const handleDraftUpsert = (e: MessageEvent) => {
      try {
        const data = JSON.parse(e.data);
        const draft = data.payload;
        if (currentSession && draft.session_id === currentSession.id) {
          if (drafts.some(d => d.id === draft.id)) {
            drafts = drafts.map(d => d.id === draft.id ? draft : d);
          } else {
            drafts = [draft, ...drafts];
          }
        }
      } catch (err) {}
    };

    sse.addEventListener('refinement_draft_proposed', handleDraftUpsert);
    sse.addEventListener('refinement_draft_created', handleDraftUpsert);
    sse.addEventListener('refinement_draft_updated', handleDraftUpsert);

    sse.addEventListener('refinement_session_created', () => {
      loadSessions();
    });

    sse.addEventListener('refinement_session_applied', (e: MessageEvent) => {
      try {
        const data = JSON.parse(e.data);
        const result = data.payload;
        if (currentSession && result.session_id === currentSession.id) {
          currentSession.status = 'completed';
          drafts = drafts.map(d => ({ ...d, status: 'approved' }));
          showFeedback('¡Acuerdos de refinamiento aplicados al Sprint activo!', 'success');
          if (onStoryApproved) onStoryApproved();
        }
      } catch (err) {}
    });

    const pollInterval = setInterval(() => {
      if (currentSession && document.visibilityState === 'visible') {
        refreshCurrentSessionQuietly();
      }
    }, 2500);

    return () => {
      sse.close();
      clearInterval(pollInterval);
    };
  });

  async function refreshCurrentSessionQuietly() {
    if (!currentSession) return;
    try {
      const res = await fetch(`/api/refinement/sessions/${currentSession.id}`);
      if (res.ok) {
        const detail: RefinementSessionDetail = await res.json();
        currentSession = detail.session;
        participants = detail.participants;
        if (detail.messages.length !== messages.length || JSON.stringify(detail.messages) !== JSON.stringify(messages)) {
          // Llegan por polling los mensajes que escriben procesos MCP por stdio (sin evento SSE)
          const known = new Set(messages.map(m => m.id));
          const added = detail.messages.filter(m => !known.has(m.id)).length;
          messages = detail.messages;
          onNewMessages(added);
        }
        if (detail.drafts.length !== drafts.length || JSON.stringify(detail.drafts) !== JSON.stringify(drafts)) {
          drafts = detail.drafts;
        }
      }
    } catch {}
  }

  async function loadSessions() {
    isLoading = true;
    try {
      const res = await fetch(`/api/refinement/sessions?project_id=${encodeURIComponent(projectId)}`);
      if (res.ok) {
        sessions = await res.json();
        if (sessions.length > 0 && !currentSession) {
          selectSession(sessions[0].id);
        } else if (currentSession) {
          const refreshed = sessions.find(s => s.id === currentSession!.id);
          if (refreshed) currentSession = refreshed;
        }
      }
    } catch (e) {
      console.error('Error loading refinement sessions:', e);
    } finally {
      isLoading = false;
    }
  }

  async function selectSession(sessionId: string) {
    isLoading = true;
    try {
      const res = await fetch(`/api/refinement/sessions/${sessionId}`);
      if (res.ok) {
        const detail: RefinementSessionDetail = await res.json();
        currentSession = detail.session;
        participants = detail.participants;
        messages = detail.messages;
        drafts = detail.drafts;
        scrollToBottom(false);
      }
    } catch (e) {
      console.error('Error loading session detail:', e);
    } finally {
      isLoading = false;
    }
  }

  async function createSession() {
    if (!newSessionTitle.trim()) return;

    const initialParticipants = [];
    const smAgent = agents.find(a => a.role?.toLowerCase().includes('scrum') || a.name.toLowerCase().includes('sm'));
    if (smAgent) {
      initialParticipants.push({ agent_id: smAgent.id, role_alias: 'Scrum Master' });
    }
    const arAgent = agents.find(a => a.role?.toLowerCase().includes('architect') || a.name.toLowerCase().includes('ar'));
    if (arAgent) {
      initialParticipants.push({ agent_id: arAgent.id, role_alias: 'Architect' });
    }
    const devAgent = agents.find(a => a.id === 'agent-dev-1' || a.role?.toLowerCase().includes('lead') || a.role?.toLowerCase().includes('dev'));
    if (devAgent && !initialParticipants.some(p => p.agent_id === devAgent.id)) {
      initialParticipants.push({ agent_id: devAgent.id, role_alias: 'Tech Lead' });
    }

    try {
      const res = await fetch('/api/refinement/sessions', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          project_id: projectId,
          title: newSessionTitle.trim(),
          goal: newSessionGoal.trim() || undefined,
          cost_budget_usd: newSessionBudget,
          max_agent_turns_per_round: newSessionMaxTurns,
          initial_participants: initialParticipants.length > 0 ? initialParticipants : undefined
        })
      });

      if (res.ok) {
        const created = await res.json();
        isNewSessionModalOpen = false;
        newSessionTitle = '';
        newSessionGoal = '';
        await loadSessions();
        selectSession(created.id);
        showFeedback('Sesión de refinamiento iniciada exitosamente', 'success');
      }
    } catch (e) {
      console.error('Error creating session:', e);
      showFeedback('Error al crear la sesión', 'error');
    }
  }

  // OAI-S1521: Botón "Reabrir Sesión"
  async function reopenSession() {
    if (!currentSession) return;
    try {
      const res = await fetch(`/api/refinement/sessions/${currentSession.id}`, {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ status: 'active' })
      });
      if (res.ok) {
        const updated = await res.json();
        currentSession = updated;
        showFeedback('Sesión reabierta exitosamente. Los especialistas pueden debatir de nuevo.', 'success');
        await loadSessions();
      } else {
        showFeedback('Error al reabrir la sesión', 'error');
      }
    } catch (e) {
      console.error('Error reopening session:', e);
      showFeedback('Error de comunicación con el servidor', 'error');
    }
  }

  // OAI-S1520: sendMessage auto-dispara ronda de debate de coordinadores
  async function sendMessage(autoTriggerRound = true) {
    if (!chatInput.trim() || !currentSession) return;
    const content = chatInput.trim();
    chatInput = '';

    if (chatInputElement) {
      chatInputElement.style.height = 'auto';
    }

    // Parse potential mentions
    const mentions: string[] = [];
    for (const word of content.split(' ')) {
      if (word.startsWith('@')) {
        mentions.push(word.substring(1).toLowerCase());
      }
    }

    try {
      const res = await fetch(`/api/refinement/sessions/${currentSession.id}/messages`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          sender_id: owner.id,
          sender_type: 'human',
          content,
          mentions: mentions.length > 0 ? mentions : undefined,
          token_count: Math.round(content.length / 4) + 10,
          cost_usd: 0.0
        })
      });

      if (res.ok) {
        const msg = await res.json();
        if (!messages.some(m => m.id === msg.id)) {
          messages = [...messages, msg];
        }
        scrollToBottom(true);

        // Auto-disparo de la ronda multi-agente si la sesión está activa
        if (autoTriggerRound && currentSession.status === 'active' && !isExecutingRound) {
          runCoordinatorRound();
        }
      }
    } catch (e) {
      console.error('Error sending message:', e);
    }
  }

  async function runCoordinatorRound() {
    if (!currentSession || isExecutingRound) return;
    isExecutingRound = true;
    scrollToBottom(true);

    try {
      const res = await fetch(`/api/refinement/sessions/${currentSession.id}/turns/run`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({})
      });

      if (res.ok) {
        const result: RefinementRoundResult = await res.json();
        if (result.messages_generated.length > 0) {
          messages = [...messages, ...result.messages_generated];
        }
        if (result.drafts_proposed.length > 0) {
          const updatedMap = new Map(result.drafts_proposed.map(d => [d.id, d]));
          const merged = drafts.map(d => updatedMap.get(d.id) || d);
          const newOnes = result.drafts_proposed.filter(d => !drafts.some(existing => existing.id === d.id));
          drafts = [...newOnes, ...merged];
        }
        if (result.budget_exhausted) {
          showFeedback('Límite de presupuesto FinOps alcanzado. Sesión pausada automáticamente.', 'warning');
        } else {
          showFeedback(result.message, 'success');
        }
        selectSession(currentSession.id);
        scrollToBottom(true);
      } else {
        const err = await res.text();
        showFeedback(`Error en ronda de turnos: ${err}`, 'error');
      }
    } catch (e) {
      console.error('Error running round:', e);
      showFeedback('Error ejecutando ronda multi-agente', 'error');
    } finally {
      isExecutingRound = false;
      scrollToBottom(true);
    }
  }

  async function forceSynthesis() {
    if (!currentSession || isExecutingRound) return;
    chatInput = 'PO: Por favor @architect y @techlead, concluyan el debate y sinteticen la propuesta final de historia con estimación de Story Points.';
    await sendMessage(false);
    await runCoordinatorRound();
  }

  async function addParticipant() {
    if (!currentSession || !selectedParticipantAgentId) return;

    try {
      const res = await fetch(`/api/refinement/sessions/${currentSession.id}/participants`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          agent_id: selectedParticipantAgentId,
          role_alias: selectedParticipantRole
        })
      });

      if (res.ok) {
        isAddParticipantModalOpen = false;
        selectSession(currentSession.id);
        showFeedback('Especialista agregado a la mesa', 'success');
      }
    } catch (e) {
      console.error('Error adding participant:', e);
    }
  }

  async function removeParticipant(agentId: string) {
    if (!currentSession) return;
    try {
      const res = await fetch(`/api/refinement/sessions/${currentSession.id}/participants/${agentId}`, {
        method: 'DELETE'
      });
      if (res.ok) {
        participants = participants.filter(p => p.agent_id !== agentId);
        showFeedback('Especialista retirado de la mesa', 'warning');
      }
    } catch (e) {
      console.error('Error removing participant:', e);
    }
  }

  async function approveDraft(draftId: string) {
    if (!currentSession) return;

    try {
      const res = await fetch(`/api/refinement/sessions/${currentSession.id}/drafts/${draftId}/approve`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          tags: 'refinement,studio'
        })
      });

      if (res.ok) {
        drafts = drafts.map(d => d.id === draftId ? { ...d, status: 'approved' } : d);
        showFeedback('¡Historia aprobada e incorporada formalmente al Backlog!', 'success');
        if (onStoryApproved) onStoryApproved();
      }
    } catch (e) {
      console.error('Error approving draft:', e);
      showFeedback('Error al aprobar historia', 'error');
    }
  }

  async function createManualDraft() {
    if (!currentSession || !newDraftTitle.trim() || isSubmittingDraft) return;
    isSubmittingDraft = true;
    try {
      const res = await fetch(`/api/refinement/sessions/${currentSession.id}/drafts`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          title: newDraftTitle.trim(),
          description: newDraftDescription.trim() || undefined,
          acceptance_criteria: newDraftAcceptanceCriteria.trim() || undefined,
          suggested_story_points: Number(newDraftStoryPoints) || 3,
          created_by_agent_id: owner.id
        })
      });

      if (res.ok) {
        const created: RefinementStoryDraft = await res.json();
        drafts = [created, ...drafts];
        isNewDraftModalOpen = false;
        newDraftTitle = '';
        newDraftDescription = '';
        newDraftAcceptanceCriteria = '';
        newDraftStoryPoints = 5;
        showFeedback('Borrador creado exitosamente', 'success');
      } else {
        showFeedback('Error al crear borrador', 'error');
      }
    } catch (e) {
      console.error('Error creating manual draft:', e);
      showFeedback('Error de conexión', 'error');
    } finally {
      isSubmittingDraft = false;
    }
  }

  async function rejectDraft(draftId: string) {
    if (!currentSession) return;

    try {
      const res = await fetch(`/api/refinement/sessions/${currentSession.id}/drafts/${draftId}/reject`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          reason: 'Descartado por el Product Owner durante el refinamiento'
        })
      });

      if (res.ok) {
        drafts = drafts.map(d => d.id === draftId ? { ...d, status: 'rejected' } : d);
        showFeedback('Propuesta descartada', 'warning');
      }
    } catch (e) {
      console.error('Error rejecting draft:', e);
    }
  }

  let isApplyingSession = $state(false);
  let isSprintActivationModalOpen = $state(false);
  let sprintToCreateName = $state('');
  let sprintToCreateGoal = $state('');
  let isCreatingSprint = $state(false);

  async function applySessionToSprint() {
    if (!currentSession || isApplyingSession) return;

    // Verificar si existe un Sprint activo en el proyecto
    try {
      const activeRes = await fetch(`/api/projects/${currentSession.project_id}/sprints/active`);
      if (activeRes.status === 404 || !activeRes.ok) {
        // No hay sprint activo: ofrecer al Scrum Master inicializar y activar uno en 1 clic
        sprintToCreateName = `Sprint - ${currentSession.title.replace(/^Refinamiento\s*:?\s*/i, '')}`;
        sprintToCreateGoal = currentSession.goal || `Objetivos derivados de ${currentSession.title}`;
        isSprintActivationModalOpen = true;
        return;
      }
    } catch (e) {
      console.warn("No se pudo verificar sprint activo, procediendo directamente:", e);
    }

    await executeApplySession();
  }

  async function executeApplySession(targetSprintId?: string) {
    if (!currentSession) return;
    isApplyingSession = true;

    try {
      const res = await fetch(`/api/refinement/sessions/${currentSession.id}/apply`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(targetSprintId ? { sprint_id: targetSprintId } : {})
      });

      if (res.ok) {
        const result = await res.json();
        currentSession.status = 'completed';
        drafts = drafts.map(d => ({ ...d, status: 'approved' }));
        showFeedback(result.message || '¡Acuerdos aplicados exitosamente al Sprint!', 'success');
        if (onStoryApproved) onStoryApproved();
      } else {
        const err = await res.text();
        showFeedback(`Error al aplicar acuerdos: ${err}`, 'error');
      }
    } catch (e) {
      console.error('Error applying session:', e);
      showFeedback('Error al conectar con el servidor', 'error');
    } finally {
      isApplyingSession = false;
    }
  }

  async function handleCreateAndActivateSprintFromSM() {
    if (!currentSession || isCreatingSprint) return;
    isCreatingSprint = true;
    try {
      // 1. Crear y activar el sprint
      const sprintRes = await fetch(`/api/projects/${currentSession.project_id}/sprints`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          name: sprintToCreateName.trim() || 'Nuevo Sprint Activo',
          goal: sprintToCreateGoal.trim() || undefined,
          capacity_sp: 30,
          max_tokens_budget: 5000000,
          activate: true
        })
      });

      if (!sprintRes.ok) {
        const err = await sprintRes.text();
        showFeedback(`Error al crear Sprint: ${err}`, 'error');
        isCreatingSprint = false;
        return;
      }

      const newSprint = await sprintRes.json();
      isSprintActivationModalOpen = false;

      // 2. Registrar mensaje del Scrum Master en la sesión confirmando la activación
      try {
        await fetch(`/api/refinement/sessions/${currentSession.id}/messages`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            sender_agent_id: 'agent-sm',
            sender_name: 'Scrum Master',
            sender_role: 'Scrum Master',
            message: `🏃‍♂️ He inicializado y activado exitosamente el **${newSprint.name}** con capacidad de 30 SP. Vinculando las historias acordadas de la sesión de inmediato...`
          })
        });
      } catch (err) {
        console.warn("No se pudo publicar confirmación del SM:", err);
      }

      // 3. Aplicar acuerdos al nuevo sprint activo
      await executeApplySession(newSprint.id);
      showFeedback(`¡${newSprint.name} activado y acuerdos aplicados exitosamente!`, 'success');
    } catch (e) {
      console.error('Error creating/activating sprint:', e);
      showFeedback('Error al inicializar sprint', 'error');
    } finally {
      isCreatingSprint = false;
    }
  }

  function appendMention(alias: string) {
    const slug = alias.toLowerCase().replace(/\s+/g, '-');
    chatInput = chatInput ? `${chatInput} @${slug} ` : `@${slug} `;
    if (chatInputElement) {
      chatInputElement.focus();
      autoResizeTextarea();
    }
  }

  function showFeedback(msg: string, type: 'success' | 'warning' | 'error') {
    feedbackMessage = msg;
    feedbackType = type;
    setTimeout(() => {
      feedbackMessage = null;
    }, 4500);
  }
</script>

<div class="flex-1 flex flex-col h-full min-h-0 bg-[var(--bg-main)] overflow-hidden">
  <!-- Top Session Bar / Header (OAI-5B39B: Responsive layout & spacing) -->
  <header class="flex-shrink-0 px-3 sm:px-4 py-2 border-b border-[var(--border-subtle)] bg-[var(--bg-card)] flex flex-wrap items-center justify-between gap-2.5">
    <div class="flex items-center gap-2.5 min-w-0">
      <div class="p-2 rounded-xl bg-indigo-500/10 text-indigo-400 border border-indigo-500/20 shrink-0">
        <MessagesSquare size={18} />
      </div>
      <div class="min-w-0">
        <div class="flex items-center gap-2 flex-wrap">
          {#if sessions.length > 0}
            <select
              value={currentSession?.id}
              onchange={(e) => selectSession((e.target as HTMLSelectElement).value)}
              class="text-xs sm:text-sm font-bold bg-[var(--bg-subtle)] text-[var(--text-primary)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1 focus:outline-none focus:border-indigo-500 cursor-pointer max-w-[200px] sm:max-w-xs truncate"
            >
              {#each sessions as s}
                <option value={s.id}>{s.title} ({s.status})</option>
              {/each}
            </select>
          {:else}
            <h1 class="text-xs sm:text-sm font-bold text-[var(--text-primary)]">Refinement Studio</h1>
          {/if}

          {#if currentSession}
            <span class="text-[9px] sm:text-[10px] font-mono px-2 py-0.5 rounded-full uppercase font-bold border {
              currentSession.status === 'active'
                ? 'bg-emerald-500/10 text-emerald-400 border-emerald-500/30'
                : currentSession.status === 'paused'
                ? 'bg-amber-500/10 text-amber-400 border-amber-500/30'
                : 'bg-zinc-500/10 text-zinc-400 border-zinc-500/30'
            }">
              {currentSession.status}
            </span>

            <!-- OAI-S1525: Semantic Consensus State Widget -->
            <div class="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full border text-[10px] sm:text-[11px] font-bold shadow-xs transition-colors {consensusState.badgeClass}">
              <span class="w-1.5 h-1.5 rounded-full {
                consensusState.color === 'emerald' ? 'bg-emerald-400' :
                consensusState.color === 'amber' ? 'bg-amber-400 animate-pulse' :
                consensusState.color === 'rose' ? 'bg-rose-400' :
                consensusState.color === 'indigo' ? 'bg-indigo-400 animate-pulse' :
                'bg-cyan-400'
              }"></span>
              <span>{consensusState.label}</span>
            </div>
          {/if}
        </div>
        {#if currentSession?.goal}
          <p class="text-[11px] text-[var(--text-muted)] truncate max-w-sm sm:max-w-md mt-0.5">{currentSession.goal}</p>
        {/if}
      </div>
    </div>

    <!-- FinOps Budget Gauge & Action Buttons -->
    <div class="flex items-center gap-2 sm:gap-3 flex-wrap sm:flex-nowrap flex-shrink-0">
      {#if currentSession}
        <div class="flex items-center gap-2 bg-[var(--bg-subtle)] px-2.5 py-1 rounded-xl border border-[var(--border-subtle)]" title="Presupuesto FinOps de la sesión">
          <div class="flex flex-col">
            <div class="flex items-center justify-between text-[10px] gap-1.5">
              <span class="text-[var(--text-muted)] flex items-center gap-1">
                <DollarSign size={11} class="text-emerald-400" /> Presupuesto:
              </span>
              <span class="font-mono font-bold {isBudgetExceeded ? 'text-rose-400' : 'text-[var(--text-primary)]'}">
                ${currentSession.consumed_cost_usd.toFixed(3)} / ${currentSession.cost_budget_usd.toFixed(2)}
              </span>
            </div>
            <!-- Progress Bar -->
            <div class="w-24 sm:w-28 h-1 bg-zinc-800 rounded-full mt-0.5 overflow-hidden">
              <div
                class="h-full rounded-full transition-all duration-300 {
                  budgetPercentage >= 100 ? 'bg-rose-500' : budgetPercentage >= 75 ? 'bg-amber-500' : 'bg-emerald-500'
                }"
                style="width: {budgetPercentage}%"
              ></div>
            </div>
          </div>
        </div>

        <!-- Deliberation Mode Pill (OAI-S1518) -->
        <div class="flex items-center rounded-xl bg-zinc-900 border border-[var(--border-subtle)] p-0.5 text-[10px] font-semibold">
          <button
            type="button"
            onclick={() => deliberationMode = 'quick'}
            class="px-2 py-0.5 rounded-lg transition-colors cursor-pointer {deliberationMode === 'quick' ? 'bg-indigo-600 text-white font-bold' : 'text-zinc-400 hover:text-zinc-200'}"
            title="Consenso ágil: finaliza en cuanto coinciden los Story Points y no hay discrepancias"
          >
            Rápido
          </button>
          <button
            type="button"
            onclick={() => deliberationMode = 'deep'}
            class="px-2 py-0.5 rounded-lg transition-colors cursor-pointer {deliberationMode === 'deep' ? 'bg-indigo-600 text-white font-bold' : 'text-zinc-400 hover:text-zinc-200'}"
            title="Debate profundo: permite múltiples turnos de contrastación técnica exhaustiva"
          >
            Profundo
          </button>
        </div>

        <!-- OAI-S1521: Botón "Reabrir Sesión" para sesiones completadas o pausadas -->
        {#if currentSession.status === 'completed' || currentSession.status === 'paused'}
          <button
            onclick={reopenSession}
            class="flex items-center gap-1.5 text-xs font-semibold px-2.5 py-1.5 rounded-xl bg-amber-500/15 hover:bg-amber-500/25 text-amber-300 border border-amber-500/30 shadow-xs transition-all cursor-pointer"
            title="Reabrir sesión de refinamiento para continuar debatiendo y ajustando acuerdos"
          >
            <RotateCcw size={13} />
            <span class="hidden sm:inline">Reabrir Sesión</span>
            <span class="sm:hidden">Reabrir</span>
          </button>
        {/if}

        <button
          onclick={runCoordinatorRound}
          disabled={isExecutingRound || currentSession.status !== 'active'}
          class="flex items-center gap-1.5 text-xs font-semibold px-2.5 sm:px-3 py-1.5 rounded-xl bg-indigo-600 hover:bg-indigo-500 text-white shadow-xs transition-all disabled:opacity-50 disabled:cursor-not-allowed cursor-pointer"
          title="Ejecutar ronda de debate adaptativo entre especialistas"
        >
          {#if isExecutingRound}
            <RefreshCw size={13} class="animate-spin" />
            <span>Debatiendo...</span>
          {:else}
            <Play size={13} />
            <span class="hidden sm:inline">+1 Ronda</span>
            <span class="sm:hidden">+1 R</span>
          {/if}
        </button>

        <button
          onclick={forceSynthesis}
          disabled={isExecutingRound || currentSession.status !== 'active'}
          class="flex items-center gap-1.5 text-xs font-semibold px-2.5 sm:px-3 py-1.5 rounded-xl bg-zinc-800 hover:bg-zinc-700 text-zinc-200 border border-zinc-700 shadow-xs transition-all disabled:opacity-50 disabled:cursor-not-allowed cursor-pointer"
          title="Forzar síntesis inmediata de acuerdos y borrador de historia final"
        >
          <Sparkles size={13} class="text-amber-400" />
          <span class="hidden sm:inline">Forzar Síntesis</span>
          <span class="sm:hidden">Síntesis</span>
        </button>

        {#if currentSession.status === 'active'}
          <button
            onclick={applySessionToSprint}
            disabled={isApplyingSession}
            class="flex items-center gap-1.5 text-xs font-semibold px-2.5 sm:px-3 py-1.5 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white shadow-xs transition-all disabled:opacity-50 disabled:cursor-not-allowed cursor-pointer"
            title="Aprobar todos los borradores y mover las historias acordadas al Sprint activo"
          >
            {#if isApplyingSession}
              <RefreshCw size={13} class="animate-spin" />
              <span>Aplicando...</span>
            {:else}
              <Zap size={13} />
              <span class="hidden sm:inline">Aplicar al Sprint</span>
              <span class="sm:hidden">Aplicar</span>
            {/if}
          </button>
        {:else if currentSession.status === 'completed'}
          <span class="flex items-center gap-1 text-xs font-medium px-2 py-1 rounded-xl bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
            <CheckCircle2 size={12} />
            <span class="hidden sm:inline">Aplicada al Sprint</span>
          </span>
        {/if}
      {/if}

      <button
        onclick={() => (isNewSessionModalOpen = true)}
        class="flex items-center gap-1.5 text-xs font-semibold px-2.5 sm:px-3 py-1.5 rounded-xl bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] text-[var(--text-primary)] border border-[var(--border-subtle)] transition-colors cursor-pointer"
      >
        <Plus size={13} />
        <span class="hidden sm:inline">Nueva Sesión</span>
        <span class="sm:hidden">Nueva</span>
      </button>
    </div>
  </header>

  <!-- Feedback Banner (si existe) -->
  {#if feedbackMessage}
    <div class="px-4 py-2 border-b border-[var(--border-subtle)] flex items-center justify-between text-xs animate-fade-in {
      feedbackType === 'success' ? 'bg-emerald-500/10 text-emerald-400' :
      feedbackType === 'warning' ? 'bg-amber-500/10 text-amber-400' :
      'bg-rose-500/10 text-rose-400'
    }">
      <span class="font-medium">{feedbackMessage}</span>
      <button onclick={() => feedbackMessage = null} class="text-current opacity-70 hover:opacity-100 cursor-pointer">
        <XCircle size={14} />
      </button>
    </div>
  {/if}

  <!-- Main Body: 3 Columns Layout (Mesa Vertical ~w-60 + Chat Feed flex-1 + Gate PO Drafts ~w-84) -->
  <div class="flex-1 flex min-h-0 overflow-hidden">
    <!-- OAI-S1521 / OAI-S1527: Left Column - Mesa de Participantes Vertical Colapsable -->
    {#if currentSession}
      {#if !isMesaCollapsed}
        <aside class="w-60 flex flex-col flex-shrink-0 bg-[var(--bg-sidebar)] border-r border-[var(--border-subtle)] min-h-0 overflow-hidden transition-all duration-200">
          <!-- Sidebar Header with Collapse Button -->
          <div class="px-3.5 py-3 border-b border-[var(--border-subtle)] bg-[var(--bg-card)] flex items-center justify-between shrink-0">
            <div class="flex items-center gap-2">
              <Users size={15} class="text-indigo-400" />
              <h3 class="text-xs font-bold text-[var(--text-primary)]">Mesa de Debate</h3>
              <span class="text-[10px] font-mono px-1.5 py-0.2 rounded-full bg-[var(--bg-subtle)] text-[var(--text-muted)] border border-[var(--border-subtle)] font-bold">
                {participants.length + 1}
              </span>
            </div>
            <button
              type="button"
              onclick={() => isMesaCollapsed = true}
              class="p-1 rounded-md text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] transition-colors cursor-pointer"
              title="Colapsar Mesa de Participantes para más espacio de chat"
            >
              <PanelLeftClose size={14} />
            </button>
          </div>

          <!-- Participants Vertical Stack -->
          <div class="flex-1 overflow-y-auto p-2.5 space-y-2">
            <!-- PO Card (Siempre arriba) -->
            <div class="p-2.5 rounded-xl bg-indigo-500/10 border border-indigo-500/25 flex items-center justify-between gap-2 shadow-xs">
              <div class="flex items-center gap-2.5 min-w-0">
                <div class="w-7 h-7 rounded-lg bg-indigo-600 text-white flex items-center justify-center shrink-0">
                  <User size={14} />
                </div>
                <div class="min-w-0">
                  <div class="text-xs font-bold text-indigo-300 truncate">PO (Tú)</div>
                  <div class="text-[10px] text-indigo-400/80 font-mono truncate">@{owner.id}</div>
                </div>
              </div>
              <span class="w-2 h-2 rounded-full bg-emerald-400 shrink-0" title="En línea"></span>
            </div>

            <div class="text-[10px] font-bold text-[var(--text-muted)] uppercase tracking-wider px-1 pt-1">
              Especialistas IA
            </div>

            <!-- Agents Cards -->
            {#each participants as p}
              <div class="group relative p-2.5 rounded-xl bg-[var(--bg-card)] hover:bg-[var(--bg-subtle)] border border-[var(--border-subtle)] flex items-center justify-between gap-2 transition-all shadow-xs">
                <button
                  onclick={() => appendMention(p.role_alias)}
                  class="flex items-center gap-2.5 min-w-0 text-left cursor-pointer flex-1"
                  title="Haz clic para mencionar en el chat (@{p.role_alias.toLowerCase().replace(/\s+/g, '-')})"
                >
                  <div class="w-7 h-7 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-subtle)] flex items-center justify-center shrink-0 text-cyan-400">
                    <Bot size={14} />
                  </div>
                  <div class="min-w-0 flex-1">
                    <div class="text-xs font-semibold text-[var(--text-primary)] truncate flex items-center gap-1.5">
                      <span>{p.role_alias}</span>
                    </div>
                    <div class="text-[10px] text-[var(--text-muted)] font-mono truncate">
                      @{p.agent_id}
                    </div>
                  </div>
                </button>

                <div class="flex items-center gap-1 shrink-0">
                  <!-- Indicador de actividad OAI-S1524 -->
                  {#if isExecutingRound}
                    <span class="w-2 h-2 rounded-full bg-indigo-400 animate-ping" title="Deliberando"></span>
                  {:else}
                    <span class="w-1.5 h-1.5 rounded-full bg-emerald-400/70" title="Listo"></span>
                  {/if}

                  {#if currentSession.status === 'active'}
                    <button
                      onclick={() => removeParticipant(p.agent_id)}
                      class="opacity-0 group-hover:opacity-100 p-1 text-[var(--text-muted)] hover:text-rose-400 rounded transition-opacity cursor-pointer"
                      title="Remover especialista"
                    >
                      <Trash2 size={12} />
                    </button>
                  {/if}
                </div>
              </div>
            {/each}
          </div>

          <!-- Add Participant Button -->
          {#if currentSession.status === 'active'}
            <div class="p-2 border-t border-[var(--border-subtle)] bg-[var(--bg-card)] shrink-0">
              <button
                onclick={() => (isAddParticipantModalOpen = true)}
                class="w-full flex items-center justify-center gap-1.5 py-1.5 px-2 rounded-xl text-xs font-semibold text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] border border-dashed border-[var(--border-subtle)] transition-colors cursor-pointer"
              >
                <Plus size={13} />
                <span>+ Invitar Especialista</span>
              </button>
            </div>
          {/if}
        </aside>
      {:else}
        <!-- Collapsed Strip (OAI-S1527) -->
        <aside class="w-12 flex flex-col flex-shrink-0 bg-[var(--bg-sidebar)] border-r border-[var(--border-subtle)] items-center py-3 min-h-0 justify-between transition-all duration-200">
          <div class="flex flex-col items-center gap-3">
            <button
              type="button"
              onclick={() => isMesaCollapsed = false}
              class="p-2 rounded-xl bg-indigo-500/15 hover:bg-indigo-500/25 text-indigo-400 border border-indigo-500/30 transition-all cursor-pointer shadow-xs"
              title="Expandir Mesa de Debate ({participants.length + 1} participantes)"
            >
              <PanelLeftOpen size={16} />
            </button>
            <span class="text-[9px] font-bold font-mono px-1.5 py-0.5 rounded-full bg-[var(--bg-card)] text-indigo-300 border border-[var(--border-subtle)]">
              {participants.length + 1}
            </span>
          </div>
          <button
            type="button"
            onclick={() => isMesaCollapsed = false}
            class="p-1.5 rounded hover:bg-[var(--bg-subtle)] text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
            title="Expandir panel de participantes"
          >
            <ChevronRight size={14} />
          </button>
        </aside>
      {/if}
    {/if}

    <!-- Center Column: Collaborative Chat Feed -->
    <section class="flex-1 flex flex-col min-w-0 border-r border-[var(--border-subtle)] bg-[var(--bg-main)]">
      <!-- Messages List (OAI-S1522: bind:this={chatMessagesContainer}) -->
      <div
        bind:this={chatMessagesContainer}
        onscroll={onChatScroll}
        class="flex-1 overflow-y-auto p-4 space-y-3.5 scroll-smooth relative"
      >
        {#if !currentSession}
          <div class="h-full flex flex-col items-center justify-center text-center text-[var(--text-muted)] p-6">
            <MessagesSquare size={48} class="text-[var(--text-muted)]/40 mb-3" />
            <h3 class="text-sm font-bold text-[var(--text-primary)]">Sin Sesión de Refinamiento Activa</h3>
            <p class="text-xs max-w-sm mt-1">Crea una nueva sesión para coordinar a tus especialistas (Scrum Master, Architect, Tech Lead) y estructurar historias para el backlog.</p>
            <button
              onclick={() => (isNewSessionModalOpen = true)}
              class="mt-4 px-4 py-2 rounded-xl bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-semibold cursor-pointer"
            >
              Iniciar Sesión
            </button>
          </div>
        {:else if messages.length === 0}
          <div class="h-full flex flex-col items-center justify-center text-center text-[var(--text-muted)] p-6">
            <Sparkles size={36} class="text-indigo-400/50 mb-2" />
            <h4 class="text-sm font-semibold text-[var(--text-primary)]">Mesa de Refinamiento Lista</h4>
            <p class="text-xs max-w-md mt-1">
              Escribe tus requerimientos o preguntas al equipo usando menciones como <span class="font-mono text-cyan-400">@scrum-master</span> o <span class="font-mono text-cyan-400">@architect</span>, o haz clic en <strong>+1 Ronda de Debate</strong> para iniciar.
            </p>
          </div>
        {:else}
          {#each messages as msg}
            {@const isHighlighted = isMentioningPO(msg.content, msg.mentions, msg.sender_type)}
            {@const senderInfo = getSenderDisplay(msg.sender_id, msg.sender_type)}
            <div class="flex gap-3 text-xs {msg.sender_type === 'human' ? 'flex-row-reverse' : 'flex-row'}">
              <!-- Avatar -->
              <div class="w-8 h-8 rounded-xl flex items-center justify-center flex-shrink-0 {
                msg.sender_type === 'human'
                  ? 'bg-indigo-600 text-white shadow-xs'
                  : 'bg-[var(--bg-card)] border border-[var(--border-subtle)] text-cyan-400'
              }">
                {#if msg.sender_type === 'human'}
                  <User size={16} />
                {:else}
                  <Bot size={16} />
                {/if}
              </div>

              <!-- Content Bubble -->
              <div class="flex flex-col max-w-2xl min-w-0 {msg.sender_type === 'human' ? 'items-end' : 'items-start'}">
                <div class="flex items-center gap-2 mb-1 px-1 flex-wrap">
                  <span class="font-bold text-[var(--text-primary)] flex items-center gap-1.5">
                    <span>{senderInfo.name}</span>
                    {#if senderInfo.idCode}
                      <span class="text-[10px] font-mono text-[var(--text-muted)] font-normal">
                        ({senderInfo.idCode})
                      </span>
                    {/if}
                  </span>

                  <!-- OAI-S1523: Badge de Mención para el PO -->
                  {#if isHighlighted}
                    <span class="inline-flex items-center gap-1 text-[10px] font-bold text-amber-300 bg-amber-500/20 px-2 py-0.5 rounded-full border border-amber-500/35 animate-pulse">
                      <AtSign size={10} /> Mención para ti
                    </span>
                  {/if}

                  <!-- OAI-S1522: Estampa de hora local -->
                  {#if msg.created_at}
                    <span class="text-[10px] text-[var(--text-muted)] flex items-center gap-1 font-mono">
                      <Clock size={10} /> {formatMessageTime(msg.created_at)}
                    </span>
                  {/if}

                  <span class="text-[10px] text-[var(--text-muted)] font-mono">
                    {msg.token_count > 0 ? `~${msg.token_count}t` : ''}
                    {msg.cost_usd > 0 ? ` ($${msg.cost_usd.toFixed(4)})` : ''}
                  </span>
                </div>

                <!-- OAI-S1523: Resaltado visual en el recuadro cuando taguean al PO -->
                <div class="p-3.5 rounded-2xl whitespace-pre-wrap leading-relaxed shadow-xs {
                  msg.sender_type === 'human'
                    ? 'bg-indigo-600 text-white rounded-tr-none'
                    : isHighlighted
                    ? 'bg-[var(--bg-card)] text-[var(--text-primary)] border-l-4 border-l-amber-500 border-y border-r border-amber-500/30 rounded-tl-none ring-1 ring-amber-500/20 shadow-md'
                    : 'bg-[var(--bg-card)] text-[var(--text-primary)] border border-[var(--border-subtle)] rounded-tl-none'
                }">
                  {msg.content}
                </div>

                <!-- OAI-S1526: Detección proactiva de dependencias del PO y sugerencia interactiva de 1 clic -->
                {#if msg.sender_type !== 'human'}
                  {@const poDep = detectPODependency(msg.content)}
                  {#if poDep.hasDep}
                    <div class="mt-2 p-2.5 rounded-xl bg-amber-500/10 border border-amber-500/30 flex items-center justify-between gap-3 w-full animate-in fade-in">
                      <div class="flex items-center gap-2 min-w-0">
                        <span class="text-base shrink-0">💡</span>
                        <div class="min-w-0">
                          <div class="text-[11px] font-bold text-amber-300">Dependencia identificada para el Product Owner</div>
                          <div class="text-[10px] text-amber-400/90 truncate">{poDep.reason}</div>
                        </div>
                      </div>
                      <button
                        type="button"
                        onclick={() => createPOStoryFromDep(msg, poDep.reason || 'Acción requerida del PO')}
                        disabled={isCreatingPOStory}
                        class="px-2.5 py-1 rounded-lg bg-amber-500 hover:bg-amber-400 text-zinc-950 font-bold text-[10px] flex items-center gap-1 cursor-pointer shrink-0 transition-colors shadow-xs disabled:opacity-50"
                        title="Crear tarjeta en el backlog asignada a ti (PO) para desbloquear al equipo técnico"
                      >
                        <Plus size={11} />
                        <span>Crear tarjeta PO</span>
                      </button>
                    </div>
                  {/if}
                {/if}
              </div>
            </div>
          {/each}

          <!-- OAI-S1524: Indicador de actividad en vivo (Typing Indicator) -->
          {#if isExecutingRound}
            <div class="flex gap-3 text-xs flex-row animate-fade-in">
              <div class="w-8 h-8 rounded-xl flex items-center justify-center flex-shrink-0 bg-indigo-600/20 border border-indigo-500/40 text-indigo-400">
                <Bot size={16} class="animate-bounce" />
              </div>
              <div class="flex flex-col items-start max-w-md">
                <div class="flex items-center gap-2 mb-1 px-1">
                  <span class="font-bold text-indigo-400">Mesa de Especialistas</span>
                  <span class="text-[10px] text-indigo-400/80 font-mono">deliberando ronda...</span>
                </div>
                <div class="p-3 rounded-2xl rounded-tl-none bg-[var(--bg-card)] border border-indigo-500/30 text-[var(--text-primary)] shadow-sm flex items-center gap-3">
                  <span class="text-xs text-[var(--text-secondary)]">Analizando DoR, contratos y estimación</span>
                  <div class="flex items-center gap-1 shrink-0">
                    <span class="w-1.5 h-1.5 rounded-full bg-indigo-400 animate-bounce" style="animation-delay: 0ms"></span>
                    <span class="w-1.5 h-1.5 rounded-full bg-indigo-400 animate-bounce" style="animation-delay: 150ms"></span>
                    <span class="w-1.5 h-1.5 rounded-full bg-indigo-400 animate-bounce" style="animation-delay: 300ms"></span>
                  </div>
                </div>
              </div>
            </div>
          {/if}
        {/if}
      </div>

      {#if unseenCount > 0}
        <div class="relative">
          <button
            type="button"
            onclick={() => { unseenCount = 0; scrollToBottom(true); }}
            class="absolute -top-11 left-1/2 -translate-x-1/2 z-10 px-3 py-1.5 rounded-full bg-indigo-600 hover:bg-indigo-500 text-white text-[11px] font-bold shadow-lg cursor-pointer"
          >
            {unseenCount} {unseenCount === 1 ? 'mensaje nuevo' : 'mensajes nuevos'} ↓
          </button>
        </div>
      {/if}

      <!-- OAI-S1520: Chat Input Area con Textarea Auto-expandible -->
      {#if currentSession}
        <div class="relative p-3 border-t border-[var(--border-subtle)] bg-[var(--bg-card)] flex-shrink-0">
          <!-- Mention Autocomplete Floating Menu -->
          {#if isMentionMenuOpen && mentionableList.length > 0}
            <div class="absolute bottom-full left-3 mb-2 w-72 max-h-56 overflow-y-auto rounded-xl border border-[var(--border-bright)] bg-[var(--bg-card)] shadow-2xl z-50 p-1.5 divide-y divide-[var(--border-subtle)] animate-in fade-in zoom-in-95 duration-100">
              <div class="text-[10px] font-bold text-[var(--text-muted)] uppercase tracking-wider px-2.5 py-1">
                Mencionar Especialista (@)
              </div>
              <div class="py-1 space-y-0.5">
                {#each mentionableList as item, idx (item.id)}
                  <button
                    type="button"
                    onclick={() => insertMention(item.id)}
                    class="w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg text-xs font-semibold text-left transition-colors cursor-pointer {
                      idx === mentionIndex
                        ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold'
                        : 'text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)]'
                    }"
                  >
                    <div class="flex items-center gap-2 truncate">
                      <span class="w-5 h-5 rounded-md bg-[var(--bg-subtle)] flex items-center justify-center text-[10px] font-mono font-bold text-[var(--accent-cyan)] shrink-0">
                        @
                      </span>
                      <span class="truncate">{item.name}</span>
                    </div>
                    <span class="text-[9px] font-mono px-1.5 py-0.5 rounded bg-[var(--bg-subtle)] text-[var(--text-muted)] shrink-0">
                      {item.role}
                    </span>
                  </button>
                {/each}
              </div>
            </div>
          {/if}

          <form onsubmit={(e) => { e.preventDefault(); sendMessage(); }} class="flex flex-col gap-2">
            <div class="flex gap-2 items-end">
              <textarea
                bind:this={chatInputElement}
                bind:value={chatInput}
                oninput={handleChatInput}
                onkeydown={handleKeyDown}
                rows={1}
                placeholder="Escribe un mensaje o presiona @ para autocompletar menciones... (Enter para enviar, Shift+Enter para nueva línea)"
                class="flex-1 text-xs bg-[var(--bg-subtle)] text-[var(--text-primary)] placeholder-[var(--text-muted)] border border-[var(--border-subtle)] rounded-xl px-3.5 py-2.5 focus:outline-none focus:border-indigo-500 resize-none min-h-[42px] max-h-36 leading-relaxed"
              ></textarea>
              <button
                type="submit"
                disabled={!chatInput.trim()}
                class="px-4 py-2.5 rounded-xl bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-semibold disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer flex items-center gap-1.5 transition-colors shrink-0 shadow-xs h-[42px]"
                title="Enviar mensaje y disparar respuesta de los especialistas"
              >
                <Send size={14} />
                <span>Enviar</span>
              </button>
            </div>
            <div class="flex items-center justify-between text-[10px] text-[var(--text-muted)] px-1">
              <span>💡 Presiona <kbd class="px-1 py-0.5 rounded bg-[var(--bg-subtle)] border border-[var(--border-subtle)] font-mono">Enter</kbd> para enviar y auto-deliberar; <kbd class="px-1 py-0.5 rounded bg-[var(--bg-subtle)] border border-[var(--border-subtle)] font-mono">Shift+Enter</kbd> para salto de línea</span>
              <span>Usa <kbd class="px-1 py-0.5 rounded bg-[var(--bg-subtle)] border border-[var(--border-subtle)] font-mono">@</kbd> para taguear especialistas</span>
            </div>
          </form>
        </div>
      {/if}
    </section>

    <!-- Right Column: Proposed Story Drafts (Gate PO) -->
    <aside class="w-80 lg:w-96 flex flex-col flex-shrink-0 bg-[var(--bg-sidebar)] overflow-hidden">
      <div class="px-4 py-3 border-b border-[var(--border-subtle)] bg-[var(--bg-card)] flex items-center justify-between flex-shrink-0">
        <div class="flex items-center gap-2">
          <FileText size={16} class="text-indigo-400" />
          <h3 class="text-xs font-bold text-[var(--text-primary)]">Borradores de Historias (Gate PO)</h3>
        </div>
        <div class="flex items-center gap-1.5">
          <span class="text-[10px] font-mono px-2 py-0.5 rounded-full bg-[var(--bg-subtle)] text-[var(--text-muted)] border border-[var(--border-subtle)] font-bold">
            {drafts.length}
          </span>
          {#if currentSession && currentSession.status === 'active'}
            <button
              onclick={() => (isNewDraftModalOpen = true)}
              class="flex items-center gap-1 text-[11px] font-semibold px-2 py-1 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white shadow-xs transition-colors cursor-pointer"
              title="Crear borrador manualmente"
            >
              <Plus size={12} />
              <span>Nuevo</span>
            </button>
          {/if}
        </div>
      </div>

      <div class="flex-1 overflow-y-auto p-3 space-y-3">
        {#if drafts.length === 0}
          <div class="text-center text-[var(--text-muted)] py-12 px-4">
            <FileText size={32} class="mx-auto mb-2 opacity-40" />
            <p class="text-xs">Aún no se han propuesto borradores en esta sesión.</p>
            <p class="text-[11px] text-[var(--text-muted)] mt-1">
              Los agentes estructuran borradores automáticamente al identificar criterios DoR durante la discusión.
            </p>
          </div>
        {:else}
          {#each drafts as draft}
            {@const isPODraft = /(-po\b|\[po\b|product owner.*entregar|acción requerida del po)/i.test(`${draft.title} ${draft.description || ''}`)}
            <div class="p-3.5 rounded-xl bg-[var(--bg-card)] border shadow-xs flex flex-col gap-2.5 {
              isPODraft
                ? 'border-l-4 border-l-indigo-500 border-indigo-500/50 bg-indigo-950/15'
                : 'border-[var(--border-subtle)]'
            }">
              {#if isPODraft}
                <div class="px-2 py-0.5 rounded-md bg-indigo-500/20 border border-indigo-500/40 text-indigo-300 text-[9px] font-bold uppercase tracking-wider inline-flex items-center gap-1 self-start">
                  <span>👤</span>
                  <span>Tarea del Product Owner (PO)</span>
                </div>
              {/if}
              <div class="flex items-start justify-between gap-2">
                <h4 class="text-xs font-bold text-[var(--text-primary)] leading-snug">{draft.title}</h4>
                <span class="text-[10px] font-mono font-bold px-1.5 py-0.5 rounded bg-indigo-500/10 text-indigo-400 border border-indigo-500/20 flex-shrink-0">
                  {draft.suggested_story_points} SP
                </span>
              </div>

              {#if draft.description}
                <p class="text-[11px] text-[var(--text-secondary)] leading-relaxed">{draft.description}</p>
              {/if}

              {#if draft.acceptance_criteria}
                <div class="bg-[var(--bg-subtle)] p-2 rounded-lg border border-[var(--border-subtle)] text-[10px] text-[var(--text-muted)] whitespace-pre-wrap font-mono">
                  {draft.acceptance_criteria}
                </div>
              {/if}

              <!-- Status & Gate Actions -->
              <div class="pt-2 border-t border-[var(--border-subtle)]/60 flex items-center justify-between gap-2">
                <span class="text-[10px] uppercase font-bold px-2 py-0.5 rounded border {
                  draft.status === 'approved'
                    ? 'bg-emerald-500/10 text-emerald-400 border-emerald-500/30'
                    : draft.status === 'rejected'
                    ? 'bg-rose-500/10 text-rose-400 border-rose-500/30'
                    : 'bg-amber-500/10 text-amber-400 border-amber-500/30'
                }">
                  {draft.status === 'approved' ? '✓ Aprobada' : draft.status === 'rejected' ? '✗ Rechazada' : 'Borrador'}
                </span>

                {#if draft.status === 'draft'}
                  <div class="flex items-center gap-1.5">
                    <button
                      onclick={() => rejectDraft(draft.id)}
                      class="p-1.5 rounded-lg text-rose-400 hover:bg-rose-500/10 transition-colors cursor-pointer"
                      title="Rechazar propuesta"
                    >
                      <XCircle size={15} />
                    </button>
                    <button
                      use:requires={'product_owner'} onclick={() => approveDraft(draft.id)}
                      class="flex items-center gap-1 text-[11px] font-bold px-2.5 py-1 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white shadow-xs transition-colors cursor-pointer"
                      title="Aprobar e incorporar formalmente al Backlog"
                    >
                      <Check size={13} />
                      <span>Aprobar al Backlog</span>
                    </button>
                  </div>
                {/if}
              </div>
            </div>
          {/each}
        {/if}
      </div>
    </aside>
  </div>
</div>

<!-- Modal: Nueva Sesión de Refinamiento -->
{#if isNewSessionModalOpen}
  <div class="fixed inset-0 z-50 bg-black/60 backdrop-blur-xs flex items-center justify-center p-4">
    <div class="w-full max-w-md bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-2xl shadow-xl p-5 flex flex-col gap-4">
      <div class="flex items-center justify-between border-b border-[var(--border-subtle)] pb-3">
        <h3 class="text-sm font-bold text-[var(--text-primary)]">Nueva Sesión de Refinamiento</h3>
        <button onclick={() => (isNewSessionModalOpen = false)} class="text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer">
          <XCircle size={18} />
        </button>
      </div>

      <div class="space-y-3 text-xs">
        <div>
          <label class="font-semibold text-[var(--text-secondary)] block mb-1">Título de la Sesión *</label>
          <input
            type="text"
            bind:value={newSessionTitle}
            placeholder="ej. Refinamiento Sprint 11: Autenticación & Permisos"
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl px-3 py-2 text-[var(--text-primary)] focus:outline-none focus:border-indigo-500"
          />
        </div>

        <div>
          <label class="font-semibold text-[var(--text-secondary)] block mb-1">Alcance / Objetivo</label>
          <textarea
            bind:value={newSessionGoal}
            rows={2}
            placeholder="ej. Definir contratos de login con JWT, roles RBAC y criterios DoR..."
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl px-3 py-2 text-[var(--text-primary)] focus:outline-none focus:border-indigo-500 resize-none"
          ></textarea>
        </div>

        <div class="grid grid-cols-2 gap-3">
          <div>
            <label class="font-semibold text-[var(--text-secondary)] block mb-1">Presupuesto ($ USD)</label>
            <input
              type="number"
              step="0.10"
              bind:value={newSessionBudget}
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl px-3 py-2 text-[var(--text-primary)] focus:outline-none focus:border-indigo-500 font-mono"
            />
          </div>
          <div>
            <label class="font-semibold text-[var(--text-secondary)] block mb-1">Máx Turnos / Ronda</label>
            <input
              type="number"
              bind:value={newSessionMaxTurns}
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl px-3 py-2 text-[var(--text-primary)] focus:outline-none focus:border-indigo-500 font-mono"
            />
          </div>
        </div>
      </div>

      <div class="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
        <button
          onclick={() => (isNewSessionModalOpen = false)}
          class="px-3.5 py-1.5 rounded-xl text-xs font-semibold text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] cursor-pointer"
        >
          Cancelar
        </button>
        <button
          onclick={createSession}
          disabled={!newSessionTitle.trim()}
          class="px-4 py-1.5 rounded-xl text-xs font-semibold bg-indigo-600 hover:bg-indigo-500 text-white disabled:opacity-50 cursor-pointer shadow-xs"
        >
          Iniciar Mesa
        </button>
      </div>
    </div>
  </div>
{/if}

<!-- Modal: Agregar Participante -->
{#if isAddParticipantModalOpen}
  <div class="fixed inset-0 z-50 bg-black/60 backdrop-blur-xs flex items-center justify-center p-4">
    <div class="w-full max-w-sm bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-2xl shadow-xl p-5 flex flex-col gap-4">
      <div class="flex items-center justify-between border-b border-[var(--border-subtle)] pb-3">
        <h3 class="text-sm font-bold text-[var(--text-primary)]">Invitar Especialista a la Mesa</h3>
        <button onclick={() => (isAddParticipantModalOpen = false)} class="text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer">
          <XCircle size={18} />
        </button>
      </div>

      <div class="space-y-3 text-xs">
        <div>
          <label class="font-semibold text-[var(--text-secondary)] block mb-1">Seleccionar Agente Registrado</label>
          <select
            bind:value={selectedParticipantAgentId}
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl px-3 py-2 text-[var(--text-primary)] focus:outline-none focus:border-indigo-500 cursor-pointer"
          >
            <option value="">Selecciona un especialista...</option>
            {#each agents as a}
              <option value={a.id}>{a.name} ({a.role})</option>
            {/each}
          </select>
        </div>

        <div>
          <label class="font-semibold text-[var(--text-secondary)] block mb-1">Rol Operativo en la Sesión</label>
          <select
            bind:value={selectedParticipantRole}
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl px-3 py-2 text-[var(--text-primary)] focus:outline-none focus:border-indigo-500 cursor-pointer"
          >
            <option value="Scrum Master">Scrum Master (Facilitador & DoR)</option>
            <option value="Architect">Architect (Contratos, Riesgos & ADRs)</option>
            <option value="Tech Lead">Tech Lead (Factibilidad & Estimación)</option>
            <option value="QA Engineer">QA Engineer (Criterios de Aceptación & Tests)</option>
            <option value="Security Specialist">Security Specialist (Gobernanza & FinOps)</option>
          </select>
        </div>
      </div>

      <div class="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
        <button
          onclick={() => (isAddParticipantModalOpen = false)}
          class="px-3.5 py-1.5 rounded-xl text-xs font-semibold text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] cursor-pointer"
        >
          Cancelar
        </button>
        <button
          onclick={addParticipant}
          disabled={!selectedParticipantAgentId}
          class="px-4 py-1.5 rounded-xl text-xs font-semibold bg-indigo-600 hover:bg-indigo-500 text-white disabled:opacity-50 cursor-pointer shadow-xs"
        >
          Agregar a la Mesa
        </button>
      </div>
    </div>
  </div>
{/if}

<!-- Modal: Nuevo Borrador de Historia Manual -->
{#if isNewDraftModalOpen}
  <div class="fixed inset-0 z-50 bg-black/60 backdrop-blur-xs flex items-center justify-center p-4">
    <div class="w-full max-w-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-2xl shadow-xl p-5 flex flex-col gap-4">
      <div class="flex items-center justify-between border-b border-[var(--border-subtle)] pb-3">
        <div class="flex items-center gap-2">
          <FileText size={18} class="text-indigo-400" />
          <h3 class="text-sm font-bold text-[var(--text-primary)]">Nuevo Borrador de Historia</h3>
        </div>
        <button onclick={() => (isNewDraftModalOpen = false)} class="text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer">
          <XCircle size={18} />
        </button>
      </div>

      <div class="space-y-3 text-xs">
        <div>
          <label class="font-semibold text-[var(--text-secondary)] block mb-1">Título de la Historia *</label>
          <input
            type="text"
            bind:value={newDraftTitle}
            placeholder="ej. PROJ-12: Exportar reportes mensuales en CSV"
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl px-3 py-2 text-[var(--text-primary)] focus:outline-none focus:border-indigo-500"
          />
        </div>

        <div>
          <label class="font-semibold text-[var(--text-secondary)] block mb-1">Descripción</label>
          <textarea
            bind:value={newDraftDescription}
            rows={3}
            placeholder="Como miembro del equipo, requiero ver el nivel de combustible/batería..."
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl px-3 py-2 text-[var(--text-primary)] focus:outline-none focus:border-indigo-500 resize-none"
          ></textarea>
        </div>

        <div>
          <label class="font-semibold text-[var(--text-secondary)] block mb-1">Criterios de Aceptación (DoR)</label>
          <textarea
            bind:value={newDraftAcceptanceCriteria}
            rows={3}
            placeholder="1. Se muestra porcentaje en el pin del mapa.&#10;2. No se exponen comandos de apagado ni alertas."
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl px-3 py-2 text-[var(--text-primary)] focus:outline-none focus:border-indigo-500 font-mono text-[11px] resize-none"
          ></textarea>
        </div>

        <div>
          <label class="font-semibold text-[var(--text-secondary)] block mb-1">Story Points Estimados</label>
          <input
            type="number"
            min="1"
            max="13"
            bind:value={newDraftStoryPoints}
            class="w-24 bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl px-3 py-2 text-[var(--text-primary)] focus:outline-none focus:border-indigo-500 font-mono font-bold"
          />
        </div>
      </div>

      <div class="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
        <button
          onclick={() => (isNewDraftModalOpen = false)}
          class="px-3.5 py-1.5 rounded-xl text-xs font-semibold text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] cursor-pointer"
        >
          Cancelar
        </button>
        <button
          onclick={createManualDraft}
          disabled={!newDraftTitle.trim() || isSubmittingDraft}
          class="px-4 py-1.5 rounded-xl text-xs font-semibold bg-indigo-600 hover:bg-indigo-500 text-white disabled:opacity-50 cursor-pointer shadow-xs flex items-center gap-1.5"
        >
          {#if isSubmittingDraft}
            <RefreshCw size={13} class="animate-spin" />
          {:else}
            <Plus size={13} />
          {/if}
          <span>Guardar Borrador</span>
        </button>
      </div>
    </div>
  </div>
{/if}

<!-- Modal de Activación de Sprint con 1 Clic (Scrum Master) -->
{#if isSprintActivationModalOpen}
  <div class="fixed inset-0 z-50 bg-black/60 backdrop-blur-xs flex items-center justify-center p-4">
    <div class="bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-2xl p-5 max-w-md w-full shadow-2xl space-y-4">
      <div class="flex items-start justify-between">
        <div class="flex items-center gap-2.5">
          <div class="p-2 rounded-xl bg-emerald-500/15 border border-emerald-500/30 text-emerald-400">
            <Zap size={18} />
          </div>
          <div>
            <h3 class="text-sm font-bold text-[var(--text-primary)]">Inicializar y Activar Sprint</h3>
            <p class="text-[11px] text-[var(--text-muted)]">Facilitado por el Scrum Master</p>
          </div>
        </div>
        <button onclick={() => (isSprintActivationModalOpen = false)} class="text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer">
          <XCircle size={18} />
        </button>
      </div>

      <div class="p-3 rounded-xl bg-emerald-500/10 border border-emerald-500/20 text-xs text-emerald-300 leading-relaxed">
        No se detectó ningún sprint activo en el proyecto. El Scrum Master puede crear y activar de inmediato el siguiente sprint para albergar las historias acordadas en este refinamiento.
      </div>

      <div class="space-y-3 text-xs">
        <div>
          <label class="font-semibold text-[var(--text-secondary)] block mb-1">Nombre del Sprint *</label>
          <input
            type="text"
            bind:value={sprintToCreateName}
            placeholder="ej. Sprint 3: Arquitectura y Autonomía"
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl px-3 py-2 text-[var(--text-primary)] focus:outline-none focus:border-emerald-500 font-medium"
          />
        </div>

        <div>
          <label class="font-semibold text-[var(--text-secondary)] block mb-1">Meta del Sprint (Goal)</label>
          <textarea
            bind:value={sprintToCreateGoal}
            rows={2}
            placeholder="ej. Desplegar servicios base y habilitar integración reactiva de webhooks"
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-xl px-3 py-2 text-[var(--text-primary)] focus:outline-none focus:border-emerald-500 resize-none text-xs"
          ></textarea>
        </div>
      </div>

      <div class="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
        <button
          onclick={() => (isSprintActivationModalOpen = false)}
          disabled={isCreatingSprint}
          class="px-3.5 py-1.5 rounded-xl text-xs font-semibold text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] cursor-pointer disabled:opacity-50"
        >
          Cancelar
        </button>
        <button
          use:requires={'product_owner'} onclick={handleCreateAndActivateSprintFromSM}
          disabled={!sprintToCreateName.trim() || isCreatingSprint}
          class="px-4 py-2 rounded-xl text-xs font-semibold bg-emerald-600 hover:bg-emerald-500 text-white disabled:opacity-50 cursor-pointer shadow-xs flex items-center gap-1.5"
        >
          {#if isCreatingSprint}
            <RefreshCw size={14} class="animate-spin" />
            <span>Activando y Aplicando...</span>
          {:else}
            <Zap size={14} />
            <span>Crear, Activar y Aplicar (1-Clic)</span>
          {/if}
        </button>
      </div>
    </div>
  </div>
{/if}
