use serde::{Deserialize, Serialize};
use std::path::Path;
use tokio::process::Command;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct EvidenceAttestation {
    pub id: String,
    pub story_id: String,
    pub commit_hash: String,
    pub verifier_id: String,
    pub exit_code: i32,
    pub command_executed: String,
    pub output_digest: String,
    pub provenance_signature: String,
    pub status: String, // "passed", "failed", "tainted"
    pub logs_excerpt: Option<String>,
    pub created_at: Option<String>,
}

pub struct IndependentVerifier;

impl IndependentVerifier {
    pub async fn verify_commit<P: AsRef<Path>>(
        worktree_path: P,
        story_id: &str,
        commit_hash: &str,
        command_str: &str,
    ) -> Result<EvidenceAttestation, String> {
        let path = worktree_path.as_ref();
        if !path.exists() {
            return Err(format!("Worktree path does not exist: {:?}", path));
        }

        let parts: Vec<&str> = command_str.split_whitespace().collect();
        if parts.is_empty() {
            return Err("Empty verification command".to_string());
        }

        let program = parts[0];
        let args = &parts[1..];

        let output_res = Command::new(program)
            .args(args)
            .current_dir(path)
            .output()
            .await;

        let output = match output_res {
            Ok(o) => o,
            Err(e) => return Err(format!("Failed to spawn verification process: {}", e)),
        };

        let exit_code = output.status.code().unwrap_or(-1);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let full_output = format!("{}\n{}", stdout, stderr);

        // Compute sha256 output digest
        let mut hasher = Sha256::new();
        hasher.update(full_output.as_bytes());
        let output_digest = format!("{:x}", hasher.finalize());

        // Compute provenance signature (HMAC or deterministic digest of verifier + commit + exit_code)
        let mut sig_hasher = Sha256::new();
        sig_hasher.update(format!("core-independent-verifier:{}:{}:{}", story_id, commit_hash, exit_code).as_bytes());
        let provenance_signature = format!("sig-attest-{:x}", sig_hasher.finalize());

        let status = if exit_code == 0 {
            "passed".to_string()
        } else {
            "failed".to_string()
        };

        let logs_excerpt = if full_output.len() > 2000 {
            Some(full_output[..2000].to_string())
        } else {
            Some(full_output)
        };

        let attestation = EvidenceAttestation {
            id: format!("attest-{}", &uuid::Uuid::new_v4().to_string()[..8]),
            story_id: story_id.to_string(),
            commit_hash: commit_hash.to_string(),
            verifier_id: "core-independent-verifier".to_string(),
            exit_code,
            command_executed: command_str.to_string(),
            output_digest,
            provenance_signature,
            status,
            logs_excerpt,
            created_at: None,
        };

        Ok(attestation)
    }
}
