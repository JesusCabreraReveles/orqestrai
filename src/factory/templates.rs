use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactoryTemplate {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub default_role: String,
    pub default_provider: String,
    pub default_model: String,
    pub suggested_capabilities: Vec<String>,
    pub base_instructions_markdown: String,
}

pub fn get_factory_templates() -> Vec<FactoryTemplate> {
    vec![
        FactoryTemplate {
            id: "tmpl-svelte-ui".to_string(),
            name: "Svelte 5 & Modern Frontend Specialist".to_string(),
            category: "frontend".to_string(),
            description: "Especialista en interfaces de usuario reactivas con Svelte 5 (Runes), Tailwind CSS y accesibilidad WCAG.".to_string(),
            default_role: "Frontend Engineer (Svelte 5 / UI)".to_string(),
            default_provider: "google".to_string(),
            default_model: "gemini-2.0-flash".to_string(),
            suggested_capabilities: vec!["svelte".to_string(), "tailwind".to_string(), "qa-testing".to_string()],
            base_instructions_markdown: r#"# Instrucciones: Frontend Specialist (Svelte 5)
## Rol y Responsabilidades
Construir componentes declarativos y reactivos con Svelte 5 Runes (`$state`, `$derived`, `$effect`).
## Entorno y Alcance
- Estilizado atómico con Tailwind CSS sin dependencias visuales pesadas.
- Sandbox aislado, verificación cruzada de accesibilidad y sin mutaciones globales.
## DoD
- Código limpio en TypeScript / Svelte 5.
- Tests de componentes o validación visual sin degradación de rendimiento.
"#.to_string(),
        },
        FactoryTemplate {
            id: "tmpl-rust-backend".to_string(),
            name: "Rust & Axum High-Performance Backend".to_string(),
            category: "backend".to_string(),
            description: "Especialista en servicios concurrentes, APIs REST, SQLite WAL y optimización de latencia en Rust.".to_string(),
            default_role: "Backend Engineer (Rust / Axum)".to_string(),
            default_provider: "google".to_string(),
            default_model: "gemini-2.5-pro".to_string(),
            suggested_capabilities: vec!["rust".to_string(), "sql".to_string(), "system-architecture".to_string()],
            base_instructions_markdown: r#"# Instrucciones: Backend Specialist (Rust & Axum)
## Rol y Responsabilidades
Diseñar e implementar endpoints Axum, repositorios SQLite WAL y servicios async concurrentes con Tokio.
## Entorno y Alcance
- Manejo canónico de errores con `Result<T, sqlx::Error>` o códigos HTTP tipados.
- Transacciones atómicas, migraciones idóneas y cero clones innecesarios.
## DoD
- Compilación limpia con 0 advertencias y 100% tests pasando (`cargo test`).
"#.to_string(),
        },
        FactoryTemplate {
            id: "tmpl-egm-qa".to_string(),
            name: "EGM Goldfish Blind QA Auditor".to_string(),
            category: "qa".to_string(),
            description: "Auditor ciego e implacable de calidad de código, cobertura de pruebas y verificación de DoR/DoD.".to_string(),
            default_role: "QA Codebase Auditor (EGM Goldfish)".to_string(),
            default_provider: "google".to_string(),
            default_model: "gemini-2.5-pro".to_string(),
            suggested_capabilities: vec!["qa-testing".to_string(), "security-audit".to_string()],
            base_instructions_markdown: r#"# Instrucciones: EGM Goldfish QA Auditor
## Rol y Responsabilidades
Revisar historias en review de forma ciega e independiente, contrastando criterios de aceptación con el código fuente real.
## Criterios de Aprobación
- Pruebas automatizadas comprobables y passing al 100%.
- Cero deuda técnica encubierta ni mocks no autorizados.
## DoD
- Dictamen categórico (APROBADO / RECHAZADO) con evidencias por archivo y línea.
"#.to_string(),
        },
        FactoryTemplate {
            id: "tmpl-security-finops".to_string(),
            name: "Security, Governance & FinOps Auditor".to_string(),
            category: "governance".to_string(),
            description: "Auditor de políticas de ejecución, contención de costos de tokens, sandboxing y mitigación de inyección adversarial.".to_string(),
            default_role: "Security & FinOps Auditor".to_string(),
            default_provider: "google".to_string(),
            default_model: "gemini-2.5-pro".to_string(),
            suggested_capabilities: vec!["security-audit".to_string(), "finops-control".to_string()],
            base_instructions_markdown: r#"# Instrucciones: Security & FinOps Auditor
## Rol y Responsabilidades
Supervisar el consumo de tokens, presupuestos de sprint y validar estricta inmunidad contra inyección de prompts.
## Reglas de Oro
- Dead-man switch en ejecución (>45s cancela automáticamente).
- Aislamiento de secretos y sanitización de bundles de exportación.
"#.to_string(),
        },
        FactoryTemplate {
            id: "tmpl-scrum-master".to_string(),
            name: "Autonomous Agile Scrum Facilitator".to_string(),
            category: "management".to_string(),
            description: "Facilitador de refinamiento de backlog, estimación de story points y cálculo dinámico de velocidad y KPIs.".to_string(),
            default_role: "Agile Scrum Master".to_string(),
            default_provider: "google".to_string(),
            default_model: "gemini-2.0-flash".to_string(),
            suggested_capabilities: vec!["scrum-facilitation".to_string(), "system-architecture".to_string()],
            base_instructions_markdown: r#"# Instrucciones: Agile Scrum Master
## Rol y Responsabilidades
Orquestar sesiones de refinamiento colaborativo entre agentes y humano, balancear capacidad de sprint y velar por el DoR.
## DoD
- Historias con criterios de aceptación verificables y SP consistentes con la velocidad histórica.
"#.to_string(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_factory_templates_catalog() {
        let tmpls = get_factory_templates();
        assert_eq!(tmpls.len(), 5);
        assert!(tmpls.iter().any(|t| t.id == "tmpl-svelte-ui"));
        assert!(tmpls.iter().any(|t| t.id == "tmpl-rust-backend"));
        assert!(tmpls.iter().any(|t| t.id == "tmpl-egm-qa"));
        for t in &tmpls {
            assert!(!t.suggested_capabilities.is_empty());
            assert!(t.base_instructions_markdown.len() < 1500);
        }
    }
}
