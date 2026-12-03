<script lang="ts">
  import {
    BookOpen,
    Search,
    X,
    Sparkles,
    Bot,
    FolderKanban,
    ListTodo,
    Kanban,
    Play,
    ShieldCheck,
    DollarSign,
    Settings,
    Copy,
    Check,
    ArrowRight,
    Terminal,
    Layers,
    ChevronRight,
    HelpCircle,
    Cpu,
    GitBranch,
    FileText,
    MessagesSquare
  } from 'lucide-svelte';

  interface Props {
    onNavigate?: (view: string) => void;
  }

  let { onNavigate }: Props = $props();

  let searchQuery = $state('');
  let activeChapter = $state<'intro' | 'start' | 'project' | 'agents' | 'refinement' | 'backlog' | 'runner' | 'qa' | 'finops' | 'faq'>('intro');
  let copiedId = $state<string | null>(null);

  function copyText(id: string, text: string) {
    if (typeof navigator !== 'undefined' && navigator.clipboard) {
      navigator.clipboard.writeText(text);
      copiedId = id;
      setTimeout(() => (copiedId = null), 2000);
    }
  }

  const chapters = [
    { id: 'intro', title: '1. Introducción & Filosofía', icon: BookOpen },
    { id: 'start', title: '2. Arranque del Servidor', icon: Terminal },
    { id: 'project', title: '3. Crear un Nuevo Proyecto', icon: FolderKanban },
    { id: 'agents', title: '4. Agentes: Roles, Factory & Studio', icon: Bot },
    { id: 'refinement', title: '5. Refinamiento Asistido', icon: MessagesSquare },
    { id: 'backlog', title: '6. Backlog, Épicas & Sprints', icon: ListTodo },
    { id: 'runner', title: '7. Runner & Ejecución Autónoma', icon: Play },
    { id: 'qa', title: '8. Auditoría EGM QA & PO Gate', icon: ShieldCheck },
    { id: 'finops', title: '9. FinOps, Costos & Tokens', icon: DollarSign },
    { id: 'faq', title: '10. FAQ & Casos Prácticos', icon: HelpCircle }
  ];

  const filteredChapters = $derived(
    chapters.filter(ch => {
      if (!searchQuery.trim()) return true;
      const q = searchQuery.toLowerCase().trim();
      return ch.title.toLowerCase().includes(q) || ch.id.includes(q);
    })
  );
</script>

