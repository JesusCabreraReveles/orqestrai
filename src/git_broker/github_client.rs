use serde::{Deserialize, Serialize};
use tracing::{info, warn};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubPrInfo {
    pub number: i64,
    pub html_url: String,
    pub title: String,
    pub state: String,
    pub draft: bool,
    pub head_sha: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChecksSummary {
    pub status: String, // "pending" | "success" | "failure" | "neutral"
    pub total_count: usize,
    pub success_count: usize,
    pub summary_text: String,
}

pub struct GitHubClient {
    client: reqwest::Client,
    base_url: String,
}

impl GitHubClient {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .user_agent("OrqestrAI-GitBroker/0.1.0 (Raspberry Pi ARM64; self-hosted)")
                .build()
                .unwrap_or_default(),
            base_url: "https://api.github.com".to_string(),
        }
    }

    /// Busca si ya existe un PR para la rama dada para evitar duplicaciones
    pub async fn find_existing_pr(
        &self,
        owner: &str,
        repo: &str,
        token: &str,
        head_branch: &str,
    ) -> Result<Option<GitHubPrInfo>, String> {
        let url = format!(
            "{}/repos/{}/{}/pulls?head={}:{}&state=all",
            self.base_url, owner, repo, owner, head_branch
        );

        let res = self
            .client
            .get(&url)
            .header("Authorization", format!("Bearer {}", token))
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| format!("Error de red al consultar PRs existentes: {:?}", e))?;

        if !res.status().is_success() {
            let status = res.status();
            let body = res.text().await.unwrap_or_default();
            warn!("GitHub API respondió {} al buscar PR: {}", status, body);
            return Ok(None);
        }

        let pulls: Vec<serde_json::Value> = res
            .json()
            .await
            .map_err(|e| format!("Error decodificando respuesta JSON de PRs: {:?}", e))?;

        if let Some(first) = pulls.first() {
            let number = first["number"].as_i64().unwrap_or(0);
            let html_url = first["html_url"].as_str().unwrap_or("").to_string();
            let title = first["title"].as_str().unwrap_or("").to_string();
            let state = first["state"].as_str().unwrap_or("open").to_string();
            let draft = first["draft"].as_bool().unwrap_or(false);
            let head_sha = first["head"]["sha"].as_str().map(|s| s.to_string());

            return Ok(Some(GitHubPrInfo {
                number,
                html_url,
                title,
                state,
                draft,
                head_sha,
            }));
        }

        Ok(None)
    }

    /// Abre un nuevo Draft Pull Request con plantilla estructurada de evidencias
    pub async fn create_draft_pr(
        &self,
        owner: &str,
        repo: &str,
        token: &str,
        head_branch: &str,
        base_branch: &str,
        title: &str,
        body: &str,
    ) -> Result<GitHubPrInfo, String> {
        // 1. Verificación previa de idempotencia (anti-duplicación)
        if let Ok(Some(existing)) = self.find_existing_pr(owner, repo, token, head_branch).await {
            info!("⚡ Reconciliado PR existente #{} en GitHub ({})", existing.number, existing.html_url);
            return Ok(existing);
        }

        let url = format!("{}/repos/{}/{}/pulls", self.base_url, owner, repo);
        let payload = serde_json::json!({
            "title": title,
            "body": body,
            "head": head_branch,
            "base": base_branch,
            "draft": true
        });

        let res = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", token))
            .header("Accept", "application/vnd.github+json")
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("Error al conectar con GitHub API: {:?}", e))?;

        if !res.status().is_success() {
            let status = res.status();
            let err_body = res.text().await.unwrap_or_default();
            
            // Si responde 422 "A pull request already exists", reintentamos consulta
            if status.as_u16() == 422 {
                if let Ok(Some(existing)) = self.find_existing_pr(owner, repo, token, head_branch).await {
                    return Ok(existing);
                }
            }
            return Err(format!("GitHub API rechazó la creación del PR ({}): {}", status, err_body));
        }

        let pr_json: serde_json::Value = res
            .json()
            .await
            .map_err(|e| format!("Error procesando respuesta de PR: {:?}", e))?;

        let number = pr_json["number"].as_i64().unwrap_or(0);
        let html_url = pr_json["html_url"].as_str().unwrap_or("").to_string();
        let pr_title = pr_json["title"].as_str().unwrap_or(title).to_string();
        let state = pr_json["state"].as_str().unwrap_or("open").to_string();
        let draft = pr_json["draft"].as_bool().unwrap_or(true);
        let head_sha = pr_json["head"]["sha"].as_str().map(|s| s.to_string());

        info!("🚀 Draft Pull Request #{} creado exitosamente en GitHub: {}", number, html_url);

        Ok(GitHubPrInfo {
            number,
            html_url,
            title: pr_title,
            state,
            draft,
            head_sha,
        })
    }

    /// Sondeo adaptativo de Checks CI/CD (GitHub Actions / Statuses)
    pub async fn get_commit_checks(
        &self,
        owner: &str,
        repo: &str,
        token: &str,
        head_sha: &str,
    ) -> Result<ChecksSummary, String> {
        let url = format!("{}/repos/{}/{}/commits/{}/check-runs", self.base_url, owner, repo, head_sha);

        let res = self
            .client
            .get(&url)
            .header("Authorization", format!("Bearer {}", token))
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| format!("Error consultando check-runs: {:?}", e))?;

        if !res.status().is_success() {
            // Si el repo no tiene GitHub Actions configurado o da error, retornamos neutral
            return Ok(ChecksSummary {
                status: "neutral".to_string(),
                total_count: 0,
                success_count: 0,
                summary_text: "Sin checks configurados en el repositorio".to_string(),
            });
        }

        let checks_json: serde_json::Value = res
            .json()
            .await
            .map_err(|e| format!("Error parseando checks: {:?}", e))?;

        let check_runs = checks_json["check_runs"].as_array();
        let total = check_runs.map(|r| r.len()).unwrap_or(0);

        if total == 0 {
            return Ok(ChecksSummary {
                status: "neutral".to_string(),
                total_count: 0,
                success_count: 0,
                summary_text: "0 checks registrados".to_string(),
            });
        }

        let mut success_count = 0;
        let mut has_failure = false;
        let mut has_pending = false;

        if let Some(runs) = check_runs {
            for run in runs {
                let status = run["status"].as_str().unwrap_or("");
                let conclusion = run["conclusion"].as_str().unwrap_or("");

                if status == "completed" && conclusion == "success" {
                    success_count += 1;
                } else if status == "completed" && (conclusion == "failure" || conclusion == "cancelled") {
                    has_failure = true;
                } else {
                    has_pending = true;
                }
            }
        }

        let overall_status = if has_failure {
            "failure"
        } else if has_pending {
            "pending"
        } else if success_count == total {
            "success"
        } else {
            "neutral"
        };

        Ok(ChecksSummary {
            status: overall_status.to_string(),
            total_count: total,
            success_count,
            summary_text: format!("{}/{} checks exitosos", success_count, total),
        })
    }
}
