<script lang="ts">
  import { requires } from '../../auth.svelte';
  import { Settings, Database, Cpu, HardDrive, Palette, Check, Key, Bot, ShieldCheck, Terminal, Eye, EyeOff, Save, ExternalLink, GitBranch, GitPullRequest, Lock } from 'lucide-svelte';

  interface Props {
    currentTheme: string;
    projectId?: string;
    onThemeChange: (themeId: string) => void;
  }

  let { currentTheme, projectId = '', onThemeChange }: Props = $props();

  const themes = [
    { id: 'theme-deep', label: 'Deep Dark', desc: 'Oscuro profundo con acentos cian y alto contraste', preview: 'bg-slate-900 border-cyan-500' },
    { id: 'theme-midnight', label: 'Midnight OLED', desc: 'Negro puro 100% con contraste optimizado para pantallas OLED', preview: 'bg-black border-cyan-400' },
    { id: 'theme-slate', label: 'Nordic Slate', desc: 'Semi-oscuro azul nórdico con tonalidades frías equilibradas', preview: 'bg-slate-800 border-cyan-400' },
    { id: 'theme-sand', label: 'Warm Sand', desc: 'Semi-claro relajante estilo solarizado y descanso visual', preview: 'bg-amber-100 border-amber-600' },
    { id: 'theme-light', label: 'Clean Studio', desc: 'Blanco puro minimalista de máxima luminosidad', preview: 'bg-white border-cyan-600' },
    { id: 'theme-devops', label: 'DevOps Studio', desc: 'Inspirado en Azure DevOps: diseño limpio con tarjetas blancas y barras superiores de estado', preview: 'bg-slate-100 border-blue-600' },
    { id: 'theme-scrum', label: 'Scrum Master', desc: 'Inspirado en tableros Jira: columnas con cabeceras de color e insignias de puntos', preview: 'bg-slate-200 border-indigo-600' },
    { id: 'theme-canvas', label: 'Agile Canvas', desc: 'Inspirado en Miro / Notion: fondo de matriz de puntos (canvas) y bordes coloridos', preview: 'bg-indigo-50 border-purple-500' },
  ];

  // API Keys state
  let anthropicKey = $state(typeof localStorage !== 'undefined' ? localStorage.getItem('oai_key_anthropic') || '' : '');
  let openaiKey = $state(typeof localStorage !== 'undefined' ? localStorage.getItem('oai_key_openai') || '' : '');
  let geminiKey = $state(typeof localStorage !== 'undefined' ? localStorage.getItem('oai_key_gemini') || '' : '');
  let ollamaUrl = $state(typeof localStorage !== 'undefined' ? localStorage.getItem('oai_url_ollama') || 'http://localhost:11434' : 'http://localhost:11434');

  // GitHub Broker state
  let githubToken = $state('');
  let githubOwner = $state('orqestrai');
  let githubRepo = $state('orqestrai');
  let githubBranch = $state('main');
  let gitConfigured = $state(false);
  let gitSource = $state('none');
  let showGithubToken = $state(false);
  let saveGitSuccess = $state(false);

  let showAnthropic = $state(false);
  let showOpenai = $state(false);
  let showGemini = $state(false);
  let saveSuccess = $state(false);

  $effect(() => {
    loadGitCredentials();
  });

  async function loadGitCredentials() {
    try {
      const res = await fetch(`/api/projects/${projectId}/git/credentials`);
      if (res.ok) {
        const data = await res.json();
        gitConfigured = data.configured;
        gitSource = data.source;
        if (data.repo_owner) githubOwner = data.repo_owner;
        if (data.repo_name) githubRepo = data.repo_name;
        if (data.default_base_branch) githubBranch = data.default_base_branch;
      }
    } catch (e) {
      console.warn('Error loading git credentials:', e);
    }
  }

  async function saveGitCredentials() {
    if (!githubToken.trim()) return;
    try {
      const res = await fetch(`/api/projects/${projectId}/git/credentials`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          token: githubToken.trim(),
          repo_owner: githubOwner.trim(),
          repo_name: githubRepo.trim(),
          default_base_branch: githubBranch.trim(),
        }),
      });
      if (res.ok) {
        saveGitSuccess = true;
        githubToken = '';
        loadGitCredentials();
        setTimeout(() => (saveGitSuccess = false), 3000);
      }
    } catch (e) {
      console.error('Error saving git credentials:', e);
    }
  }

  function saveApiKeys() {
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem('oai_key_anthropic', anthropicKey.trim());
      localStorage.setItem('oai_key_openai', openaiKey.trim());
      localStorage.setItem('oai_key_gemini', geminiKey.trim());
      localStorage.setItem('oai_url_ollama', ollamaUrl.trim());
      saveSuccess = true;
      setTimeout(() => (saveSuccess = false), 3000);
    }
  }
