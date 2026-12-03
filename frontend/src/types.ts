export interface Project {
  id: string;
  name: string;
  slug: string;
  description?: string;
  methodology?: string;
}

export interface ProjectRepository {
  id: string;
  project_id: string;
  name: string;
  module_type: 'backend' | 'mobile_ios' | 'mobile_android' | 'frontend' | 'events' | 'infra' | string;
  local_path: string;
  default_branch: string;
  stack: string;
  is_active: boolean;
  created_at?: string;
  routing_keywords?: string;
  is_default_route?: boolean;
  test_instructions?: string | null;
  local_files?: string;
  agent_timeout_minutes?: number | null;
  verify_command?: string;
}

export interface Sprint {
  id: string;
  project_id: string;
  name: string;
  status: string;
  goal?: string;
  capacity_sp: number;
  committed_sp: number;
  velocity_sp: number;
  estimated_tokens: number;
  max_tokens_budget: number;
  estimated_cost_usd: number;
}

export interface Agent {
  id: string;
  name: string;
  role: string;
  provider: string;
  model_name: string;
  status: 'active' | 'working' | 'paused' | 'offline' | 'blocked';
  system_prompt?: string;
  owner_id?: string;
  slug?: string;
  current_revision_id?: string;
  actor_type?: 'human' | 'agent';
}

export interface AgentSearchResult {
  id: string;
  name: string;
  role: string;
  provider: string;
  model_name: string;
  current_revision_id?: string;
  current_version?: number;
  instructions_markdown?: string;
  capabilities: string[];
}

export interface AgentRevision {
  revision_id: string;
  agent_id: string;
  version: number;
  status: string;
  manifest_json: string;
  instructions_markdown: string;
  instructions_sha256: string;
  content_sha256: string;
  created_by: string;
  published_at?: string;
  created_at?: string;
}

export interface AgentDraft {
  draft_id: string;
  agent_id: string;
  base_revision_id?: string;
  content_json: string;
  etag: number;
  updated_by: string;
  updated_at?: string;
}

export interface MatchRequest {
  task_description: string;
  required_capabilities: string[];
  optional_capabilities?: string[];
  target_role?: string;
  max_cost_usd_per_1k_tokens?: number;
  excluded_providers?: string[];
  project_id?: string;
  security_policy_id?: string;
}

export interface MatchCandidate {
  agent_id: string;
  name: string;
  role: string;
  provider: string;
  model_name: string;
  revision_id: string;
  version: number;
  score: number;
  skill_match_score: number;
  role_fit_score: number;
  cost_fit_score: number;
  reliability_score: number;
  explanations: string[];
  matched_capabilities: string[];
  missing_optional_capabilities: string[];
  estimated_cost_usd_per_1k: number;
}

export interface MatchFilterSummary {
  rejected_inactive: number;
  rejected_missing_revision: number;
  rejected_missing_capabilities: number;
  rejected_cost_limit: number;
  rejected_excluded_provider: number;
}

export interface MatchResponse {
  total_candidates_evaluated: number;
  qualifying_candidates_count: number;
  candidates: MatchCandidate[];
  filter_summary: MatchFilterSummary;
}

export interface Epic {
  id: string;
  project_id: string;
  title: string;
  description?: string;
  status: string;
  color?: string;
}

export interface Task {
  id: string;
  story_id: string;
  title: string;
  status: 'todo' | 'doing' | 'done';
  assigned_agent_id?: string;
  consumed_tokens: number;
  created_at?: string;
}

export interface Story {
  id: string;
  project_id: string;
  sprint_id?: string;
  epic_id?: string;
  title: string;
  description?: string;
  acceptance_criteria?: string;
  status: 'backlog' | 'ready' | 'in_progress' | 'review' | 'qa' | 'done';
  story_points: number;
  estimated_tokens: number;
  consumed_tokens: number;
  estimated_cost_usd: number;
  consumed_cost_usd: number;
  assigned_agent_id?: string;
  tags?: string;
  is_blocked: boolean;
  block_reason?: string;
}

export interface Decision {
  id: string;
  project_id: string;
  story_id?: string;
  title: string;
  category: 'adr' | 'ux_decision' | 'po_feedback' | 'local_trace';
  status: string;
  context: string;
  decision: string;
  author_type: string;
  author_id: string;
  created_at?: string;
}

export interface EgmAuditFinding {
  check_name: string;
  passed: boolean;
  detail: string;
}

export interface EgmAuditResult {
  story_id: string;
  story_title: string;
  verdict: 'PASSED' | 'NEEDS_ATTENTION' | 'BLOCKED';
  score: number;
  findings: EgmAuditFinding[];
  audited_by: string;
  audited_at: string;
}

export interface ProjectReadinessReport {
  project_id: string;
  overall_score: number;
  elephant_phase_status: string;
  elephant_details: string;
  goldfish_phase_status: string;
  goldfish_details: string;
  po_signoff_status: string;
  po_details: string;
  review_stories: Story[];
  ready_stories_count: number;
  in_progress_count: number;
  done_stories_count: number;
}

