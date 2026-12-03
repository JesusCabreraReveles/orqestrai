<script lang="ts">
  import { requires } from '../../auth.svelte';
  import type { Project, ProjectRepository } from '../../types';
  import {
    FolderKanban,
    Plus,
    CheckCircle,
    ArrowRight,
    GitBranch,
    FolderGit2,
    Layers,
    Terminal,
    Trash2,
    Edit2,
    ExternalLink,
    Check,
    X,
    Folder,
    AlertCircle,
    Server,
    Smartphone,
    Globe,
    Cpu,
    Container
  } from 'lucide-svelte';

  interface Props {
    projects: Project[];
    currentProject: Project;
    onSelectProject: (p: Project) => void;
    onNewProjectClick: () => void;
  }

  let { projects = [], currentProject, onSelectProject, onNewProjectClick }: Props = $props();

  // Multi-repo Catalog state (OAI-51004)
  let repositories = $state<ProjectRepository[]>([]);
  let isLoadingRepos = $state(false);
  let isRepoModalOpen = $state(false);
  let editingRepoId = $state<string | null>(null);

  // Form fields
  let formName = $state('');
  let formModuleType = $state<'backend' | 'mobile_ios' | 'mobile_android' | 'frontend' | 'events' | 'infra'>('backend');
  let formLocalPath = $state('');
  let formDefaultBranch = $state('develop');
  let formStack = $state('Python / FastAPI');
  let formIsActive = $state(true);
  let formRoutingKeywords = $state('');
  let formIsDefaultRoute = $state(false);
  let formTestInstructions = $state('');
  let formLocalFiles = $state('');
  let formVerifyCommand = $state('');
  let formTimeoutMinutes = $state<number | null>(null);
  let formError = $state<string | null>(null);

  $effect(() => {
    if (currentProject?.id) {
      loadRepositories(currentProject.id);
    }
  });

  async function loadRepositories(projectId: string) {
    isLoadingRepos = true;
    try {
      const res = await fetch(`/api/projects/${projectId}/repositories`);
      if (res.ok) {
        repositories = await res.json();
      }
    } catch (e) {
      console.error('Error loading repositories:', e);
    } finally {
      isLoadingRepos = false;
    }
  }

  function openCreateRepoModal() {
    editingRepoId = null;
    formName = '';
    formModuleType = 'backend';
    formLocalPath = '';
    formDefaultBranch = 'develop';
    formStack = 'Python / FastAPI';
    formIsActive = true;
    formRoutingKeywords = '';
    formIsDefaultRoute = false;
    formTestInstructions = '';
    formLocalFiles = '';
    formVerifyCommand = '';
    formTimeoutMinutes = null;
    formError = null;
    isRepoModalOpen = true;
  }

  function openEditRepoModal(repo: ProjectRepository) {
    editingRepoId = repo.id;
    formName = repo.name;
    formModuleType = repo.module_type as any;
    formLocalPath = repo.local_path;
    formDefaultBranch = repo.default_branch;
    formStack = repo.stack;
    formIsActive = repo.is_active;
    formRoutingKeywords = repo.routing_keywords ?? '';
    formIsDefaultRoute = repo.is_default_route ?? false;
    formTestInstructions = repo.test_instructions ?? '';
    formLocalFiles = repo.local_files ?? '';
    formVerifyCommand = repo.verify_command ?? '';
    formTimeoutMinutes = repo.agent_timeout_minutes ?? null;
    formError = null;
    isRepoModalOpen = true;
  }

  async function handleSaveRepository() {
    if (!formName.trim() || !formLocalPath.trim()) {
      formError = 'El nombre y la ruta local son obligatorios.';
      return;
    }

    try {
      if (editingRepoId) {
        // Update
        const res = await fetch(`/api/projects/${currentProject.id}/repositories/${editingRepoId}`, {
          method: 'PUT',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            name: formName.trim(),
            module_type: formModuleType,
            local_path: formLocalPath.trim(),
            default_branch: formDefaultBranch.trim() || 'develop',
            stack: formStack.trim(),
            is_active: formIsActive,
            routing_keywords: formRoutingKeywords,
            is_default_route: formIsDefaultRoute,
            test_instructions: formTestInstructions,
            local_files: formLocalFiles,
            verify_command: formVerifyCommand,
            agent_timeout_minutes: formTimeoutMinutes ?? 0,
          }),
        });
        if (res.ok) {
          isRepoModalOpen = false;
          await loadRepositories(currentProject.id);
        } else {
          formError = 'Error al actualizar el repositorio en el servidor.';
        }
      } else {
        // Create
        const res = await fetch(`/api/projects/${currentProject.id}/repositories`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            name: formName.trim(),
            module_type: formModuleType,
            local_path: formLocalPath.trim(),
            default_branch: formDefaultBranch.trim() || 'develop',
            stack: formStack.trim(),
            is_active: formIsActive,
            routing_keywords: formRoutingKeywords,
            is_default_route: formIsDefaultRoute,
            test_instructions: formTestInstructions,
            local_files: formLocalFiles,
            verify_command: formVerifyCommand,
            agent_timeout_minutes: formTimeoutMinutes ?? 0,
          }),
        });
        if (res.ok) {
          isRepoModalOpen = false;
          await loadRepositories(currentProject.id);
        } else {
          formError = 'Error al registrar el repositorio.';
        }
      }
    } catch (e) {
      console.error('Error saving repository:', e);
      formError = 'Fallo de conexión al guardar el repositorio.';
    }
  }

  async function handleDeleteRepository(repoId: string) {
    if (!confirm('¿Seguro que deseas desvincular este repositorio del catálogo?')) return;
    try {
      const res = await fetch(`/api/projects/${currentProject.id}/repositories/${repoId}`, {
        method: 'DELETE',
      });
      if (res.ok) {
        repositories = repositories.filter(r => r.id !== repoId);
      }
    } catch (e) {
      console.error('Error deleting repository:', e);
    }
  }

  async function toggleRepoActive(repo: ProjectRepository) {
    const updatedStatus = !repo.is_active;
    try {
      const res = await fetch(`/api/projects/${currentProject.id}/repositories/${repo.id}`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          name: repo.name,
          module_type: repo.module_type,
          local_path: repo.local_path,
          default_branch: repo.default_branch,
          stack: repo.stack,
          is_active: updatedStatus,
        }),
      });
      if (res.ok) {
        repo.is_active = updatedStatus;
      }
    } catch (e) {
      console.error('Error toggling repository active state:', e);
    }
  }

  function getModuleIcon(type: string) {
    switch (type) {
      case 'backend': return Server;
      case 'mobile_ios':
      case 'mobile_android': return Smartphone;
      case 'frontend': return Globe;
      case 'events': return Cpu;
      case 'infra': return Container;
      default: return FolderGit2;
    }
  }

  function getModuleBadgeClass(type: string) {
    switch (type) {
      case 'backend': return 'bg-cyan-500/15 text-cyan-400 border-cyan-500/30';
      case 'mobile_ios': return 'bg-purple-500/15 text-purple-400 border-purple-500/30';
      case 'mobile_android': return 'bg-emerald-500/15 text-emerald-400 border-emerald-500/30';
      case 'frontend': return 'bg-blue-500/15 text-blue-400 border-blue-500/30';
      case 'events': return 'bg-rose-500/15 text-rose-400 border-rose-500/30';
      case 'infra': return 'bg-amber-500/15 text-amber-400 border-amber-500/30';
      default: return 'bg-zinc-800 text-zinc-300 border-zinc-700';
    }
  }
