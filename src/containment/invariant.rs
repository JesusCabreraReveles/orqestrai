use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvariantEnforcement {
    pub layer: String, // "l1_code", "l2_static", "l3_verification", "runtime"
    pub mechanism: String,
    pub rule: Option<String>,
    pub threshold_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConstraintIr {
    pub id: String,
    pub project_id: String,
    pub domain: String,
    pub severity: String, // "critical", "error", "warning", "advisory"
    pub authority: String,
    pub scope: String,
    pub condition: String,
    pub enforcement: Vec<InvariantEnforcement>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ProjectInvariant {
    pub id: String,
    pub project_id: String,
    pub domain: String,
    pub title: String,
    pub description: String,
    pub severity: String,
    pub authority: String,
    pub scope: String,
    pub condition: String,
    pub constraint_ir_yaml: String,
    pub status: String,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

impl ConstraintIr {
    pub fn parse_json(json_str: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json_str)
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}