</script>

<div class="flex-1 flex flex-col min-h-0 select-none overflow-y-auto pr-1 space-y-4">
  <!-- Header -->
  <div class="pb-3 border-b border-[var(--border-subtle)]">
    <div class="flex items-center gap-2">
      <Settings size={18} class="text-[var(--accent-cyan)]" />
      <h2 class="text-base font-bold text-[var(--text-primary)]">Configuración & Conexión de Agentes</h2>
    </div>
    <p class="text-xs text-[var(--text-muted)] mt-0.5">
      Gestión de API Keys, conexión MCP para agentes autónomos y personalización de temas.
    </p>
  </div>

  <!-- SECCION 1: API KEYS DE MODELOS & PROVEEDORES LLM -->
  <div class="p-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] shadow-xs space-y-3.5">
    <div class="flex items-center justify-between">
      <div class="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-[var(--text-primary)]">
        <Key size={15} class="text-[var(--accent-cyan)]" />
        <span>Proveedores LLM & API Keys</span>
      </div>
      {#if saveSuccess}
        <span class="text-xs font-bold text-emerald-500 flex items-center gap-1 bg-emerald-500/10 px-2 py-0.5 rounded border border-emerald-500/30">
          <Check size={12} /> Guardado con éxito
        </span>
      {/if}
    </div>
    <p class="text-[11px] text-[var(--text-muted)]">
      Pega aquí las claves de tus proveedores. Los agentes autónomos y el motor local utilizarán estas credenciales para resolver historias y ejecutar revisiones de código.
    </p>

    <div class="grid grid-cols-1 md:grid-cols-2 gap-3.5 pt-1">
      <!-- Anthropic -->
      <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
        <label class="block text-xs font-bold text-[var(--text-primary)] mb-1">
          Anthropic API Key (Claude 3.5 Sonnet / Opus)
        </label>
        <div class="flex gap-1.5 mt-1.5">
          <input
            type={showAnthropic ? 'text' : 'password'}
            bind:value={anthropicKey}
            placeholder="sk-ant-api03-..."
            class="flex-1 bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] font-mono focus:outline-none focus:border-[var(--accent-cyan)]"
          />
          <button
            type="button"
            onclick={() => (showAnthropic = !showAnthropic)}
            class="p-1.5 rounded-lg border border-[var(--border-subtle)] hover:bg-[var(--bg-card)] text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
          >
            {#if showAnthropic}<EyeOff size={14} />{:else}<Eye size={14} />{/if}
          </button>
        </div>
      </div>

      <!-- OpenAI -->
      <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
        <label class="block text-xs font-bold text-[var(--text-primary)] mb-1">
          OpenAI API Key (GPT-4o / o1 / o3)
        </label>
        <div class="flex gap-1.5 mt-1.5">
          <input
            type={showOpenai ? 'text' : 'password'}
            bind:value={openaiKey}
            placeholder="sk-proj-..."
            class="flex-1 bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] font-mono focus:outline-none focus:border-[var(--accent-cyan)]"
          />
          <button
            type="button"
            onclick={() => (showOpenai = !showOpenai)}
            class="p-1.5 rounded-lg border border-[var(--border-subtle)] hover:bg-[var(--bg-card)] text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
          >
            {#if showOpenai}<EyeOff size={14} />{:else}<Eye size={14} />{/if}
          </button>
        </div>
      </div>

      <!-- Google Gemini -->
      <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
        <label class="block text-xs font-bold text-[var(--text-primary)] mb-1">
          Google Gemini API Key (Gemini 2.0 Flash / Pro)
        </label>
        <div class="flex gap-1.5 mt-1.5">
          <input
            type={showGemini ? 'text' : 'password'}
            bind:value={geminiKey}
            placeholder="AIzaSy..."
            class="flex-1 bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] font-mono focus:outline-none focus:border-[var(--accent-cyan)]"
          />
          <button
            type="button"
            onclick={() => (showGemini = !showGemini)}
            class="p-1.5 rounded-lg border border-[var(--border-subtle)] hover:bg-[var(--bg-card)] text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
          >
            {#if showGemini}<EyeOff size={14} />{:else}<Eye size={14} />{/if}
          </button>
        </div>
      </div>

      <!-- Local / Ollama -->
      <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
        <label class="block text-xs font-bold text-[var(--text-primary)] mb-1">
          Ollama / DeepSeek Local Base URL
        </label>
        <div class="mt-1.5">
          <input
            type="text"
            bind:value={ollamaUrl}
            placeholder="http://localhost:11434"
            class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] font-mono focus:outline-none focus:border-[var(--accent-cyan)]"
          />
        </div>
      </div>
    </div>

    <div class="flex justify-end pt-1">
      <button
        onclick={saveApiKeys}
        class="flex items-center gap-1.5 px-4 py-2 rounded-lg btn-primary font-semibold text-xs cursor-pointer shadow-sm active:scale-98"
      >
        <Save size={13} />
        <span>Guardar Claves de Proveedores</span>
      </button>
    </div>
  </div>

  <!-- SECCIÓN GITHUB BROKER & INTEGRACIÓN GIT REMOTA -->
  <div class="p-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] shadow-xs space-y-3">
    <div class="flex items-center justify-between">
      <div class="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-[var(--text-primary)]">
        <GitPullRequest size={15} class="text-[var(--accent-cyan)]" />
        <span>Pilar II: Broker Git Remoto (GitHub Draft PRs & Cifrado AES-256)</span>
      </div>
      <div class="flex items-center gap-2">
        {#if gitConfigured}
          <span class="text-[10px] px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-500 font-bold flex items-center gap-1">
            <Lock size={10} /> Conectado ({gitSource === 'sqlite_encrypted' ? 'AES-256 en WAL' : 'Variable .env'})
          </span>
        {:else}
          <span class="text-[10px] px-2 py-0.5 rounded-full bg-amber-500/15 text-amber-500 font-bold">
            Modo Local Offline
          </span>
        {/if}
      </div>
    </div>

    <p class="text-xs text-[var(--text-muted)] leading-relaxed">
      Permite al orquestador publicar ramas de trabajo aisladas y abrir <strong>Draft Pull Requests</strong> con contratos verificados. Las credenciales se almacenan cifradas en SQLite WAL con clave derivada de <code class="text-[var(--accent-cyan)]">ORQESTRAI_MASTER_KEY</code> y los agentes en el runner <strong>nunca</strong> tienen acceso al token.
    </p>

    <div class="grid grid-cols-1 md:grid-cols-3 gap-3">
      <!-- Repo Owner -->
      <div class="p-2.5 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
        <label class="block text-[11px] font-semibold text-[var(--text-secondary)] mb-1">Propietario / Org de GitHub</label>
        <input
          type="text"
          bind:value={githubOwner}
          placeholder="ej: orqestrai"
          class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] font-mono focus:outline-none focus:border-[var(--accent-cyan)]"
        />
      </div>

      <!-- Repo Name -->
      <div class="p-2.5 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
        <label class="block text-[11px] font-semibold text-[var(--text-secondary)] mb-1">Nombre del Repositorio</label>
        <input
          type="text"
          bind:value={githubRepo}
          placeholder="ej: orqestrai"
          class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] font-mono focus:outline-none focus:border-[var(--accent-cyan)]"
        />
      </div>

      <!-- Base Branch -->
      <div class="p-2.5 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
        <label class="block text-[11px] font-semibold text-[var(--text-secondary)] mb-1">Rama Base (Target Branch)</label>
        <input
          type="text"
          bind:value={githubBranch}
          placeholder="main"
          class="w-full bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] font-mono focus:outline-none focus:border-[var(--accent-cyan)]"
        />
      </div>
    </div>

    <!-- GitHub PAT Input -->
    <div class="p-3 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
      <div class="flex items-center justify-between mb-1">
        <label class="block text-xs font-bold text-[var(--text-primary)]">
          GitHub Personal Access Token (PAT con permiso <code class="text-emerald-500">repo</code>)
        </label>
        {#if saveGitSuccess}
          <span class="text-[11px] text-emerald-500 font-semibold flex items-center gap-1">
            <Check size={12} /> Token cifrado y guardado exitosamente
          </span>
        {/if}
      </div>
      <div class="flex gap-1.5 mt-1.5">
        <input
          type={showGithubToken ? 'text' : 'password'}
          bind:value={githubToken}
          placeholder="ghp_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
          class="flex-1 bg-[var(--bg-card)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-primary)] font-mono focus:outline-none focus:border-[var(--accent-cyan)]"
        />
        <button
          type="button"
          onclick={() => (showGithubToken = !showGithubToken)}
          class="p-1.5 rounded-lg border border-[var(--border-subtle)] hover:bg-[var(--bg-card)] text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
        >
          {#if showGithubToken}<EyeOff size={14} />{:else}<Eye size={14} />{/if}
        </button>
        <button
          type="button"
          use:requires={'admin'} onclick={saveGitCredentials}
          disabled={!githubToken.trim()}
          class="flex items-center gap-1 px-3 py-1.5 rounded-lg bg-[var(--accent-cyan-bg)] text-[var(--card-id-color)] hover:brightness-110 font-bold text-xs cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed shadow-xs"
        >
          <Lock size={12} />
          <span>Cifrar & Guardar</span>
        </button>
      </div>
    </div>
  </div>

  <!-- SECCION 2: ¿CÓMO SE CONECTAN LOS AGENTES? -->
  <div class="p-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] shadow-xs space-y-3">
    <div class="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-[var(--text-primary)]">
      <Terminal size={15} class="text-[var(--accent-cyan)]" />
      <span>Protocolo de Conexión de Agentes (MCP & CLI Runner)</span>
    </div>

    <div class="grid grid-cols-1 md:grid-cols-2 gap-3.5 text-xs">
      <!-- MCP Connection -->
      <div class="p-3.5 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] space-y-2">
        <div class="flex items-center gap-1.5 font-bold text-[var(--text-primary)]">
          <Bot size={14} class="text-[var(--accent-cyan)]" />
          <span>1. Conectar Agentes externos (Cursor, Claude, Antigravity) vía MCP</span>
        </div>
        <p class="text-[11px] text-[var(--text-muted)] leading-relaxed">
          Agrega OrqestrAI a la configuración MCP de tu entorno o IDE para que los agentes vean tareas y muevan historias:
        </p>
        <div class="p-2.5 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] font-mono text-[10px] text-[var(--card-id-color)] overflow-x-auto">
<pre>{`{
  "mcpServers": {
    "orqestrai": {
      "command": "./target/release/orqestrai",
      "args": ["mcp"]
    }
  }
}`}</pre>
        </div>
        <div class="text-[10px] text-[var(--text-muted)]">
          O vía HTTP JSON-RPC directo: <code class="text-[var(--text-primary)]">POST http://localhost:3000/api/mcp</code>
        </div>
      </div>

      <!-- CLI Runner -->
      <div class="p-3.5 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] space-y-2">
        <div class="flex items-center gap-1.5 font-bold text-[var(--text-primary)]">
          <Terminal size={14} class="text-emerald-500" />
          <span>2. Runner Autónomo por Línea de Comandos (CLI)</span>
        </div>
        <p class="text-[11px] text-[var(--text-muted)] leading-relaxed">
          Cualquier script o subagente puede interactuar con el backlog y sprint en tiempo real mediante comandos CLI:
        </p>
        <div class="p-2.5 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] font-mono text-[10px] text-[var(--text-secondary)] space-y-1">
          <div><span class="text-[var(--accent-cyan)]"># Obtener siguiente historia:</span><br/>orqestrai agent next --agent-id dev-1</div>
          <div><span class="text-[var(--accent-cyan)]"># Enviar a revisión con tokens usados:</span><br/>orqestrai agent submit --story-id OAI-01 --tokens 250000</div>
          <div><span class="text-[var(--accent-cyan)]"># Auditoría ciega EGM Goldfish:</span><br/>orqestrai agent audit --story-id OAI-01</div>
        </div>
      </div>
    </div>
  </div>

  <!-- SECCION 3: TEMAS VISUALES (INCLUYE DEVOPS, SCRUM Y AGILE CANVAS) -->
  <div class="p-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] space-y-3 shadow-xs">
    <div class="flex items-center justify-between">
      <div class="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-[var(--text-primary)]">
        <Palette size={15} class="text-[var(--accent-cyan)]" />
        <span>Temas Visuales del Tablero ({themes.length} Estilos)</span>
      </div>
      <span class="text-[10px] text-[var(--text-muted)]">Guardado persistente</span>
    </div>

    <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-3">
      {#each themes as t}
        {@const isSelected = currentTheme === t.id}
        <button
          onclick={() => onThemeChange(t.id)}
          class="p-3 rounded-xl border text-left transition-all cursor-pointer flex flex-col justify-between {isSelected
            ? 'border-[var(--accent-cyan)] ring-2 ring-[var(--accent-cyan)]/25 bg-[var(--accent-cyan-bg)]'
            : 'border-[var(--border-subtle)] bg-[var(--bg-subtle)] hover:border-[var(--border-bright)]'}"
        >
          <div class="flex items-center justify-between mb-1.5">
            <span class="text-xs font-bold text-[var(--text-primary)]">{t.label}</span>
            {#if isSelected}
              <Check size={14} class="text-[var(--accent-cyan)]" />
            {/if}
          </div>
          <p class="text-[10px] text-[var(--text-muted)] leading-relaxed">{t.desc}</p>
        </button>
      {/each}
    </div>
  </div>

  <!-- SECCION 4: DIAGNÓSTICO DEL SISTEMA EN RUST -->
  <div class="grid grid-cols-1 md:grid-cols-3 gap-3.5">
    <div class="p-3.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] shadow-xs">
      <div class="flex items-center gap-2 text-[var(--accent-cyan)] mb-1">
        <Database size={15} />
        <span class="text-xs font-bold uppercase tracking-wider">Persistencia SQLite</span>
      </div>
      <div class="text-base font-bold font-mono text-[var(--text-primary)]">WAL Mode Activo</div>
      <p class="text-[11px] text-[var(--text-muted)] mt-1">
        Concurrencia optimista y transacciones atómicas en <code>orqestrai.db</code>.
      </p>
    </div>

    <div class="p-3.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] shadow-xs">
      <div class="flex items-center gap-2 text-emerald-500 mb-1">
        <Cpu size={15} />
        <span class="text-xs font-bold uppercase tracking-wider">Memoria en Reposo</span>
      </div>
      <div class="text-base font-bold font-mono text-emerald-500">&lt; 25 MB RAM</div>
      <p class="text-[11px] text-[var(--text-muted)] mt-1">
        Binario Axum nativo compilado en Rust. Cero procesos de Node.js en ejecución.
      </p>
    </div>

    <div class="p-3.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] shadow-xs">
      <div class="flex items-center gap-2 text-[var(--accent-purple)] mb-1">
        <HardDrive size={15} />
        <span class="text-xs font-bold uppercase tracking-wider">Binario Autocontenido</span>
      </div>
      <div class="text-base font-bold font-mono text-[var(--text-primary)]">7.2 MB Release</div>
      <p class="text-[11px] text-[var(--text-muted)] mt-1">
        Frontend Svelte 5 embebido en el ejecutable.
      </p>
    </div>
  </div>
</div>
