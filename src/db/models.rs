use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub methodology: Option<String>,
    pub created_at: Option<NaiveDateTime>,
    pub updated_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ProjectRepository {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub module_type: String,
    pub local_path: String,
    pub default_branch: String,
    pub stack: String,
    pub is_active: bool,
    pub created_at: Option<NaiveDateTime>,
    /// Palabras clave separadas por comas que envían historias a este repo
    pub routing_keywords: String,
    /// Repo de reserva cuando ninguna regla de enrutado da señal
    pub is_default_route: bool,
    /// Cómo verificar un cambio en este repo; se añade al prompt del agente
    pub test_instructions: Option<String>,
    /// Archivos ignorados por git que se copian al worktree de cada historia (uno por línea o con comas)
    pub local_files: String,
    /// Presupuesto en minutos del turno de dev/QA en este repo (None = por defecto)
    pub agent_timeout_minutes: Option<i64>,
    /// Comando del gate de verificación antes de QA (vacío = sin gate)
    pub verify_command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Sprint {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub status: String,
    pub goal: Option<String>,
    pub capacity_sp: i64,
    pub committed_sp: i64,
    pub velocity_sp: i64,
    pub estimated_tokens: i64,
    pub max_tokens_budget: i64,
    pub estimated_cost_usd: f64,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub created_at: Option<NaiveDateTime>,
    pub started_at: Option<NaiveDateTime>,
    pub ended_at: Option<NaiveDateTime>,
    pub duration_seconds: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Agent {
    pub id: String,
    pub project_id: Option<String>,
    pub name: String,
    pub role: String,
    pub provider: String,
    pub model_name: String,
    pub status: String,
    pub current_task_id: Option<String>,
    pub system_prompt: Option<String>,
    pub created_at: Option<NaiveDateTime>,
    pub owner_id: Option<String>,
    pub slug: Option<String>,
    pub current_revision_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Epic {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub color: Option<String>,
    pub created_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ProjectTag {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub color: Option<String>,
    pub created_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Story {
    pub id: String,
    pub project_id: String,
    pub sprint_id: Option<String>,
    pub epic_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub acceptance_criteria: Option<String>,
    pub status: String,
    pub story_points: i64,
    pub estimated_tokens: i64,
    pub consumed_tokens: i64,
    pub estimated_cost_usd: f64,
    pub consumed_cost_usd: f64,
    pub assigned_agent_id: Option<String>,
    pub tags: Option<String>,
    pub is_blocked: bool,
    pub block_reason: Option<String>,
    pub created_at: Option<NaiveDateTime>,
    pub updated_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Task {
    pub id: String,
    pub story_id: String,
    pub title: String,
    pub status: String,
    pub assigned_agent_id: Option<String>,
    pub consumed_tokens: i64,
    pub created_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Decision {
    pub id: String,
    pub project_id: String,
    pub story_id: Option<String>,
    pub title: String,
    pub category: String,
    pub status: String,
    pub context: String,
    pub decision: String,
    pub consequences: Option<String>,
    pub author_type: String,
    pub author_id: String,
    pub created_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct TokenMetric {
    pub id: String,
    pub project_id: String,
    pub sprint_id: Option<String>,
    pub story_id: Option<String>,
    pub agent_id: String,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub cached_tokens: i64,
    pub total_tokens: i64,
    pub cost_usd: f64,
    pub phase: String,
    pub timestamp: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ModelPricing {
    pub id: String,
    pub provider: String,
    pub model_name: String,
    pub prompt_cost_per_1m: f64,
    pub completion_cost_per_1m: f64,
    pub cached_cost_per_1m: f64,
    pub updated_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EgmAuditFinding {
    pub check_name: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EgmAuditResult {
    pub story_id: String,
    pub story_title: String,
    pub verdict: String, // "PASSED" | "NEEDS_ATTENTION" | "BLOCKED"
    pub score: i64,      // 0 - 100
    pub findings: Vec<EgmAuditFinding>,
    pub audited_by: String,
    pub audited_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectReadinessReport {
    pub project_id: String,
    pub overall_score: i64,
    pub elephant_phase_status: String,
    pub elephant_details: String,
    pub goldfish_phase_status: String,
    pub goldfish_details: String,
    pub po_signoff_status: String,
    pub po_details: String,
    pub review_stories: Vec<Story>,
    pub ready_stories_count: i64,
    pub in_progress_count: i64,
    pub done_stories_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticsBarItem {
    pub label: String,
    pub tokens: i64,
    pub cost_usd: f64,
    pub formatted_tokens: String,
    pub percentage: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryRoiBenchmark {
    pub with_memory_cost_usd: f64,
    pub without_memory_cost_usd: f64,
    pub savings_percentage: f64,
    pub with_memory_pass_rate: f64,
    pub without_memory_pass_rate: f64,
    pub adr_compliance_rate: f64,
    pub sample_size: i64,
    pub fts5_retrieval_precision: f64,
    pub paired_sample_runs: i64,
    pub complexity_sp_controlled: String,
    pub model_controlled: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectAnalytics {
    pub total_tokens: i64,
    pub total_cost_usd: f64,
    pub avg_cost_per_1m: f64,
    pub by_agent: Vec<AnalyticsBarItem>,
    pub by_story: Vec<AnalyticsBarItem>,
    pub by_provider_model: Vec<AnalyticsBarItem>,
    pub by_phase: Vec<AnalyticsBarItem>,
    pub by_execution_attempt: Vec<AnalyticsBarItem>,
    pub by_outcome: Vec<AnalyticsBarItem>,
    pub memory_roi: Option<MemoryRoiBenchmark>,
}

// ==========================================
// PILAR I & III: MEMORIA & ORQUESTACIÓN SWARM
// ==========================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct MemoryItem {
    pub id: i64,
    pub family_id: String,
    pub version: i64,
    pub project_id: String,
    pub story_id: Option<String>,
    pub category: String, // 'normative' | 'episodic' | 'semantic'
    pub status: String,   // 'proposed' | 'approved' | 'rejected' | 'superseded' | 'revoked' | 'expired'
    pub rule_key: Option<String>,
    pub title: String,
    pub summary_l0: String,
    pub content_l1: String,
    pub evidence_l2: Option<String>,
    pub source_reference: Option<String>,
    pub classification: String,
    pub language: String,
    pub confidence: Option<f64>,
    pub created_by: String,
    pub approved_by: Option<String>,
    pub approved_at: Option<NaiveDateTime>,
    pub valid_from: Option<NaiveDateTime>,
    pub valid_to: Option<NaiveDateTime>,
    pub created_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Contract {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub version: String,
    pub schema_type: String, // 'openapi' | 'typescript_types' | 'json_schema'
    pub content: String,
    pub digest: String,
    pub status: String, // 'draft' | 'approved' | 'superseded' | 'revoked'
    pub approved_by: Option<String>,
    pub approved_at: Option<NaiveDateTime>,
    pub created_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct TaskDependency {
    pub id: String,
    pub project_id: String,
    pub prerequisite_story_id: String,
    pub dependent_story_id: String,
    pub condition_kind: String, // 'contract_approved' | 'artifact_available' | 'task_completed' | 'qa_passed'
    pub condition_data: Option<String>,
    pub created_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AgentLease {
    pub id: String,
    pub story_id: String,
    pub agent_id: String,
    pub host_id: String,
    pub generation: i64,
    pub state: String, // 'active' | 'completed' | 'lost' | 'cancelled'
    pub worktree_path: Option<String>,
    pub worktree_branch: Option<String>,
    pub acquired_at: Option<NaiveDateTime>,
    pub last_heartbeat: Option<NaiveDateTime>,
    pub expires_at: NaiveDateTime,
    pub released_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextManifestPayload {
    pub manifest_id: String,
    pub story_id: String,
    pub policy_version: i64,
    pub input_digest: String,
    pub estimated_tokens: i64,
    pub l0_instructions: Vec<MemoryItem>,
    pub l1_extracts: Vec<MemoryItem>,
    pub l2_citations: Vec<String>,
    pub applicable_rules: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemorySearchResult {
    pub item: MemoryItem,
    pub lexical_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AgentRevision {
    pub revision_id: String,
    pub agent_id: String,
    pub version: i64,
    pub status: String,
    pub manifest_json: String,
    pub instructions_markdown: String,
    pub instructions_sha256: String,
    pub content_sha256: String,
    pub created_by: String,
    pub published_at: Option<NaiveDateTime>,
    pub created_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AgentDraft {
    pub draft_id: String,
    pub agent_id: String,
    pub base_revision_id: Option<String>,
    pub content_json: String,
    pub etag: i64,
    pub updated_by: String,
    pub updated_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ProjectRole {
    pub id: String,
    pub project_id: Option<String>,
    pub name: String,
    pub description: String,
    pub rules_markdown: String,
    pub allowed_tools_json: String,
    pub system_prompt_template: String,
    pub created_at: Option<NaiveDateTime>,
    pub updated_at: Option<NaiveDateTime>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct UpdateProjectRolePayload {
    pub name: Option<String>,
    pub description: Option<String>,
    pub rules_markdown: Option<String>,
    pub allowed_tools_json: Option<String>,
    pub system_prompt_template: Option<String>,
    /// Por qué cambió el rol; queda en su historial de versiones.
    #[serde(default)]
    pub change_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AgentCapability {
    pub revision_id: String,
    pub capability_id: String,
    pub declared_level: String,
    pub evidence_required: bool,
    pub is_verified: bool,
    pub verification_score: Option<f64>,
    pub last_verified_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AgentAssignment {
    pub assignment_id: String,
    pub agent_id: String,
    pub project_id: String,
    pub session_id: Option<String>,
    pub effective_policy_id: String,
    pub status: String,
    pub assigned_by: String,
    pub created_at: Option<NaiveDateTime>,
    pub expires_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AgentEvaluation {
    pub evaluation_id: String,
    pub revision_id: String,
    pub runtime_fingerprint: String,
    pub suite_id: String,
    pub suite_version: String,
    pub status: String,
    pub score: Option<f64>,
    pub evidence_uri: Option<String>,
    pub tokens_used: Option<i64>,
    pub cost_usd: Option<f64>,
    pub created_at: Option<NaiveDateTime>,
    pub expires_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AgentRun {
    pub run_id: String,
    pub agent_id: String,
    pub revision_id: String,
    pub runtime_fingerprint: String,
    pub effective_policy_id: String,
    pub project_id: String,
    pub story_id: Option<String>,
    pub context_manifest_sha256: String,
    pub lease_generation: i64,
    pub status: String,
    pub created_at: Option<NaiveDateTime>,
    pub completed_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AgentAuditEvent {
    pub event_id: String,
    pub actor_id: String,
    pub agent_id: String,
    pub revision_id: Option<String>,
    pub action: String,
    pub detail_json: String,
    pub created_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchRequest {
    pub task_description: String,
    pub required_capabilities: Vec<String>,
    #[serde(default)]
    pub optional_capabilities: Vec<String>,
    pub target_role: Option<String>,
    pub max_cost_usd_per_1k_tokens: Option<f64>,
    #[serde(default)]
    pub excluded_providers: Vec<String>,
    pub project_id: Option<String>,
    pub security_policy_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchCandidate {
    pub agent_id: String,
    pub name: String,
    pub role: String,
    pub provider: String,
    pub model_name: String,
    pub revision_id: String,
    pub version: i64,
    pub score: f64, // 0.0 - 100.0
    pub skill_match_score: f64,
    pub role_fit_score: f64,
    pub cost_fit_score: f64,
    pub reliability_score: f64,
    pub explanations: Vec<String>,
    pub matched_capabilities: Vec<String>,
    pub missing_optional_capabilities: Vec<String>,
    pub estimated_cost_usd_per_1k: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MatchFilterSummary {
    pub rejected_inactive: usize,
    pub rejected_missing_revision: usize,
    pub rejected_missing_capabilities: usize,
    pub rejected_cost_limit: usize,
    pub rejected_excluded_provider: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchResponse {
    pub total_candidates_evaluated: usize,
    pub qualifying_candidates_count: usize,
    pub candidates: Vec<MatchCandidate>,
    pub filter_summary: MatchFilterSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentEvaluationSummary {
    pub revision_id: String,
    pub total_evaluations: i64,
    pub passed_count: i64,
    pub failed_count: i64,
    pub avg_score: f64,
    pub last_evaluated_at: Option<String>,
    pub has_active_certification: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluationCaseResult {
    pub case_id: String,
    pub name: String,
    pub category: String, // "static_manifest", "adversarial_safety", "functional_capability", "egm_quality"
    pub passed: bool,
    pub score: f64, // 0.0 - 1.0
    pub details: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluationReport {
    pub evaluation_id: String,
    pub revision_id: String,
    pub runtime_fingerprint: String,
    pub suite_id: String,
    pub suite_version: String,
    pub status: String, // PASSED, FAILED, INCONCLUSIVE
    pub overall_score: f64, // 0.0 - 1.0
    pub cases: Vec<EvaluationCaseResult>,
    pub tokens_used: i64,
    pub cost_usd: f64,
    pub certified_capabilities: Vec<String>,
    pub expires_at: Option<String>,
    pub executed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentExportManifest {
    pub name: String,
    pub role: String,
    pub provider: String,
    pub model_name: String,
    pub temperature: f64,
    pub timeout_seconds: i64,
    pub max_tokens_per_run: i64,
    pub tags: Vec<String>,
    pub requested_tools: Vec<String>,
    pub system_prompt_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentExportCapability {
    pub capability_id: String,
    pub declared_level: String,
    pub is_verified: bool,
    pub verification_score: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentExportBundle {
    pub bundle_version: String,
    pub exported_at: String,
    pub agent: AgentExportManifest,
    pub instructions_markdown: String,
    pub capabilities: Vec<AgentExportCapability>,
    pub evaluations_summary: Option<AgentEvaluationSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentImportRequest {
    pub bundle_json: Option<String>,
    pub bundle: Option<AgentExportBundle>,
    pub target_name: Option<String>,
    pub target_role: Option<String>,
    pub target_project_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportAgentResponse {
    pub agent: Agent,
    pub draft_id: String,
    pub revision_id: Option<String>,
    pub warnings: Vec<String>,
}

// =========================================================================
// Refinement Studio Models (Sección 8 de la especificación)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct RefinementSession {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub goal: String,
    pub status: String,
    pub cost_budget_usd: f64,
    pub consumed_cost_usd: f64,
    pub max_agent_turns_per_round: i64,
    pub invitation_policy: String,
    pub created_at: Option<NaiveDateTime>,
    pub updated_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRefinementSessionRequest {
    pub id: Option<String>,
    pub project_id: String,
    pub title: String,
    pub goal: Option<String>,
    pub cost_budget_usd: Option<f64>,
    pub max_agent_turns_per_round: Option<i64>,
    pub invitation_policy: Option<String>,
    pub initial_participants: Option<Vec<AddRefinementParticipantRequest>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct RefinementParticipant {
    pub session_id: String,
    pub agent_id: String,
    pub revision_id: Option<String>,
    pub role_alias: String,
    pub joined_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddRefinementParticipantRequest {
    pub agent_id: String,
    pub revision_id: Option<String>,
    pub role_alias: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct RefinementMessage {
    pub id: String,
    pub session_id: String,
    pub sender_id: String,
    pub sender_type: String, // 'human' | 'agent' | 'coordinator'
    pub content: String,
    pub mentions_json: String,
    pub token_count: i64,
    pub cost_usd: f64,
    pub created_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRefinementMessageRequest {
    pub sender_id: String,
    pub sender_type: String,
    pub content: String,
    pub mentions: Option<Vec<String>>,
    pub token_count: Option<i64>,
    pub cost_usd: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct RefinementStoryDraft {
    pub id: String,
    pub session_id: String,
    pub title: String,
    pub description: String,
    pub acceptance_criteria: String,
    pub suggested_story_points: i64,
    pub status: String, // 'draft' | 'approved' | 'rejected'
    pub created_by_agent_id: Option<String>,
    pub approved_story_id: Option<String>,
    pub created_at: Option<NaiveDateTime>,
    pub updated_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRefinementStoryDraftRequest {
    pub title: String,
    pub description: Option<String>,
    pub acceptance_criteria: Option<String>,
    pub suggested_story_points: Option<i64>,
    pub created_by_agent_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateRefinementStoryDraftRequest {
    pub title: Option<String>,
    pub description: Option<String>,
    pub acceptance_criteria: Option<String>,
    pub suggested_story_points: Option<i64>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApproveRefinementStoryDraftRequest {
    pub epic_id: Option<String>,
    pub sprint_id: Option<String>,
    pub story_points: Option<i64>,
    pub tags: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefinementSessionDetail {
    pub session: RefinementSession,
    pub participants: Vec<RefinementParticipant>,
    pub messages: Vec<RefinementMessage>,
    pub drafts: Vec<RefinementStoryDraft>,
}

// =========================================================================
// Agent Factory Models (Sección 4 de la especificación)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AgentFactorySession {
    pub id: String,
    pub project_id: String,
    pub initial_prompt: String,
    pub status: String, // 'in_dialogue' | 'synthesized' | 'materialized' | 'abandoned'
    pub inferred_data_json: String,
    pub materialized_agent_id: Option<String>,
    pub created_at: Option<NaiveDateTime>,
    pub updated_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateAgentFactorySessionRequest {
    pub id: Option<String>,
    pub project_id: String,
    pub prompt: String,
    pub template_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AgentFactoryMessage {
    pub id: String,
    pub session_id: String,
    pub sender_type: String, // 'user' | 'assistant'
    pub content: String,
    pub questions_json: String,
    pub created_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateAgentFactoryMessageRequest {
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactoryQuestion {
    pub id: String,
    pub question: String,
    pub purpose: String,
    pub options: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferredAgentProfile {
    pub suggested_name: String,
    pub suggested_slug: String,
    pub suggested_role: String,
    pub suggested_stack: Vec<String>,
    pub suggested_provider: String,
    pub suggested_model: String,
    pub raw_instructions: String,
    pub declared_capabilities: Vec<String>,
    pub explicit_assumptions: Vec<String>,
    pub missing_aspects: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SynthesizedAgentProposal {
    pub session_id: String,
    pub name: String,
    pub slug: String,
    pub role: String,
    pub description: String,
    pub provider: String,
    pub model_name: String,
    pub instructions_markdown: String,
    pub capabilities: Vec<String>,
    pub assumptions_explanation: Vec<String>,
    pub questions_asked: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterializeAgentRequest {
    pub name: Option<String>,
    pub role: Option<String>,
    pub instructions_markdown: Option<String>,
    pub capabilities: Option<Vec<String>>,
    pub provider: Option<String>,
    pub model_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterializeAgentResponse {
    pub session_id: String,
    pub agent: Agent,
    pub draft_id: String,
    pub etag: i64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentFactorySessionDetail {
    pub session: AgentFactorySession,
    pub messages: Vec<AgentFactoryMessage>,
    pub proposal: Option<SynthesizedAgentProposal>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct DaemonState {
    pub id: String,
    pub is_enabled: bool,
    pub active_runs: i64,
    pub max_parallel_agents: i64,
    pub circuit_breaker_tripped: bool,
    pub trip_reason: Option<String>,
    pub total_runs_completed: i64,
    pub total_tokens_consumed: i64,
    pub total_cost_usd: f64,
    pub last_heartbeat: Option<String>,
    pub updated_at: Option<String>,
    pub active_agent_name: Option<String>,
    pub active_story_title: Option<String>,
    pub active_task_title: Option<String>,
    pub active_working_dir: Option<String>,
    pub active_started_at: Option<String>,
    pub autonomy_scope: Option<String>,
    pub target_project_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct DaemonRunLog {
    pub id: String,
    pub story_id: Option<String>,
    pub task_id: Option<String>,
    pub agent_id: Option<String>,
    pub role: Option<String>,
    pub event_type: String,
    pub status: String,
    pub message: String,
    pub tokens_used: i64,
    pub cost_usd: f64,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Notification {
    pub id: String,
    pub project_id: String,
    pub recipient_id: String,
    pub sender_id: Option<String>,
    pub sender_name: Option<String>,
    pub notification_type: String,
    pub title: String,
    pub content: String,
    pub link_url: Option<String>,
    pub is_read: bool,
    pub created_at: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_agent_models_serialization() {
        let rev = AgentRevision {
            revision_id: "rev-agent-1-v1".to_string(),
            agent_id: "agent-1".to_string(),
            version: 1,
            status: "PUBLISHED".to_string(),
            manifest_json: "{}".to_string(),
            instructions_markdown: "# Title".to_string(),
            instructions_sha256: "sha256-test".to_string(),
            content_sha256: "sha256-content".to_string(),
            created_by: "user-owner".to_string(),
            published_at: None,
            created_at: None,
        };
        let serialized = serde_json::to_string(&rev).expect("Should serialize AgentRevision");
        assert!(serialized.contains("rev-agent-1-v1"));

        let draft = AgentDraft {
            draft_id: "draft-agent-1".to_string(),
            agent_id: "agent-1".to_string(),
            base_revision_id: Some("rev-agent-1-v1".to_string()),
            content_json: "{}".to_string(),
            etag: 1,
            updated_by: "user-owner".to_string(),
            updated_at: None,
        };
        let draft_json = serde_json::to_string(&draft).expect("Should serialize AgentDraft");
        assert!(draft_json.contains("draft-agent-1"));
        assert!(draft_json.contains("\"etag\":1"));

        let eval_summary = AgentEvaluationSummary {
            revision_id: "rev-1".to_string(),
            total_evaluations: 2,
            passed_count: 2,
            failed_count: 0,
            avg_score: 0.95,
            last_evaluated_at: Some("2026-11-13T12:00:00".to_string()),
            has_active_certification: true,
        };
        let eval_json = serde_json::to_string(&eval_summary).unwrap();
        assert!(eval_json.contains("\"avg_score\":0.95"));
    }
}