export interface AnalyticsBarItem {
  label: string;
  tokens: number;
  cost_usd: number;
  formatted_tokens: string;
  percentage: number;
}

export interface MemoryRoiBenchmark {
  with_memory_cost_usd: number;
  without_memory_cost_usd: number;
  savings_percentage: number;
  with_memory_pass_rate: number;
  without_memory_pass_rate: number;
  adr_compliance_rate: number;
  sample_size: number;
  fts5_retrieval_precision?: number;
  paired_sample_runs?: number;
  complexity_sp_controlled?: string;
  model_controlled?: string;
}

export interface ProjectAnalytics {
  total_tokens: number;
  total_cost_usd: number;
  avg_cost_per_1m: number;
  by_agent: AnalyticsBarItem[];
  by_story: AnalyticsBarItem[];
  by_provider_model?: AnalyticsBarItem[];
  by_phase?: AnalyticsBarItem[];
  by_execution_attempt?: AnalyticsBarItem[];
  by_outcome?: AnalyticsBarItem[];
  memory_roi?: MemoryRoiBenchmark;
}

export interface AgentExecutionResult {
  story_id: string;
  agent_id: string;
  provider: string;
  model_name: string;
  status: string;
  agent_output: string;
  prompt_tokens: number;
  completion_tokens: number;
  total_tokens: number;
  cost_usd: number;
  git_branch: string;
  git_commit: string;
}

export interface MemoryItem {
  id: number;
  family_id: string;
  version: number;
  project_id: string;
  story_id?: string;
  category: 'normative' | 'episodic' | 'semantic';
  status: 'proposed' | 'approved' | 'rejected' | 'superseded' | 'revoked' | 'expired';
  rule_key?: string;
  title: string;
  summary_l0: string;
  content_l1: string;
  evidence_l2?: string;
  source_reference?: string;
  classification: string;
  language: string;
  confidence?: number;
  created_by: string;
  approved_by?: string;
  approved_at?: string;
  valid_from?: string;
  created_at?: string;
}

export interface Contract {
  id: string;
  project_id: string;
  name: string;
  version: string;
  schema_type: 'openapi' | 'typescript_types' | 'json_schema';
  content: string;
  digest: string;
  status: 'draft' | 'approved' | 'superseded' | 'revoked';
  approved_by?: string;
  approved_at?: string;
  created_at?: string;
}

export interface TaskDependency {
  id: string;
  project_id: string;
  prerequisite_story_id: string;
  dependent_story_id: string;
  condition_kind: 'contract_approved' | 'artifact_available' | 'task_completed' | 'qa_passed';
  condition_data?: string;
  created_at?: string;
}

export interface AgentLease {
  id: string;
  story_id: string;
  agent_id: string;
  host_id: string;
  generation: number;
  state: 'active' | 'completed' | 'lost' | 'cancelled';
  worktree_path?: string;
  worktree_branch?: string;
  acquired_at?: string;
  last_heartbeat?: string;
  expires_at: string;
}

// =========================================================================
// Refinement Studio Types (Sección 8 de la especificación)
// =========================================================================

export interface RefinementSession {
  id: string;
  project_id: string;
  title: string;
  goal: string;
  status: 'active' | 'paused' | 'completed';
  cost_budget_usd: number;
  consumed_cost_usd: number;
  max_agent_turns_per_round: number;
  invitation_policy: 'po_approval' | 'open';
  created_at?: string;
  updated_at?: string;
}

export interface RefinementParticipant {
  session_id: string;
  agent_id: string;
  revision_id?: string;
  role_alias: string;
  joined_at?: string;
}

export interface RefinementMessage {
  id: string;
  session_id: string;
  sender_id: string;
  sender_type: 'human' | 'agent' | 'coordinator';
  content: string;
  mentions_json: string;
  token_count: number;
  cost_usd: number;
  created_at?: string;
}

export interface RefinementStoryDraft {
  id: string;
  session_id: string;
  title: string;
  description: string;
  acceptance_criteria: string;
  suggested_story_points: number;
  status: 'draft' | 'approved' | 'rejected';
  created_by_agent_id?: string;
  approved_story_id?: string;
  created_at?: string;
  updated_at?: string;
}

export interface RefinementSessionDetail {
  session: RefinementSession;
  participants: RefinementParticipant[];
  messages: RefinementMessage[];
  drafts: RefinementStoryDraft[];
}

export interface RefinementRoundResult {
  session_id: string;
  turns_executed: number;
  total_tokens_used: number;
  total_cost_usd: number;
  messages_generated: RefinementMessage[];
  drafts_proposed: RefinementStoryDraft[];
  discrepancies_detected: string[];
  budget_exhausted: boolean;
  message: string;
}

export interface ProjectRole {
  id: string;
  project_id?: string;
  name: string;
  description: string;
  rules_markdown: string;
  allowed_tools_json: string;
  system_prompt_template: string;
  created_at?: string;
  updated_at?: string;
}

export interface UpdateProjectRolePayload {
  name?: string;
  description?: string;
  rules_markdown?: string;
  allowed_tools_json?: string;
  system_prompt_template?: string;
}