<div class="flex-1 flex flex-col min-h-0 select-none overflow-y-auto pr-1 space-y-4">
  <!-- Header Bar -->
  <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)] flex-wrap gap-3">
    <div>
      <div class="flex items-center gap-2">
        <BookOpen size={20} class="text-[var(--accent-cyan)]" />
        <h2 class="text-base font-bold text-[var(--text-primary)]">Manual de Usuario & Guía de Inicio Rápido</h2>
        <span class="text-[10px] font-mono px-2 py-0.5 rounded-full bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold border border-[var(--border-subtle)]">
          v1.0 • Guía Integral
        </span>
      </div>
      <p class="text-xs text-[var(--text-muted)] mt-0.5">
        Aprende a instalar, configurar y gobernar equipos de agentes de IA autónomos con Scrum riguroso, 100% desde la interfaz web.
      </p>
    </div>

    <!-- Search Input -->
    <div class="relative w-full sm:w-72">
      <Search size={14} class="absolute left-3 top-1/2 -translate-y-1/2 text-[var(--text-muted)]" />
      <input
        type="text"
        bind:value={searchQuery}
        placeholder="Buscar en el manual (ej: Factory, Git, DoR)..."
        class="w-full pl-8.5 pr-8 py-1.5 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] focus:border-[var(--accent-cyan)] focus:outline-none text-xs text-[var(--text-primary)] placeholder-[var(--text-muted)] transition-colors shadow-xs"
      />
      {#if searchQuery}
        <button
          onclick={() => (searchQuery = '')}
          class="absolute right-2.5 top-1/2 -translate-y-1/2 text-[var(--text-muted)] hover:text-[var(--text-primary)] p-0.5 cursor-pointer"
          title="Limpiar búsqueda"
        >
          <X size={12} />
        </button>
      {/if}
    </div>
  </div>

  <!-- Main 2-Column Manual Layout -->
  <div class="flex-1 flex flex-col md:flex-row gap-4 min-h-0">
    <!-- Left Navigation Bar (TOC) -->
    <aside class="w-full md:w-64 flex-shrink-0 flex flex-col gap-1 rounded-2xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-2 shadow-xs overflow-y-auto max-h-[80vh]">
      <div class="text-[11px] font-bold text-[var(--text-muted)] px-2.5 py-1.5 uppercase tracking-wider">
        Capítulos del Manual
      </div>
      {#each filteredChapters as ch}
        {@const Icon = ch.icon}
        {@const isActive = activeChapter === ch.id}
        <button
          onclick={() => (activeChapter = ch.id as any)}
          class="flex items-center justify-between px-3 py-2 rounded-xl text-xs font-semibold transition-all cursor-pointer text-left {isActive
            ? 'bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] font-bold border border-[var(--card-id-color)]/30 shadow-2xs'
            : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] border border-transparent'}"
        >
          <div class="flex items-center gap-2 min-w-0">
            <Icon size={14} class="flex-shrink-0 {isActive ? 'text-[var(--card-id-color)]' : 'text-[var(--text-muted)]'}" />
            <span class="truncate">{ch.title}</span>
          </div>
          <ChevronRight size={12} class="opacity-40 flex-shrink-0" />
        </button>
      {/each}
    </aside>

    <!-- Right Content Area -->
    <main class="flex-1 rounded-2xl bg-[var(--bg-card)] border border-[var(--border-subtle)] p-5 shadow-xs overflow-y-auto max-h-[80vh] space-y-6 text-xs text-[var(--text-secondary)] leading-relaxed">
      
      <!-- CHAPTER 1: INTRODUCCIÓN -->
      {#if activeChapter === 'intro'}
        <div class="space-y-4">
          <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)]">
            <h3 class="text-base font-bold text-[var(--text-primary)] flex items-center gap-2">
              <BookOpen size={18} class="text-[var(--accent-cyan)]" />
              <span>1. Introducción & Filosofía de OrqestrAI</span>
            </h3>
          </div>

          <p>
            <strong>OrqestrAI</strong> es un espacio de trabajo de ingeniería de software autónomo y autocontenido. A diferencia de las herramientas que dependen de múltiples microservicios pesados o extensiones fragmentadas, OrqestrAI opera como un <strong>único binario compilado en Rust</strong> con base de datos <strong>SQLite en modo WAL</strong> (Write-Ahead Logging) y una interfaz reactiva embebida en <strong>Svelte 5</strong>.
          </p>

          <div class="grid grid-cols-1 sm:grid-cols-3 gap-3 pt-1">
            <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
              <div class="font-bold text-[var(--text-primary)] mb-1">🎯 Dogfooding Scrum</div>
              <p class="text-[11px] text-[var(--text-muted)]">
                Todo el ciclo de vida del software está gobernado por Sprints, Historias de Usuario estimadas en Story Points (SP) y criterios de aceptación verificables.
              </p>
            </div>
            <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
              <div class="font-bold text-[var(--text-primary)] mb-1">🛡️ Auditoría Ciega EGM</div>
              <p class="text-[11px] text-[var(--text-muted)]">
                Ninguna historia se marca como terminada sin una verificación técnica independiente realizada por un agente auditor que evalúa Definition of Done (DoD).
              </p>
            </div>
            <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
              <div class="font-bold text-[var(--text-primary)] mb-1">💰 FinOps en Tiempo Real</div>
              <p class="text-[11px] text-[var(--text-muted)]">
                Monitoreo estricto de tokens de prompt, tokens de respuesta y costos en USD con presupuestos máximos por sprint para evitar consumos inesperados.
              </p>
            </div>
          </div>

          <div class="p-3.5 rounded-xl bg-cyan-500/10 border border-cyan-500/30 text-[var(--text-primary)]">
            <span class="font-bold text-cyan-400">💡 Principio Central:</span>
            <span class="ml-1 text-[11px]">
              Los agentes de IA son ejecutores de alta velocidad, pero la visión, priorización y control del alcance permanecen bajo la supervisión y aprobación del Product Owner (PO) humano.
            </span>
          </div>
        </div>

      <!-- CHAPTER 2: ARRANQUE -->
      {:else if activeChapter === 'start'}
        <div class="space-y-4">
          <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)]">
            <h3 class="text-base font-bold text-[var(--text-primary)] flex items-center gap-2">
              <Terminal size={18} class="text-[var(--accent-cyan)]" />
              <span>2. Instalación y Arranque del Servidor</span>
            </h3>
          </div>

          <p>
            Para comenzar con una instalación totalmente limpia desde cero, solo requieres el binario de OrqestrAI. La terminal se utiliza <strong>únicamente una vez</strong> para iniciar el proceso de segundo plano; todas las interacciones subsiguientes ocurren desde el navegador web.
          </p>

          <div class="space-y-2">
            <div class="font-bold text-[var(--text-primary)]">Paso 1: Iniciar el servidor</div>
            <div class="relative p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] font-mono text-[11px] text-emerald-400">
              <code>./orqestrai serve --port 3000</code>
              <button
                onclick={() => copyText('start-cmd', './orqestrai serve --port 3000')}
                class="absolute right-2.5 top-1/2 -translate-y-1/2 p-1.5 rounded-lg bg-[var(--bg-card)] hover:bg-[var(--bg-card-hover)] border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
                title="Copiar comando"
              >
                {#if copiedId === 'start-cmd'}
                  <Check size={12} class="text-emerald-400" />
                {:else}
                  <Copy size={12} />
                {/if}
              </button>
            </div>
          </div>

          <div class="space-y-2">
            <div class="font-bold text-[var(--text-primary)]">Paso 2: Acceder a la consola web</div>
            <p>
              Abre tu navegador en <a href="http://localhost:3000" target="_blank" class="text-[var(--card-id-color)] font-bold underline">http://localhost:3000</a>. En el primer arranque, la aplicación inicializa automáticamente el archivo SQLite WAL local (<code>orqestrai.db</code>) y aplica las migraciones relacionales sin requerir configuración manual.
            </p>
          </div>

          <div class="space-y-2">
            <div class="font-bold text-[var(--text-primary)]">Paso 3: Configurar API Keys de Proveedores</div>
            <p>
              Ve a la sección <strong>Settings</strong> en la barra lateral izquierda. Allí podrás configurar tus credenciales de modelos LLM:
            </p>
            <ul class="list-disc pl-5 space-y-1 text-[11px] text-[var(--text-muted)]">
              <li><strong>Google Gemini:</strong> Recomendado para alta velocidad (Gemini 2.0 Flash / Pro).</li>
              <li><strong>Anthropic:</strong> Claude 3.5 Sonnet para razonamiento profundo y arquitectura.</li>
              <li><strong>OpenAI:</strong> GPT-4o para tareas generales de código.</li>
              <li><strong>Ollama Local:</strong> Modelos locales (DeepSeek-R1, Qwen 2.5, Llama 3) para ejecución 100% offline y gratuita.</li>
            </ul>
          </div>
        </div>

      <!-- CHAPTER 3: CREAR PROYECTO -->
      {:else if activeChapter === 'project'}
        <div class="space-y-4">
          <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)]">
            <h3 class="text-base font-bold text-[var(--text-primary)] flex items-center gap-2">
              <FolderKanban size={18} class="text-[var(--accent-cyan)]" />
              <span>3. Crear y Configurar un Nuevo Proyecto</span>
            </h3>
            {#if onNavigate}
              <button
                onclick={() => onNavigate('projects')}
                class="flex items-center gap-1.5 px-3 py-1.5 rounded-xl btn-primary text-xs font-bold cursor-pointer"
              >
                <span>Ir a Proyectos</span>
                <ArrowRight size={13} />
              </button>
            {/if}
          </div>

          <p>
            En OrqestrAI puedes gestionar múltiples iniciativas independientes. Cada proyecto tiene sus propias épicas, historias, sprints, presupuesto FinOps y equipo de agentes asignados.
          </p>

          <div class="space-y-3">
            <div class="font-bold text-[var(--text-primary)]">Pasos para crear un proyecto desde el frontal:</div>
            <ol class="list-decimal pl-5 space-y-2">
              <li>
                Haz clic en <strong>Projects</strong> en la barra lateral izquierda.
              </li>
              <li>
                Pulsa el botón superior <strong>"+ Nuevo Proyecto"</strong>.
              </li>
              <li>
                Completa el formulario:
                <ul class="list-disc pl-5 mt-1 space-y-0.5 text-[11px] text-[var(--text-muted)]">
                  <li><strong>Nombre del Proyecto:</strong> ej. <em>"E-Commerce Microservices"</em> o <em>"Mobile FinTech App"</em>.</li>
                  <li><strong>Descripción:</strong> Alcance estratégico y objetivos principales.</li>
                  <li><strong>Metodología:</strong> Selecciona <em>Scrum</em> (iterativo por sprints) o <em>Kanban</em> (flujo continuo).</li>
                </ul>
              </li>
              <li>
                Haz clic en <strong>"Crear Proyecto"</strong>.
              </li>
            </ol>
          </div>

          <div class="p-3.5 rounded-xl bg-emerald-500/10 border border-emerald-500/30">
            <div class="font-bold text-emerald-400 mb-0.5">🚀 Inicialización Automática:</div>
            <p class="text-[11px]">
              Al crear un proyecto nuevo, OrqestrAI genera automáticamente el <strong>Sprint 1: Kickoff & Base Setup</strong> con una capacidad base de 30 Story Points para que puedas comenzar a planificar sin pasos intermedios.
            </p>
          </div>
        </div>

      <!-- CHAPTER 4: AGENTES & ROLES -->
      {:else if activeChapter === 'agents'}
        <div class="space-y-4">
          <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)]">
            <h3 class="text-base font-bold text-[var(--text-primary)] flex items-center gap-2">
              <Bot size={18} class="text-[var(--accent-cyan)]" />
              <span>4. Creación y Roles de Agentes (Factory, Studio y Registro)</span>
            </h3>
            {#if onNavigate}
              <button
                onclick={() => onNavigate('agents')}
                class="flex items-center gap-1.5 px-3 py-1.5 rounded-xl btn-primary text-xs font-bold cursor-pointer"
              >
                <span>Ir a Agentes</span>
                <ArrowRight size={13} />
              </button>
            {/if}
          </div>

          <p>
            OrqestrAI ofrece tres formas complementarias para crear y afinar a tus especialistas virtuales:
          </p>

          <div class="grid grid-cols-1 md:grid-cols-3 gap-3">
            <div class="p-3.5 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] space-y-2">
              <div class="flex items-center gap-1.5 font-bold text-[var(--text-primary)]">
                <Sparkles size={15} class="text-amber-400" />
                <span>1. Agent Factory</span>
              </div>
              <p class="text-[11px] text-[var(--text-muted)]">
                <strong>Diseño conversacional por IA:</strong> Solo escribe qué especialista necesitas en lenguaje natural (ej. <em>"Necesito un auditor de seguridad para APIs en Rust"</em>). La Factory te hará preguntas de refinamiento y materializará el agente con sus capacidades y prompt optimizado.
              </p>
            </div>

            <div class="p-3.5 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] space-y-2">
              <div class="flex items-center gap-1.5 font-bold text-[var(--text-primary)]">
                <Cpu size={15} class="text-[var(--accent-cyan)]" />
                <span>2. Agent Studio</span>
              </div>
              <p class="text-[11px] text-[var(--text-muted)]">
                <strong>Ingeniería y certificación:</strong> Permite editar el prompt del agente, gestionar sus capacidades declaradas, ejecutar suites de evaluación adversarial en sandbox y comparar cambios con Visual Diff antes de publicar versiones (v1, v2).
              </p>
            </div>

            <div class="p-3.5 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] space-y-2">
              <div class="flex items-center gap-1.5 font-bold text-[var(--text-primary)]">
                <Bot size={15} class="text-purple-400" />
                <span>3. Registro Rápido</span>
              </div>
              <p class="text-[11px] text-[var(--text-muted)]">
                <strong>Formulario directo:</strong> Para usuarios que ya tienen su prompt base listo y desean registrar un agente en 10 segundos asignándole proveedor, modelo y rol.
              </p>
            </div>
          </div>

          <div class="space-y-2 pt-2">
            <div class="font-bold text-[var(--text-primary)]">Roles Recomendados para un Equipo Scrum Ágil:</div>
            <div class="space-y-1.5 text-[11px]">
              <div class="p-2 rounded-lg bg-[var(--bg-subtle)] flex items-center justify-between">
                <div><span class="font-bold text-cyan-400">developer</span> (Fullstack / Backend / Frontend): Implementa historias, escribe código y crea ramas Git.</div>
                <span class="font-mono text-[9px] text-[var(--text-muted)]">gemini-2.0-flash</span>
              </div>
              <div class="p-2 rounded-lg bg-[var(--bg-subtle)] flex items-center justify-between">
                <div><span class="font-bold text-purple-400">qa</span> (Quality Assurance Auditor): Verifica que los criterios de aceptación y DoD se cumplan.</div>
                <span class="font-mono text-[9px] text-[var(--text-muted)]">claude-3-5-sonnet</span>
              </div>
              <div class="p-2 rounded-lg bg-[var(--bg-subtle)] flex items-center justify-between">
                <div><span class="font-bold text-amber-400">architect</span> (Software Architect): Diseña contratos de datos, ADRs y límites de módulos.</div>
                <span class="font-mono text-[9px] text-[var(--text-muted)]">claude-3-5-sonnet</span>
              </div>
              <div class="p-2 rounded-lg bg-[var(--bg-subtle)] flex items-center justify-between">
                <div><span class="font-bold text-emerald-400">scrum_master</span> / <span class="font-bold text-blue-400">tech_lead</span>: Descompone historias, modera el refinamiento y equilibra capacidades.</div>
                <span class="font-mono text-[9px] text-[var(--text-muted)]">gemini-2.0-flash</span>
              </div>
            </div>
          </div>
        </div>

      <!-- CHAPTER 5: REFINAMIENTO ASISTIDO -->
      {:else if activeChapter === 'refinement'}
        <div class="space-y-4">
          <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)]">
            <h3 class="text-base font-bold text-[var(--text-primary)] flex items-center gap-2">
              <MessagesSquare size={18} class="text-[var(--accent-cyan)]" />
              <span>5. Refinement Studio (Mesa Redonda con Agentes)</span>
            </h3>
            {#if onNavigate}
              <button
                onclick={() => onNavigate('refinement')}
                class="flex items-center gap-1.5 px-3 py-1.5 rounded-xl btn-primary text-xs font-bold cursor-pointer"
              >
                <span>Ir a Refinement Studio</span>
                <ArrowRight size={13} />
              </button>
            {/if}
          </div>

          <p>
            El <strong>Refinement Studio</strong> permite sentar a tus agentes en una mesa de debate interactiva para convertir una idea abstracta en historias de usuario técnicas listas para desarrollo (cumpliendo con la Definition of Ready).
          </p>

          <div class="space-y-3">
            <div class="font-bold text-[var(--text-primary)]">Flujo de Trabajo Típico:</div>
            <ol class="list-decimal pl-5 space-y-2">
              <li>
                Crea una sesión de refinamiento con un objetivo (ej: <em>"Diseñar arquitectura de autenticación OAuth2 con tokens JWT rotativos"</em>).
              </li>
              <li>
                Invita a los participantes: por ejemplo, al <strong>Arquitecto</strong>, al <strong>Desarrollador</strong> y al <strong>QA</strong>.
              </li>
              <li>
                Escribe un mensaje o activa el <strong>"Ejecutar Turno de Agentes"</strong>: los agentes discutirán entre sí, contrastarán opiniones y formularán <strong>Borradores de Historias de Usuario</strong> con Story Points sugeridos.
              </li>
              <li>
                <strong>Aprobación con 1 Clic:</strong> Como PO, revisas el borrador generado en el panel lateral y pulsas <em>"Aprobar Historia"</em>. La historia se crea de inmediato y se deposita en el Product Backlog.
              </li>
            </ol>
          </div>
        </div>

      <!-- CHAPTER 6: BACKLOG & SPRINTS -->
      {:else if activeChapter === 'backlog'}
        <div class="space-y-4">
          <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)]">
            <h3 class="text-base font-bold text-[var(--text-primary)] flex items-center gap-2">
              <ListTodo size={18} class="text-[var(--accent-cyan)]" />
              <span>6. Backlog, Épicas & Planificación de Sprints</span>
            </h3>
            {#if onNavigate}
              <button
                onclick={() => onNavigate('backlog')}
                class="flex items-center gap-1.5 px-3 py-1.5 rounded-xl btn-primary text-xs font-bold cursor-pointer"
              >
                <span>Ir al Backlog</span>
                <ArrowRight size={13} />
              </button>
            {/if}
          </div>

          <p>
            La vista <strong>Backlog & Épicas</strong> es el centro de control del Product Owner para planificar el trabajo y evitar la sobrecarga del equipo.
          </p>

          <div class="space-y-3">
            <div class="font-bold text-[var(--text-primary)]">Funcionalidades Clave del Planificador:</div>
            <ul class="list-disc pl-5 space-y-2 text-[11px]">
              <li>
                <strong>Drag & Drop Nativo y Botones Rápidos:</strong> Puedes arrastrar cualquier historia desde el Product Backlog al contenedor del Sprint Activo superior (o hacer clic en <em>"Al Sprint"</em> / <em>"A Backlog"</em>).
              </li>
              <li>
                <strong>Barra de Capacidad en Tiempo Real:</strong> Muestra los Story Points comprometidos frente a la capacidad máxima del sprint (ej: 24 / 30 SP). Si te pasas, la barra se tiñe de rojo alertando sobrecarga.
              </li>
              <li>
                <strong>Filtros Multidimensionales:</strong> Usa la barra de búsqueda para filtrar por texto en título, descripción, etiquetas o ID, y utiliza las píldoras de estado (<em>Backlog, Ready, In Progress, Review, QA, Done</em>).
              </li>
              <li>
                <strong>Limpieza Automática de Historias Terminadas:</strong> Para mantener la vista despejada, las historias completadas de sprints anteriores se ocultan automáticamente. Puedes alternar su visibilidad con el botón de ojo (<em>"N terminadas ocultas"</em>).
              </li>
            </ul>
          </div>
        </div>

      <!-- CHAPTER 7: RUNNER & EJECUCIÓN -->
      {:else if activeChapter === 'runner'}
        <div class="space-y-4">
          <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)]">
            <h3 class="text-base font-bold text-[var(--text-primary)] flex items-center gap-2">
              <Play size={18} class="text-[var(--accent-cyan)]" />
              <span>7. Runner de Agentes & Ejecución de Tareas</span>
            </h3>
            {#if onNavigate}
              <button
                onclick={() => onNavigate('board')}
                class="flex items-center gap-1.5 px-3 py-1.5 rounded-xl btn-primary text-xs font-bold cursor-pointer"
              >
                <span>Ir al Sprint Board</span>
                <ArrowRight size={13} />
              </button>
            {/if}
          </div>

          <p>
            Cuando una historia está en estado <strong>Ready</strong> o <strong>In Progress</strong>, puedes delegarle su desarrollo a un agente autónomo directamente desde su modal de detalle.
          </p>

          <div class="space-y-3">
            <div class="font-bold text-[var(--text-primary)]">Cómo ejecutar una historia con un agente:</div>
            <ol class="list-decimal pl-5 space-y-2">
              <li>Haz clic en la tarjeta de cualquier historia en el <strong>Sprint Board</strong> o <strong>Backlog</strong>.</li>
              <li>Entra a la pestaña <strong>"Runner de Agentes"</strong>.</li>
              <li>Selecciona el Proveedor (ej. Google Gemini) y el Agente asignado.</li>
              <li>(Opcional) Agrega instrucciones de ejecución adicionales en el cuadro de texto.</li>
              <li>Pulsa <strong>"Iniciar Ejecución"</strong>.</li>
            </ol>
          </div>

          <div class="p-3.5 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] space-y-2">
            <div class="font-bold text-[var(--text-primary)]">¿Qué sucede durante la ejecución?</div>
            <ul class="list-disc pl-5 space-y-1 text-[11px] text-[var(--text-muted)]">
              <li>El agente lee el contexto del proyecto, la descripción y los criterios de aceptación.</li>
              <li>Crea automáticamente una rama Git aislada (ej. <code>feature/OAI-01-drag-drop</code>).</li>
              <li>Genera los commits semánticos correspondientes.</li>
              <li>Registra el consumo exacto de tokens (prompt, completion) y coste financiero en SQLite WAL.</li>
              <li>Mueve automáticamente el estado de la historia a <strong>QA / Review</strong> para su verificación.</li>
            </ul>
          </div>
        </div>

      <!-- CHAPTER 8: AUDITORÍA QA EGM -->
      {:else if activeChapter === 'qa'}
        <div class="space-y-4">
          <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)]">
            <h3 class="text-base font-bold text-[var(--text-primary)] flex items-center gap-2">
              <ShieldCheck size={18} class="text-[var(--accent-cyan)]" />
              <span>8. Auditoría Imparcial EGM QA & Aprobación de PO</span>
            </h3>
            {#if onNavigate}
              <button
                onclick={() => onNavigate('reviews')}
                class="flex items-center gap-1.5 px-3 py-1.5 rounded-xl btn-primary text-xs font-bold cursor-pointer"
              >
                <span>Ir a Reviews & EGM</span>
                <ArrowRight size={13} />
              </button>
            {/if}
          </div>

          <p>
            Para garantizar que los agentes no den por terminadas tareas a medias o con errores, OrqestrAI implementa el protocolo de <strong>Auditoría Ciega EGM</strong> (Empirical Goldfish Method):
          </p>

          <div class="space-y-3">
            <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] space-y-2">
              <div class="font-bold text-[var(--text-primary)]">1. Ejecución de la Auditoría</div>
              <p class="text-[11px]">
                En el modal de la historia o desde la vista <strong>Reviews & EGM</strong>, pulsa <strong>"Ejecutar Auditoría EGM"</strong>. Un agente auditor especializado inspecciona el código sin prejuicios, verificando:
              </p>
              <ul class="list-disc pl-5 space-y-0.5 text-[11px] text-[var(--text-muted)]">
                <li>Definition of Done (DoD).</li>
                <li>Cumplimiento exhaustivo de cada criterio de aceptación declarado.</li>
                <li>Presencia y ejecución limpia de pruebas unitarias.</li>
                <li>Ausencia de regresiones o archivos huérfanos.</li>
              </ul>
            </div>

            <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] space-y-2">
              <div class="font-bold text-[var(--text-primary)]">2. Dictamen y Puerta del PO</div>
              <p class="text-[11px]">
                Si la auditoría es <strong>APROBADA</strong>, el Product Owner puede dar el visto bueno final con el botón <em>"Aprobar y Marcar como Hecha"</em>. Si es <strong>RECHAZADA</strong>, la historia retorna a <em>In Progress</em> con el informe detallado de deficiencias para que el agente desarrollador las corrija.
              </p>
            </div>

            <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] space-y-2">
              <div class="font-bold text-[var(--text-primary)]">3. Publicación de Pull Request en GitHub</div>
              <p class="text-[11px]">
                Si configuraste tu GitHub PAT en Settings, puedes pulsar <strong>"Abrir Draft PR en GitHub"</strong> para enviar la rama a tu repositorio remoto de forma inmediata.
              </p>
            </div>
          </div>
        </div>

      <!-- CHAPTER 9: FINOPS -->
      {:else if activeChapter === 'finops'}
        <div class="space-y-4">
          <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)]">
            <h3 class="text-base font-bold text-[var(--text-primary)] flex items-center gap-2">
              <DollarSign size={18} class="text-[var(--accent-cyan)]" />
              <span>9. FinOps, Monitoreo de Tokens y Control de Costes</span>
            </h3>
            {#if onNavigate}
              <button
                onclick={() => onNavigate('costs')}
                class="flex items-center gap-1.5 px-3 py-1.5 rounded-xl btn-primary text-xs font-bold cursor-pointer"
              >
                <span>Ir a FinOps Dashboard</span>
                <ArrowRight size={13} />
              </button>
            {/if}
          </div>

          <p>
            Cada interacción con un modelo de lenguaje cuesta dinero y tiempo. OrqestrAI registra métricas atómicas para que nunca pierdas visibilidad sobre el gasto:
          </p>

          <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
              <div class="font-bold text-[var(--text-primary)] mb-1">📊 Desglose Multidimensional</div>
              <p class="text-[11px] text-[var(--text-muted)]">
                Consulta el gasto total en USD y tokens consumidos desagregados por <strong>Modelo</strong> (ej. Gemini vs Claude), por <strong>Agente</strong> y por <strong>Fase</strong> (Refinamiento, Implementación o Auditoría).
              </p>
            </div>

            <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
              <div class="font-bold text-[var(--text-primary)] mb-1">🛑 Presupuesto Máximo por Sprint</div>
              <p class="text-[11px] text-[var(--text-muted)]">
                En el modal de gestión de sprint puedes definir un <code>max_tokens_budget</code>. Si las ejecuciones alcanzan dicho tope, el sistema suspende los runners automáticos para evitar sorpresas financieras.
              </p>
            </div>
          </div>
        </div>

      <!-- CHAPTER 10: FAQ -->
      {:else if activeChapter === 'faq'}
        <div class="space-y-4">
          <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)]">
            <h3 class="text-base font-bold text-[var(--text-primary)] flex items-center gap-2">
              <HelpCircle size={18} class="text-[var(--accent-cyan)]" />
              <span>10. Preguntas Frecuentes (FAQ) & Solución de Problemas</span>
            </h3>
          </div>

          <div class="space-y-3">
            <div class="p-3.5 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] space-y-1.5">
              <div class="font-bold text-[var(--text-primary)]">¿Puedo usar OrqestrAI completamente gratis sin pagar APIs de IA?</div>
              <p class="text-[11px] text-[var(--text-muted)]">
                <strong>Sí.</strong> Puedes instalar <a href="https://ollama.ai" target="_blank" class="underline text-[var(--card-id-color)]">Ollama</a> de forma local y conectar modelos gratuitos de código abierto como DeepSeek-R1 o Qwen 2.5 seleccionando el proveedor <em>"Ollama / DeepSeek Local"</em> en Settings.
              </p>
            </div>

            <div class="p-3.5 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] space-y-1.5">
              <div class="font-bold text-[var(--text-primary)]">¿Por qué una historia me aparece como "⚠️ Sin asignar"?</div>
              <p class="text-[11px] text-[var(--text-muted)]">
                Por las reglas estrictas de Scrum implementadas en OrqestrAI, ninguna tarea en desarrollo (<em>In Progress</em>) puede carecer de responsable. Si esto sucede, asigna un agente desde el desplegable de la tarjeta o al editar la historia.
              </p>
            </div>

            <div class="p-3.5 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] space-y-1.5">
              <div class="font-bold text-[var(--text-primary)]">¿Dónde se guardan mis datos y código?</div>
              <p class="text-[11px] text-[var(--text-muted)]">
                Todos tus proyectos, agentes, historias y decisiones se almacenan localmente en el archivo <code>orqestrai.db</code> en la raíz del proyecto. No se envía ningún dato a servidores externos salvo las llamadas de inferencia a los proveedores LLM configurados.
              </p>
            </div>

            <div class="p-3.5 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] space-y-1.5">
              <div class="font-bold text-[var(--text-primary)]">¿Cómo cierro un Sprint para calcular mi velocidad de equipo?</div>
              <p class="text-[11px] text-[var(--text-muted)]">
                Ve a <strong>Backlog & Épicas</strong>, haz clic en <em>"Gestionar Sprints"</em> y en el sprint activo pulsa <em>"Cerrar Sprint"</em>. El sistema calculará automáticamente la velocidad final (Velocity SP) acumulada de historias completadas y te permitirá iniciar el siguiente ciclo.
              </p>
            </div>
          </div>
        </div>
      {/if}

    </main>
  </div>
</div>
