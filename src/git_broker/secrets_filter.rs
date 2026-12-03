/// Filtro y validador de seguridad pre-publicación para evitar fuga de credenciales
/// en títulos, descripciones de PR, comentarios o diffs.

pub struct SecretScanResult {
    pub sanitized_text: String,
    pub secrets_found_count: usize,
    pub has_secrets: bool,
    pub detected_types: Vec<String>,
}

pub fn scan_and_sanitize(input: &str) -> SecretScanResult {
    let mut sanitized = input.to_string();
    let mut count = 0;
    let mut detected = Vec::new();

    // 1. GitHub Personal Access Tokens (ghp_ / github_pat_)
    if sanitized.contains("ghp_") || sanitized.contains("github_pat_") {
        let words: Vec<String> = sanitized.split_whitespace().map(|s| s.to_string()).collect();
        for w in &words {
            let clean_w = w.trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
            if (clean_w.starts_with("ghp_") && clean_w.len() >= 30)
                || (clean_w.starts_with("github_pat_") && clean_w.len() >= 40)
            {
                sanitized = sanitized.replace(clean_w, "[REDACTED_GITHUB_TOKEN]");
                count += 1;
                detected.push("GitHub PAT".to_string());
            }
        }
    }

    // 2. OpenAI / Anthropic API keys (sk- / sk-ant-)
    if sanitized.contains("sk-") {
        let words: Vec<String> = sanitized.split_whitespace().map(|s| s.to_string()).collect();
        for w in &words {
            let clean_w = w.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '_');
            if clean_w.starts_with("sk-") && clean_w.len() >= 24 {
                sanitized = sanitized.replace(clean_w, "[REDACTED_LLM_API_KEY]");
                count += 1;
                detected.push("LLM API Key".to_string());
            }
        }
    }

    // 3. Google AI Studio / Gemini API keys (AIzaSy...)
    if sanitized.contains("AIzaSy") {
        let words: Vec<String> = sanitized.split_whitespace().map(|s| s.to_string()).collect();
        for w in &words {
            let clean_w = w.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '_');
            if clean_w.starts_with("AIzaSy") && clean_w.len() >= 35 {
                sanitized = sanitized.replace(clean_w, "[REDACTED_GOOGLE_API_KEY]");
                count += 1;
                detected.push("Google API Key".to_string());
            }
        }
    }

    // 4. Claves privadas PEM / RSA / OpenSSH
    if sanitized.contains("BEGIN ") && sanitized.contains("PRIVATE KEY") {
        count += 1;
        detected.push("Private Key PEM".to_string());
        // Reemplazo de bloques de claves privadas
        sanitized = sanitized
            .lines()
            .map(|line| {
                if line.contains("PRIVATE KEY") || line.len() > 50 && !line.contains(' ') {
                    "[REDACTED_PRIVATE_KEY_BLOCK]"
                } else {
                    line
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
    }

    // 5. AWS Access Keys (AKIA...)
    if sanitized.contains("AKIA") {
        let words: Vec<String> = sanitized.split_whitespace().map(|s| s.to_string()).collect();
        for w in &words {
            let clean_w = w.trim_matches(|c: char| !c.is_alphanumeric());
            if clean_w.starts_with("AKIA") && clean_w.len() == 20 {
                sanitized = sanitized.replace(clean_w, "[REDACTED_AWS_KEY]");
                count += 1;
                detected.push("AWS Key".to_string());
            }
        }
    }

    SecretScanResult {
        sanitized_text: sanitized,
        secrets_found_count: count,
        has_secrets: count > 0,
        detected_types: detected,
    }
}
