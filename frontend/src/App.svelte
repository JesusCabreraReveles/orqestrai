<script lang="ts">
  import { subscribe, onReconnect } from './events';
  import { can, notAllowed } from './auth.svelte';
  import { onMount } from 'svelte';
  import type { Project, Sprint, Story, Agent, Decision, Epic, Task } from './types';
  import Sidebar from './components/Sidebar.svelte';
  import Header from './components/Header.svelte';
  import KpisBar from './components/KpisBar.svelte';
  import SprintBoard from './components/SprintBoard.svelte';
  import RightSidebar from './components/RightSidebar.svelte';
  import CostAnalytics from './components/CostAnalytics.svelte';
  import StoryDetailModal from './components/StoryDetailModal.svelte';
  import NewStoryModal from './components/NewStoryModal.svelte';
  import NewProjectModal from './components/NewProjectModal.svelte';
  import NewEpicModal from './components/NewEpicModal.svelte';
  import RegisterAgentModal from './components/RegisterAgentModal.svelte';
  import SprintManagementModal from './components/SprintManagementModal.svelte';
  import AgentStudioModal from './components/AgentStudioModal.svelte';

  // Import Dedicated Views
  import BacklogView from './components/views/BacklogView.svelte';
  import ProjectsView from './components/views/ProjectsView.svelte';
  import ReviewsView from './components/views/ReviewsView.svelte';
  import DecisionsView from './components/views/DecisionsView.svelte';
  import AgentsView from './components/views/AgentsView.svelte';
  import SettingsView from './components/views/SettingsView.svelte';
  import FinOpsDashboardView from './components/views/FinOpsDashboardView.svelte';
  import AnalyticsDashboardView from './components/views/AnalyticsDashboardView.svelte';
  import RefinementView from './components/views/RefinementView.svelte';
  import PlanningView from './components/views/PlanningView.svelte';
  import HelpView from './components/views/HelpView.svelte';
  import ScrumJourneyBar from './components/ScrumJourneyBar.svelte';
  import { loadRework, scheduleReworkRefresh } from './rework.svelte';
  import { loadInbox, listenInbox } from './inbox.svelte';
  import InboxView from './components/views/InboxView.svelte';
  import RetroView from './components/views/RetroView.svelte';

  const SAVED_THEME_KEY = 'orqestrai_theme';
  function readSavedTheme(): string {
    try {
      const saved = localStorage.getItem(SAVED_THEME_KEY);
      return saved || 'theme-deep';
    } catch {
      return 'theme-deep';
    }
  }
  let currentTheme = $state(readSavedTheme());

  let activeView = $state('board'); // 'board' | 'backlog' | 'projects' | 'reviews' | 'decisions' | 'agents' | 'costs' | 'settings'

  let projects = $state<Project[]>([]);
  // Valores provisionales hasta que carga /api/projects (se elige el último usado o el primero).
  let currentProject = $state<Project>({
    id: '',
    name: '',
    slug: '',
  });

  let sprint = $state<Sprint>({
    id: '',
    project_id: '',
    name: '',
    status: 'planned',
    capacity_sp: 0,
    committed_sp: 0,
    velocity_sp: 0,
    estimated_tokens: 0,
    max_tokens_budget: 0,
    estimated_cost_usd: 0,
  });

  let stories = $state<Story[]>([]);
  let allProjectStories = $state<Story[]>([]);
  let agents = $state<Agent[]>([]);
  let decisions = $state<Decision[]>([]);
  let epics = $state<Epic[]>([]);
  let projectTags = $state<string[]>([]);

  let selectedStory = $state<Story | null>(null);
  let isNewStoryModalOpen = $state(false);
  let isNewProjectModalOpen = $state(false);
  let isNewEpicModalOpen = $state(false);
  let isRegisterAgentModalOpen = $state(false);
  let isSprintModalOpen = $state(false);
  let isStudioModalOpen = $state(false);
  let selectedStudioAgent = $state<Agent | null>(null);
  let isRightSidebarOpen = $state(
    typeof window !== 'undefined'
      ? localStorage.getItem('orqestrai_right_sidebar_open') !== 'false'
      : true
  );

  function toggleRightSidebar() {
    isRightSidebarOpen = !isRightSidebarOpen;
    if (typeof window !== 'undefined') {
      localStorage.setItem('orqestrai_right_sidebar_open', String(isRightSidebarOpen));
    }
  }

  let initialEpicIdForNewStory = $state('');
  let activeAgentName = $state<string | null>(null);
  let activeTaskTitle = $state<string | null>(null);
  let activeStoryTitle = $state<string | null>(null);
  let tasksByStory = $state<Record<string, Task[]>>({});

  function handleOpenStudio(agent: Agent) {
    selectedStudioAgent = agent;
    isStudioModalOpen = true;
  }

  // Dynamic KPI calculations from live stories
  const liveCommittedSp = $derived(
    stories.reduce((acc, s) => acc + s.story_points, 0)
  );
  const liveCompletedSp = $derived(
    stories.filter(s => s.status === 'done').reduce((acc, s) => acc + s.story_points, 0)
  );
  const liveEstimatedTokens = $derived(
    stories.reduce((acc, s) => acc + s.estimated_tokens, 0)
  );
  const liveConsumedTokens = $derived(
    stories.reduce((acc, s) => acc + s.consumed_tokens, 0)
  );
  const liveBlockedCount = $derived(
    stories.filter(s => s.is_blocked).length
  );
  const liveEstimatedCost = $derived(
    Number((stories.reduce((acc, s) => acc + (s.estimated_tokens * 0.000002), 0)).toFixed(2))
  );
  const liveConsumedCost = $derived(
    Number((stories.reduce((acc, s) => acc + s.consumed_cost_usd, 0)).toFixed(4))
  );

  function setTheme(theme: string) {
    currentTheme = theme;
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem(SAVED_THEME_KEY, theme);
    }
    document.documentElement.className = theme;
  }

  function switchProject(p: Project) {
    currentProject = p;
    try {
      localStorage.setItem('orqestrai_current_project_id', p.id);
    } catch (_) {}
    loadProjectData(p.id);
  }

  async function loadProjects() {
    try {
      const res = await fetch('/api/projects');
      if (res.ok) {
        projects = await res.json();
        let savedId: string | null = null;
        try {
          savedId = localStorage.getItem('orqestrai_current_project_id');
        } catch (_) {}

        const found = (savedId && projects.find(p => p.id === savedId))
          || projects[0];

        if (found) {
          currentProject = found;
          await loadProjectData(found.id);
        }
      }
    } catch (e) {
      console.warn('Error loading projects:', e);
    }
  }

  async function loadProjectData(projectId: string) {
    loadRework(projectId);
    loadInbox(projectId);
    try {
      // 1. Load active sprint
      const sprintRes = await fetch(`/api/projects/${projectId}/sprints/active`);
      if (sprintRes.ok) {
        sprint = await sprintRes.json();
      } else {
        // No active sprint found! Fetch latest sprint from project to show completed status
        const allSprintsRes = await fetch(`/api/projects/${projectId}/sprints`);
        if (allSprintsRes.ok) {
          const list: Sprint[] = await allSprintsRes.json();
          if (list.length > 0) {
            sprint = list[0];
          }
        }
      }

      // 2. Load sprint stories (active or latest completed sprint)
      if (sprint) {
        const storiesRes = await fetch(`/api/projects/${projectId}/stories?sprint_id=${sprint.id}`);
        if (storiesRes.ok) {
          stories = await storiesRes.json();
        }
      } else {
        stories = [];
      }

      // 3. Load all project stories (including general backlog and login epic stories)
      const allStoriesRes = await fetch(`/api/projects/${projectId}/stories`);
      if (allStoriesRes.ok) {
        allProjectStories = await allStoriesRes.json();
      }

      // 4. Load agents
      const agentsRes = await fetch(`/api/projects/${projectId}/agents`);
      if (agentsRes.ok) {
        agents = await agentsRes.json();
      }

      // 5. Load decisions
      const decisionsRes = await fetch(`/api/projects/${projectId}/decisions`);
      if (decisionsRes.ok) {
        decisions = await decisionsRes.json();
      }

      // 6. Load Epics
      const epicsRes = await fetch(`/api/projects/${projectId}/epics`);
      if (epicsRes.ok) {
        epics = await epicsRes.json();
      }

      // 7. Load Project Tags
      await loadProjectTags(projectId);

      // 8. Load Project Tasks for Kanban sliding window (OAI-S1516)
      try {
        const tasksRes = await fetch(`/api/projects/${projectId}/tasks`);
        if (tasksRes.ok) {
          const allTasks: Task[] = await tasksRes.json();
          const map: Record<string, Task[]> = {};
          for (const t of allTasks) {
            if (!map[t.story_id]) map[t.story_id] = [];
            map[t.story_id].push(t);
          }
          tasksByStory = map;
        }
      } catch (err) {
        console.warn('Error loading tasks:', err);
      }
    } catch (e) {
      console.warn('API fetch error:', e);
    }
  }

  async function loadProjectTags(projectId: string) {
    try {
      const tagsRes = await fetch(`/api/projects/${projectId}/tags`);
      if (tagsRes.ok) {
        projectTags = await tagsRes.json();
      }
    } catch (e) {
      console.warn('Error loading project tags:', e);
    }
  }

  async function refreshProjectTasks() {
    try {
      const tasksRes = await fetch(`/api/projects/${currentProject.id}/tasks`);
      if (tasksRes.ok) {
        const allTasks: Task[] = await tasksRes.json();
        const map: Record<string, Task[]> = {};
        for (const t of allTasks) {
          if (!map[t.story_id]) map[t.story_id] = [];
          map[t.story_id].push(t);
        }
        tasksByStory = map;
      }
    } catch (err) {
      console.warn('Error refreshing tasks:', err);
    }
  }

  function setupRealtimeEvents() {
    let eventSource: ReturnType<typeof subscribe> | null = null;

    function connectSSE() {
      try {
        eventSource = subscribe();

        const handleStoryUpdate = (e: MessageEvent) => {
          try {
            const data = JSON.parse(e.data);
            const updatedStory: Story = data.payload;
            stories = stories.map(s => s.id === updatedStory.id ? updatedStory : s);
            allProjectStories = allProjectStories.map(s => s.id === updatedStory.id ? updatedStory : s);
            loadProjectTags(currentProject.id);
          } catch (err) {
            console.warn(err);
          }
        };

        eventSource.addEventListener('story_updated', handleStoryUpdate);

        // OAI-S1534 / OAI-S1536: el estado de retrabajo depende de estados y eventos del runner
        const refreshRework = () => { if (currentProject?.id) scheduleReworkRefresh(currentProject.id); };
        for (const ev of ['story_updated', 'story_created', 'story_deleted', 'daemon_activity', 'decision_created', 'sprint_closed']) {
          eventSource.addEventListener(ev, refreshRework);
        }

        eventSource.addEventListener('task_updated', (e: MessageEvent) => {
          try {
            const data = JSON.parse(e.data);
            const updatedTask: Task = data.payload;
            if (updatedTask && updatedTask.story_id) {
              const currentList = tasksByStory[updatedTask.story_id] || [];
              const exists = currentList.some(t => t.id === updatedTask.id);
              tasksByStory = {
                ...tasksByStory,
                [updatedTask.story_id]: exists
                  ? currentList.map(t => t.id === updatedTask.id ? updatedTask : t)
                  : [...currentList, updatedTask]
              };
            }
          } catch (err) {}
        });

        eventSource.addEventListener('story_created', (e) => {
          try {
            const data = JSON.parse(e.data);
            const newStory: Story = data.payload;
            if (!stories.some(s => s.id === newStory.id) && newStory.sprint_id === sprint.id) {
              stories = [...stories, newStory];
            }
            if (!allProjectStories.some(s => s.id === newStory.id)) {
              allProjectStories = [...allProjectStories, newStory];
            }
            loadProjectTags(currentProject.id);
          } catch (err) {}
        });

        eventSource.addEventListener('story_deleted', (e) => {
          try {
            const data = JSON.parse(e.data);
            const deletedId = data.payload.id;
            stories = stories.filter(s => s.id !== deletedId);
            allProjectStories = allProjectStories.filter(s => s.id !== deletedId);
          } catch (err) {}
        });

        eventSource.addEventListener('agent_registered', (e) => {
          try {
            const data = JSON.parse(e.data);
            const newAgent: Agent = data.payload;
            if (!agents.some(a => a.id === newAgent.id)) {
              agents = [...agents, newAgent];
            }
          } catch (err) {}
        });

        eventSource.addEventListener('epic_created', (e) => {
          try {
            const data = JSON.parse(e.data);
            const newEpic: Epic = data.payload;
            if (!epics.some(ep => ep.id === newEpic.id)) {
              epics = [...epics, newEpic];
            }
          } catch (err) {}
        });

        eventSource.addEventListener('decision_created', (e) => {
          try {
            const data = JSON.parse(e.data);
            const newDec: Decision = data.payload;
            if (!decisions.some(d => d.id === newDec.id)) {
              decisions = [newDec, ...decisions];
            }
          } catch (err) {}
        });

        eventSource.addEventListener('egm_audit_completed', () => {
          if (currentProject?.id) loadProjectData(currentProject.id);
        });

        eventSource.addEventListener('sprint_created', () => {
          if (currentProject?.id) loadProjectData(currentProject.id);
        });

        eventSource.addEventListener('sprint_closed', () => {
          if (currentProject?.id) loadProjectData(currentProject.id);
        });

        eventSource.addEventListener('sprint_activated', () => {
          if (currentProject?.id) loadProjectData(currentProject.id);
        });

        eventSource.addEventListener('daemon_state_changed', (e: MessageEvent) => {
          try {
            const data = JSON.parse(e.data);
            const payload = data.payload || {};
            if (payload.active_runs === 0 || payload.active_agent_name === null) {
              activeAgentName = null;
              activeTaskTitle = null;
              activeStoryTitle = null;
            } else {
              if (payload.active_agent_name !== undefined) {
                activeAgentName = payload.active_agent_name;
              }
              if (payload.active_task_title !== undefined) {
                activeTaskTitle = payload.active_task_title;
              }
              if (payload.active_story_title !== undefined) {
                activeStoryTitle = payload.active_story_title;
              }
            }
          } catch (err) {}
        });

        // Tras un corte, recargar lo que pudo cambiar mientras no llegaban eventos
        onReconnect(() => {
          if (currentProject?.id) loadProjectData(currentProject.id);
        });
      } catch (err) {
        console.warn('SSE subscription error:', err);
      }
    }

    connectSSE();

    fetch('/api/daemon/status')
      .then(r => r.ok ? r.json() : null)
      .then(d => {
        if (d?.state) {
          activeAgentName = d.state.active_agent_name || null;
          activeTaskTitle = d.state.active_task_title || null;
          activeStoryTitle = d.state.active_story_title || null;
        }
      })
      .catch(() => {});

    // Fast, lightweight background sync for multi-agent concurrency and external SQLite writes
    const liveSyncInterval = setInterval(() => {
      if (document.visibilityState === 'visible' && currentProject?.id) {
        fetch('/api/daemon/status')
          .then(r => r.ok ? r.json() : null)
          .then(d => {
            if (d?.state) {
              activeAgentName = d.state.active_agent_name || null;
              activeTaskTitle = d.state.active_task_title || null;
              activeStoryTitle = d.state.active_story_title || null;
            }
          })
          .catch(() => {});
        const sprintQuery = sprint?.id ? `?sprint_id=${sprint.id}` : '';
        fetch(`/api/projects/${currentProject.id}/stories${sprintQuery}`)
          .then(r => r.ok ? r.json() : null)
          .then(latestStories => {
            if (latestStories && JSON.stringify(latestStories) !== JSON.stringify(stories)) {
              stories = latestStories;
            }
          })
          .catch(() => {});

        fetch(`/api/projects/${currentProject.id}/stories`)
          .then(r => r.ok ? r.json() : null)
          .then(allLatest => {
            if (allLatest && JSON.stringify(allLatest) !== JSON.stringify(allProjectStories)) {
              allProjectStories = allLatest;
            }
          })
          .catch(() => {});

        fetch(`/api/projects/${currentProject.id}/tasks`)
          .then(r => r.ok ? r.json() : null)
          .then((allTasks: Task[] | null) => {
            if (allTasks) {
              const map: Record<string, Task[]> = {};
              for (const t of allTasks) {
                if (!map[t.story_id]) map[t.story_id] = [];
                map[t.story_id].push(t);
              }
              tasksByStory = map;
            }
          })
          .catch(() => {});
      }
    }, 2500);

    window.addEventListener('focus', () => {
      if (currentProject?.id) {
        loadProjectData(currentProject.id);
      }
    });
  }

  async function handleStatusChange(storyId: string, newStatus: Story['status']) {
    if (!can('member')) return notAllowed('Tu rol (Lector) solo permite consultar.');
    if (newStatus === 'done' && !can('product_owner')) {
      return notAllowed('Aceptar una historia (pasarla a Done) corresponde al Product Owner.');
    }
    const existing = stories.find(s => s.id === storyId) || allProjectStories.find(s => s.id === storyId);
    let agentId = existing?.assigned_agent_id;
    if (newStatus === 'in_progress' && (!agentId || agentId === 'NULL')) {
      agentId = agents.length > 0 ? (agents.find(a => a.role === 'developer')?.id || agents[0].id) : 'agent-dev-1';
    }

    stories = stories.map(s => s.id === storyId ? { ...s, status: newStatus, assigned_agent_id: agentId || s.assigned_agent_id } : s);
    allProjectStories = allProjectStories.map(s => s.id === storyId ? { ...s, status: newStatus, assigned_agent_id: agentId || s.assigned_agent_id } : s);

    try {
      await fetch(`/api/stories/${storyId}/status`, {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ status: newStatus }),
      });
      if (agentId && agentId !== existing?.assigned_agent_id) {
        await fetch(`/api/stories/${storyId}`, {
          method: 'PUT',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ assigned_agent_id: agentId }),
        });
      }
    } catch (err) {
      console.error('Failed to update status on server:', err);
    }
  }

  async function handleSaveStory(updatedStory: Story) {
    stories = stories.map(s => s.id === updatedStory.id ? updatedStory : s);
    allProjectStories = allProjectStories.map(s => s.id === updatedStory.id ? updatedStory : s);
    if (selectedStory && selectedStory.id === updatedStory.id) {
      selectedStory = updatedStory;
    }

    try {
      await fetch(`/api/stories/${updatedStory.id}`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          title: updatedStory.title,
          description: updatedStory.description,
          story_points: updatedStory.story_points,
          estimated_tokens: updatedStory.estimated_tokens,
          tags: updatedStory.tags,
          assigned_agent_id: updatedStory.assigned_agent_id,
          epic_id: updatedStory.epic_id,
          is_blocked: updatedStory.is_blocked,
          block_reason: updatedStory.block_reason,
        }),
      });
      loadProjectTags(currentProject.id);
    } catch (err) {
      console.error('Failed to save story:', err);
    }
  }

  async function handleDeleteStory(storyId: string) {
    if (!can('product_owner')) return notAllowed('Eliminar historias corresponde al Product Owner.');
    stories = stories.filter(s => s.id !== storyId);
    allProjectStories = allProjectStories.filter(s => s.id !== storyId);

    try {
      await fetch(`/api/stories/${storyId}`, {
        method: 'DELETE',
      });
    } catch (err) {
      console.error('Failed to delete story:', err);
    }
  }

  async function handleAssignStoryToSprint(storyId: string, sprintId: string | null) {
    allProjectStories = allProjectStories.map(s => s.id === storyId ? { ...s, sprint_id: sprintId } : s);
    if (sprintId === sprint.id) {
      const found = allProjectStories.find(s => s.id === storyId);
      if (found && !stories.some(s => s.id === storyId)) {
        stories = [...stories, found];
      }
    } else {
      stories = stories.filter(s => s.id !== storyId);
    }

    try {
      await fetch(`/api/stories/${storyId}/sprint`, {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ sprint_id: sprintId }),
      });
      await loadProjectData(currentProject.id);
    } catch (err) {
      console.error('Failed to update story sprint assignment:', err);
    }
  }

  async function handleCreateStory(data: {
    title: string;
    story_points: number;
    estimated_tokens: number;
    tags: string;
    epic_id?: string;
    assigned_agent_id?: string;
    project_id: string;
    sprint_id?: string;
  }) {
    try {
      const res = await fetch('/api/stories', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(data),
      });
      if (res.ok) {
        const created: Story = await res.json();
        if (!stories.some(s => s.id === created.id) && created.sprint_id === sprint.id) {
          stories = [...stories, created];
        }
        if (!allProjectStories.some(s => s.id === created.id)) {
          allProjectStories = [...allProjectStories, created];
        }
        loadProjectTags(currentProject.id);
      }
    } catch (err) {
      console.error('Failed to create story:', err);
    }
  }

  async function handleCreateProject(data: { name: string; description: string; methodology: string }) {
    try {
      const res = await fetch('/api/projects', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(data),
      });
      if (res.ok) {
        const newProj: Project = await res.json();
        projects = [...projects, newProj];
        switchProject(newProj);
        activeView = 'board';
      }
    } catch (err) {
      console.error('Failed to create project:', err);
    }
  }

  async function handleCreateEpic(data: { title: string; description?: string; color?: string }) {
    try {
      const res = await fetch(`/api/projects/${currentProject.id}/epics`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(data),
      });
      if (res.ok) {
        const newEpic: Epic = await res.json();
        if (!epics.some(e => e.id === newEpic.id)) {
          epics = [...epics, newEpic];
        }
      }
    } catch (err) {
      console.error('Failed to create epic:', err);
    }
  }

  async function handleRegisterAgent(data: {
    name: string;
    role: string;
    provider: string;
    model_name: string;
    system_prompt?: string;
  }) {
    try {
      const res = await fetch(`/api/projects/${currentProject.id}/agents`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(data),
      });
      if (res.ok) {
        const newAgent: Agent = await res.json();
        if (!agents.some(a => a.id === newAgent.id)) {
          agents = [...agents, newAgent];
        }
      }
    } catch (err) {
      console.error('Failed to register agent:', err);
    }
  }

  async function handleNewDecision(data: {
    title: string;
    category: string;
    context: string;
    decision: string;
    consequences?: string;
  }) {
    try {
      const res = await fetch(`/api/projects/${currentProject.id}/decisions`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(data),
      });
      if (res.ok) {
        const newDec: Decision = await res.json();
        if (!decisions.some(d => d.id === newDec.id)) {
          decisions = [newDec, ...decisions];
        }
      }
    } catch (err) {
      console.error('Failed to record decision:', err);
    }
  }

  onMount(() => {
    const saved = localStorage.getItem(SAVED_THEME_KEY) || currentTheme;
    setTheme(saved);
    loadProjects();
    setupRealtimeEvents();
    listenInbox();
  });
