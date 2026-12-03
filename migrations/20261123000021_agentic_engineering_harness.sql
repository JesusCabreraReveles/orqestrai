-- Migración 21: Harness de Ingeniería con Agentes y Contención Determinista (Lauren Tan / v2)
-- Tablas para Invariant Registry, Constraint IR, Policies, Evidence Attestation y Feature Maps

CREATE TABLE IF NOT EXISTS project_invariants (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    domain TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    severity TEXT NOT NULL DEFAULT 'error' CHECK(severity IN ('critical', 'error', 'warning', 'advisory')),
    authority TEXT NOT NULL DEFAULT 'Architect Agent & PO',
    scope TEXT NOT NULL DEFAULT '*',
    condition TEXT NOT NULL,
    constraint_ir_yaml TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('draft', 'active', 'deprecated', 'superseded')),
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_invariants_project_status ON project_invariants(project_id, status);

CREATE TABLE IF NOT EXISTS evidence_attestations (
    id TEXT PRIMARY KEY,
    story_id TEXT NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
    commit_hash TEXT NOT NULL,
    verifier_id TEXT NOT NULL DEFAULT 'core-independent-verifier',
    exit_code INTEGER NOT NULL,
    command_executed TEXT NOT NULL,
    output_digest TEXT NOT NULL,
    provenance_signature TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'passed' CHECK(status IN ('passed', 'failed', 'tainted')),
    logs_excerpt TEXT,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_evidence_story_commit ON evidence_attestations(story_id, commit_hash);

CREATE TABLE IF NOT EXISTS feature_maps (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    feature_id TEXT NOT NULL,
    name TEXT NOT NULL,
    acceptance_contract TEXT NOT NULL,
    protected_oracle_file TEXT,
    linked_story_ids TEXT DEFAULT '[]',
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_feature_maps_project ON feature_maps(project_id, feature_id);