</script>

<div class="flex-1 flex flex-col min-h-0 select-none overflow-y-auto pr-1 space-y-6">
  <!-- Projects View Header -->
  <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)] flex-wrap gap-2">
    <div>
      <div class="flex items-center gap-2">
        <FolderKanban size={18} class="text-[var(--accent-cyan)]" />
        <h2 class="text-base font-bold text-[var(--text-primary)]">Gestor de Proyectos & Catálogo Multi-Repo</h2>
      </div>
      <p class="text-xs text-[var(--text-muted)] mt-0.5">
        Proyectos aislados con sus propios agentes, sprints, backlog y mapeo inteligente de repositorios locales.
      </p>
    </div>

    <button
      use:requires={'admin'} onclick={onNewProjectClick}
      class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg btn-primary font-semibold text-xs cursor-pointer active:scale-98"
    >
      <Plus size={14} />
      <span>Crear Proyecto</span>
    </button>
  </div>

  <!-- Projects Grid -->
  <div class="space-y-2">
    <h3 class="text-xs font-bold uppercase tracking-wider text-[var(--text-muted)] flex items-center gap-1.5">
      <Layers size={13} />
      <span>Proyectos Registrados</span>
    </h3>
    <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3.5">
      {#each projects as project}
        {@const isActive = project.id === currentProject.id}
        <div class="p-4 rounded-xl border transition-all flex flex-col justify-between {isActive
          ? 'bg-[var(--accent-cyan-bg)] border-[var(--accent-cyan)] ring-2 ring-[var(--accent-cyan)]/20 shadow-md'
          : 'bg-[var(--bg-card)] border-[var(--border-subtle)] hover:border-[var(--border-bright)]'}">
          <div>
            <div class="flex items-center justify-between mb-2">
              <span class="text-xs font-mono font-bold text-[var(--card-id-color)] bg-[var(--bg-subtle)] px-2 py-0.5 rounded border border-[var(--border-subtle)]">
                {project.slug}
              </span>
              {#if isActive}
                <span class="text-[10px] font-bold text-emerald-500 bg-emerald-500/15 border border-emerald-500/30 px-2 py-0.5 rounded-full flex items-center gap-1">
                  <CheckCircle size={10} /> Activo
                </span>
              {/if}
            </div>

            <h3 class="text-sm font-bold text-[var(--text-primary)] mb-1 leading-snug">
              {project.name}
            </h3>

            <p class="text-xs text-[var(--text-muted)] mb-3 leading-relaxed line-clamp-2">
              {project.description || 'Proyecto de ingeniería sin descripción específica.'}
            </p>
          </div>

          <div class="pt-3 border-t border-[var(--border-subtle)] flex items-center justify-between">
            <span class="text-[10px] font-bold uppercase tracking-wider text-[var(--text-muted)]">
              {project.methodology || 'scrum'}
            </span>

            {#if !isActive}
              <button
                onclick={() => onSelectProject(project)}
                class="flex items-center gap-1 text-xs font-semibold text-[var(--accent-cyan)] hover:underline transition-colors cursor-pointer"
              >
                <span>Cambiar a este</span>
                <ArrowRight size={13} />
              </button>
            {:else}
              <span class="text-xs font-semibold text-emerald-500">Espacio de trabajo actual</span>
            {/if}
          </div>
        </div>
      {/each}
    </div>
  </div>

  <!-- OAI-51004: Mapeador Inteligente de Repositorios y Selector de Espacios de Trabajo Multi-Repo -->
  <div class="pt-2 space-y-3">
    <div class="flex items-center justify-between flex-wrap gap-2">
      <div>
        <h3 class="text-sm font-bold text-[var(--text-primary)] flex items-center gap-2">
          <FolderGit2 size={16} class="text-indigo-400" />
          <span>Catálogo de Repositorios y Espacios de Trabajo ({currentProject.name})</span>
        </h3>
        <p class="text-xs text-[var(--text-muted)] mt-0.5">
          El despachador autónomo utiliza este mapeador para asignar automáticamente los workspaces a cada agente según el módulo de la historia.
        </p>
      </div>

      <button
        use:requires={'admin'} onclick={openCreateRepoModal}
        class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white font-semibold text-xs transition-colors cursor-pointer shadow-xs"
      >
        <Plus size={14} />
        <span>Vincular Repositorio Local</span>
      </button>
    </div>

    <!-- Repositories Table / Cards -->
    <div class="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-card)] overflow-hidden shadow-xs">
      {#if isLoadingRepos}
        <div class="p-8 text-center text-xs text-[var(--text-muted)]">
          Cargando catálogo de repositorios...
        </div>
      {:else if repositories.length === 0}
        <div class="p-8 text-center text-xs text-[var(--text-muted)] flex flex-col items-center justify-center gap-2">
          <FolderGit2 size={32} class="text-[var(--text-muted)]/40" />
          <span class="font-semibold text-[var(--text-primary)]">Sin repositorios vinculados</span>
          <p class="max-w-md">Vincula las carpetas locales de tus módulos para que los agentes ejecuten código y pruebas en sus directorios correspondientes.</p>
          <button
            use:requires={'admin'} onclick={openCreateRepoModal}
            class="mt-2 px-3 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-semibold cursor-pointer"
          >
            Vincular Primer Repositorio
          </button>
        </div>
      {:else}
        <div class="divide-y divide-[var(--border-subtle)]">
          {#each repositories as repo}
            {@const IconComponent = getModuleIcon(repo.module_type)}
            <div class="p-3.5 flex items-center justify-between gap-4 hover:bg-[var(--bg-subtle)]/50 transition-colors flex-wrap sm:flex-nowrap">
              <div class="flex items-center gap-3 min-w-0 flex-1">
                <div class="p-2 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-[var(--text-secondary)] shrink-0">
                  <IconComponent size={18} />
                </div>

                <div class="min-w-0 space-y-1">
                  <div class="flex items-center gap-2 flex-wrap">
                    <span class="font-bold text-xs text-[var(--text-primary)]">{repo.name}</span>
                    <span class="text-[10px] font-bold px-2 py-0.2 rounded-full border {getModuleBadgeClass(repo.module_type)}">
                      {repo.module_type}
                    </span>
                    <span class="text-[10px] text-[var(--text-muted)] font-mono bg-[var(--bg-subtle)] px-1.5 py-0.2 rounded border border-[var(--border-subtle)] flex items-center gap-1">
                      <GitBranch size={10} /> {repo.default_branch}
                    </span>
                  </div>

                  <div class="flex items-center gap-2 text-xs text-[var(--text-muted)] truncate font-mono">
                    <Folder size={12} class="shrink-0 text-amber-400" />
                    <span class="truncate">{repo.local_path}</span>
                  </div>
                </div>
              </div>

              <!-- Stack & Actions -->
              <div class="flex items-center gap-3 shrink-0">
                <span class="text-[11px] font-semibold text-[var(--text-secondary)] bg-[var(--bg-subtle)] px-2.5 py-1 rounded-md border border-[var(--border-subtle)] hidden md:inline">
                  {repo.stack}
                </span>

                <button
                  use:requires={'admin'} onclick={() => toggleRepoActive(repo)}
                  class="px-2 py-0.5 rounded text-[10px] font-bold cursor-pointer transition-colors border {
                    repo.is_active
                      ? 'bg-emerald-500/15 text-emerald-400 border-emerald-500/30'
                      : 'bg-zinc-800 text-zinc-500 border-zinc-700'
                  }"
                  title={repo.is_active ? 'Desactivar para el despachador' : 'Activar para el despachador'}
                >
                  {repo.is_active ? 'Activo' : 'Pausado'}
                </button>

                <button
                  use:requires={'admin'} onclick={() => openEditRepoModal(repo)}
                  class="p-1.5 rounded-lg text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] transition-colors cursor-pointer"
                  title="Editar repositorio"
                >
                  <Edit2 size={13} />
                </button>

                <button
                  use:requires={'admin'} onclick={() => handleDeleteRepository(repo.id)}
                  class="p-1.5 rounded-lg text-[var(--text-muted)] hover:text-rose-400 hover:bg-[var(--bg-subtle)] transition-colors cursor-pointer"
                  title="Desvincular repositorio"
                >
                  <Trash2 size={13} />
                </button>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </div>
</div>

<!-- Modal: Vincular / Editar Repositorio (OAI-51004) -->
{#if isRepoModalOpen}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/60 backdrop-blur-xs animate-in fade-in duration-150">
    <div class="w-full max-w-lg rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-card)] shadow-2xl p-5 space-y-4">
      <div class="flex items-center justify-between pb-3 border-b border-[var(--border-subtle)]">
        <div class="flex items-center gap-2">
          <FolderGit2 size={18} class="text-indigo-400" />
          <h3 class="text-sm font-bold text-[var(--text-primary)]">
            {editingRepoId ? 'Editar Repositorio del Catálogo' : 'Vincular Nuevo Repositorio Local'}
          </h3>
        </div>
        <button
          onclick={() => isRepoModalOpen = false}
          class="p-1 rounded-lg text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] cursor-pointer"
        >
          <X size={16} />
        </button>
      </div>

      {#if formError}
        <div class="p-2.5 rounded-xl bg-rose-500/15 border border-rose-500/30 text-rose-300 text-xs flex items-center gap-2">
          <AlertCircle size={14} class="shrink-0" />
          <span>{formError}</span>
        </div>
      {/if}

      <div class="space-y-3 text-xs">
        <div>
          <label class="block font-semibold text-[var(--text-secondary)] mb-1">Nombre o Identificador del Módulo</label>
          <input
            type="text"
            bind:value={formName}
            placeholder="Ej. api-backend, app-ios, web-frontend"
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-indigo-500"
          />
        </div>

        <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <div>
            <label class="block font-semibold text-[var(--text-secondary)] mb-1">Tipo de Módulo</label>
            <select
              bind:value={formModuleType}
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-2.5 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-indigo-500 cursor-pointer"
            >
              <option value="backend">Backend (API / Servicios)</option>
              <option value="mobile_ios">Mobile iOS (Swift / Apple)</option>
              <option value="mobile_android">Mobile Android (Kotlin / Compose)</option>
              <option value="frontend">Frontend (Web / UI)</option>
              <option value="events">Events (Rust / Event Streaming)</option>
              <option value="infra">Infraestructura (Docker / Cloud)</option>
            </select>
          </div>

          <div>
            <label class="block font-semibold text-[var(--text-secondary)] mb-1">Rama Base Predeterminada</label>
            <input
              type="text"
              bind:value={formDefaultBranch}
              placeholder="develop / master / main"
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-indigo-500"
            />
          </div>
        </div>

        <div>
          <label class="block font-semibold text-[var(--text-secondary)] mb-1">Ruta Local Absoluta del Espacio de Trabajo</label>
          <input
            type="text"
            bind:value={formLocalPath}
            placeholder="/ruta/absoluta/a/mi-repositorio"
            class="w-full font-mono bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-indigo-500"
          />
        </div>

        <div>
          <label class="block font-semibold text-[var(--text-secondary)] mb-1">Stack Tecnológico</label>
          <input
            type="text"
            bind:value={formStack}
            placeholder="Ej. Python / FastAPI, SwiftUI / iOS, Rust, SvelteKit"
            class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-indigo-500"
          />
        </div>

        <label class="flex items-center gap-2 cursor-pointer pt-1">
          <input
            type="checkbox"
            bind:checked={formIsActive}
            class="rounded border-[var(--border-subtle)] text-indigo-600 focus:ring-indigo-500"
          />
          <span class="font-semibold text-[var(--text-primary)]">Repositorio activo para resolución de tareas</span>
        </label>

        <div class="pt-2 border-t border-[var(--border-subtle)] space-y-3">
          <div>
            <label for="repo-routing-keywords" class="block font-semibold text-[var(--text-secondary)] mb-1">Palabras clave de enrutado</label>
            <input
              id="repo-routing-keywords"
              type="text"
              bind:value={formRoutingKeywords}
              placeholder="Ej. pagos, facturas, stripe, webhook"
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-indigo-500"
            />
            <p class="text-[10px] text-[var(--text-muted)] mt-1">
              Separadas por comas. Si el título de una historia las menciona, se asigna a este repo (gana el que más coincide). El nombre del repo y el tag <code class="font-mono">repo:&lt;nombre&gt;</code> siempre tienen prioridad.
            </p>
          </div>

          <label class="flex items-center gap-2 cursor-pointer">
            <input type="checkbox" bind:checked={formIsDefaultRoute} class="rounded border-[var(--border-subtle)] text-indigo-600 focus:ring-indigo-500" />
            <span class="font-semibold text-[var(--text-primary)]">Repo por defecto cuando una historia no da ninguna pista</span>
          </label>

          <div>
            <label for="repo-test-instructions" class="block font-semibold text-[var(--text-secondary)] mb-1">Cómo probar los cambios (opcional)</label>
            <textarea
              id="repo-test-instructions"
              bind:value={formTestInstructions}
              rows="3"
              placeholder="Ej. docker compose up en local-stack/; usuarios de prueba demo@ejemplo.com"
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-indigo-500"
            ></textarea>
            <p class="text-[10px] text-[var(--text-muted)] mt-1">Les llega al desarrollador y a QA. <code>{'{story_branch}'}</code> se sustituye por la rama de la historia (útil para separar cachés de build por historia).</p>
          </div>

          <div>
            <label for="repo-verify-command" class="block font-semibold text-[var(--text-secondary)] mb-1">Comando de verificación antes de QA (recomendado)</label>
            <textarea
              id="repo-verify-command"
              bind:value={formVerifyCommand}
              rows="2"
              placeholder="Ej. cargo test   ·   npm test   ·   pytest -q"
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs font-mono text-[var(--text-primary)] focus:outline-none focus:border-indigo-500"
            ></textarea>
            <p class="text-[10px] text-[var(--text-muted)] mt-1">El hub lo ejecuta en el worktree de la historia antes de la auditoría QA y exige que termine con código 0. Si falla, la historia vuelve al desarrollador con el final de la salida; si no se puede ejecutar, la historia se bloquea. Admite <code>{'{story_branch}'}</code>. Vacío: QA audita sin verificación automática.</p>
          </div>

          <div>
            <label for="repo-local-files" class="block font-semibold text-[var(--text-secondary)] mb-1">Archivos locales a copiar al worktree (opcional)</label>
            <textarea
              id="repo-local-files"
              bind:value={formLocalFiles}
              rows="2"
              placeholder="Uno por línea, relativo al repo. Ej. MiApp.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved"
              class="w-full bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs font-mono text-[var(--text-primary)] focus:outline-none focus:border-indigo-500"
            ></textarea>
            <p class="text-[10px] text-[var(--text-muted)] mt-1">Archivos ignorados por git que hacen falta para compilar. Ya se copian siempre <code>.env</code>, <code>local.properties</code> y <code>local-stack/.env</code>. Un archivo que git no ignora nunca se copia.</p>
          </div>

          <div>
            <label for="repo-timeout" class="block font-semibold text-[var(--text-secondary)] mb-1">Tiempo máximo del turno de dev/QA, en minutos (opcional)</label>
            <input
              id="repo-timeout"
              type="number"
              min="0"
              max="240"
              bind:value={formTimeoutMinutes}
              placeholder="10"
              class="w-32 bg-[var(--bg-subtle)] border border-[var(--border-subtle)] rounded-lg px-3 py-2 text-xs text-[var(--text-primary)] focus:outline-none focus:border-indigo-500"
            />
            <p class="text-[10px] text-[var(--text-muted)] mt-1">Vacío o 0: 10 min (más 10 de gracia). Súbelo si un build o la suite de pruebas tarda mucho; los comandos del agente podrán durar hasta ese tiempo.</p>
          </div>
        </div>
      </div>

      <div class="flex justify-end gap-2 pt-3 border-t border-[var(--border-subtle)]">
        <button
          onclick={() => isRepoModalOpen = false}
          class="px-3.5 py-1.5 rounded-lg border border-[var(--border-subtle)] text-[var(--text-muted)] hover:text-[var(--text-primary)] text-xs font-semibold cursor-pointer"
        >
          Cancelar
        </button>
        <button
          onclick={handleSaveRepository}
          class="px-4 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-bold shadow-xs cursor-pointer"
        >
          {editingRepoId ? 'Guardar Cambios' : 'Vincular Repositorio'}
        </button>
      </div>
    </div>
  </div>
{/if}