</script>

<div class="flex h-screen w-screen overflow-hidden bg-[var(--bg-app)] text-[var(--text-primary)]">
  <!-- Left Navigation Sidebar with 100% functional view routing -->
  <Sidebar
    {currentTheme}
    {activeView}
    onThemeChange={setTheme}
    onViewChange={(v) => (activeView = v)}
  />

  <!-- Main Content Layout -->
  <div class="flex-1 flex flex-col min-w-0 h-full overflow-hidden">
    <!-- Top Header Bar with Project Selector & Quick Project Action -->
    <Header
      {projects}
      {currentProject}
      sprintName={sprint.name}
      sprintStatus={sprint.status}
      {isRightSidebarOpen}
      onSelectProject={(p) => switchProject(p)}
      onNewProjectClick={() => (isNewProjectModalOpen = true)}
      onSprintClick={() => (isSprintModalOpen = true)}
      onToggleRightSidebar={toggleRightSidebar}
      onPoReviewClick={() => (activeView = 'reviews')}
    />

    <!-- Main Workspace Area -->
    <div class="flex-1 flex min-h-0 overflow-hidden">
      <!-- Central View -->
      <main class="flex-1 flex flex-col gap-3 p-4 min-w-0 overflow-hidden">
        <!-- Scrum Lifecycle Journey Timeline Bar -->
        <ScrumJourneyBar
          {currentProject}
          {agents}
          {sprint}
          {stories}
          {tasksByStory}
          {activeView}
          onNavigate={(view) => (activeView = view)}
        />

        <!-- Top KPIs Bar (Visible únicamente en Sprint Board y Backlog) -->
        {#if activeView === 'board' || activeView === 'backlog'}
          <KpisBar
            capacitySp={sprint.capacity_sp}
            committedSp={liveCommittedSp}
            completedSp={liveCompletedSp}
            estimatedTokens={liveEstimatedTokens}
            consumedTokens={liveConsumedTokens}
            maxTokensBudget={sprint.max_tokens_budget}
            estimatedCostUsd={liveEstimatedCost > 0 ? liveEstimatedCost : sprint.estimated_cost_usd}
            consumedCostUsd={liveConsumedCost}
            velocitySp={sprint.velocity_sp}
            blockedCount={liveBlockedCount}
          />
        {/if}

        <!-- Active View Switcher -->
        {#if activeView === 'board'}
          <SprintBoard
            {stories}
            {epics}
            {agents}
            {decisions}
            currentSprint={sprint}
            {tasksByStory}
            {activeStoryTitle}
            {activeTaskTitle}
            {activeAgentName}
            onStoryClick={(s) => (selectedStory = s)}
            onStatusChange={handleStatusChange}
            onNewStoryClick={() => {
              initialEpicIdForNewStory = '';
              isNewStoryModalOpen = true;
            }}
            onNewEpicClick={() => (isNewEpicModalOpen = true)}
            onManageSprintClick={() => (isSprintModalOpen = true)}
          />

          <CostAnalytics
            projectId={currentProject.id}
            totalTokens={liveConsumedTokens > 0 ? liveConsumedTokens : liveEstimatedTokens}
            totalCostUsd={liveConsumedCost > 0 ? liveConsumedCost : sprint.estimated_cost_usd}
          />
        {:else if activeView === 'backlog'}
          <BacklogView
            {epics}
            stories={allProjectStories}
            currentSprint={sprint}
            onNewEpicClick={() => (isNewEpicModalOpen = true)}
            onNewStoryInEpic={(epicId) => {
              initialEpicIdForNewStory = epicId;
              isNewStoryModalOpen = true;
            }}
            onStoryClick={(s) => (selectedStory = s)}
            onStatusChange={handleStatusChange}
            onManageSprintClick={() => (isSprintModalOpen = true)}
            onAssignStoryToSprint={handleAssignStoryToSprint}
          />
        {:else if activeView === 'refinement'}
          <RefinementView
            projectId={currentProject.id}
            {agents}
            onStoryApproved={() => loadProjectData(currentProject.id)}
          />
        {:else if activeView === 'planning'}
          <PlanningView
            {currentProject}
            {sprint}
            {stories}
            {agents}
            {tasksByStory}
            onTasksUpdated={refreshProjectTasks}
            onNavigate={(view) => (activeView = view)}
          />
        {:else if activeView === 'retro'}
          <RetroView projectId={currentProject.id} />
        {:else if activeView === 'inbox'}
          <InboxView
            projectId={currentProject.id}
            {stories}
            onNavigate={(view) => (activeView = view)}
            onStoryClick={(s) => (selectedStory = s)}
          />
        {:else if activeView === 'projects'}
          <ProjectsView
            {projects}
            {currentProject}
            onSelectProject={(p) => switchProject(p)}
            onNewProjectClick={() => (isNewProjectModalOpen = true)}
          />
        {:else if activeView === 'reviews'}
          <ReviewsView
            projectId={currentProject.id}
            {currentProject}
            {sprint}
            {stories}
            onStatusChange={handleStatusChange}
            onStoryClick={(s) => (selectedStory = s)}
            onNavigate={(view) => (activeView = view)}
          />
        {:else if activeView === 'decisions'}
          <DecisionsView
            {decisions}
            projectId={currentProject.id}
            onNewDecision={handleNewDecision}
          />
        {:else if activeView === 'agents'}
          <AgentsView
            {agents}
            projectId={currentProject.id}
            {activeAgentName}
            {activeTaskTitle}
            onAddAgentClick={() => (isRegisterAgentModalOpen = true)}
            onOpenStudio={handleOpenStudio}
            onAgentImported={() => loadProjectData(currentProject.id)}
          />
        {:else if activeView === 'costs'}
          <div class="flex-1 overflow-y-auto">
            <FinOpsDashboardView
              projectId={currentProject.id}
              totalTokens={liveConsumedTokens > 0 ? liveConsumedTokens : liveEstimatedTokens}
              totalCostUsd={liveConsumedCost > 0 ? liveConsumedCost : sprint.estimated_cost_usd}
            />
          </div>
        {:else if activeView === 'analytics'}
          <div class="flex-1 overflow-y-auto">
            <AnalyticsDashboardView
              projectId={currentProject.id}
              activeSprintId={sprint.id}
            />
          </div>
        {:else if activeView === 'settings'}
          <SettingsView
            {currentTheme}
            projectId={currentProject.id}
            onThemeChange={setTheme}
          />
        {:else if activeView === 'help'}
          <HelpView
            onNavigate={(view) => (activeView = view)}
          />
        {/if}
      </main>

      <!-- Right Auxiliary Sidebar: AI Engineering Team, Decisions, Memory -->
      <RightSidebar
        {agents}
        {decisions}
        {stories}
        sprintName={sprint.name}
        isOpen={isRightSidebarOpen}
        {activeAgentName}
        onToggle={toggleRightSidebar}
        onReviewClick={() => (activeView = 'reviews')}
        onAddAgentClick={() => (isRegisterAgentModalOpen = true)}
      />
    </div>
  </div>

  <!-- Story Detail, Edit & Action Modal -->
  <StoryDetailModal
    story={selectedStory}
    {agents}
    {epics}
    {projectTags}
    onClose={() => (selectedStory = null)}
    onStatusChange={handleStatusChange}
    onSaveStory={handleSaveStory}
    onDeleteStory={handleDeleteStory}
  />

  <!-- Create Story Modal -->
  <NewStoryModal
    isOpen={isNewStoryModalOpen}
    projectId={currentProject.id}
    sprintId={sprint.id}
    {epics}
    {agents}
    {projectTags}
    initialEpicId={initialEpicIdForNewStory}
    onClose={() => (isNewStoryModalOpen = false)}
    onSubmit={handleCreateStory}
  />

  <!-- Create Epic Modal -->
  <NewEpicModal
    isOpen={isNewEpicModalOpen}
    projectId={currentProject.id}
    onClose={() => (isNewEpicModalOpen = false)}
    onSubmit={handleCreateEpic}
  />

  <!-- Create Project Modal -->
  <NewProjectModal
    isOpen={isNewProjectModalOpen}
    onClose={() => (isNewProjectModalOpen = false)}
    onSubmit={handleCreateProject}
  />

  <!-- Register Agent Modal -->
  <RegisterAgentModal
    isOpen={isRegisterAgentModalOpen}
    projectId={currentProject.id}
    onClose={() => (isRegisterAgentModalOpen = false)}
    onSubmit={handleRegisterAgent}
  />

  <!-- Sprint Management Modal (Crear, Consultar, Cerrar) -->
  <SprintManagementModal
    isOpen={isSprintModalOpen}
    projectId={currentProject.id}
    currentSprint={sprint}
    onClose={() => (isSprintModalOpen = false)}
    onSprintUpdated={(newActiveSprint) => {
      sprint = newActiveSprint;
      loadProjectData(currentProject.id);
    }}
  />

  <!-- Agent Studio Modal (Edición de Borradores, Visual Diffing y Revisiones) -->
  <AgentStudioModal
    agent={selectedStudioAgent}
    isOpen={isStudioModalOpen}
    onClose={() => {
      isStudioModalOpen = false;
      selectedStudioAgent = null;
    }}
    onAgentUpdated={() => {
      if (currentProject?.id) {
        loadProjectData(currentProject.id);
      }
    }}
  />
</div>
