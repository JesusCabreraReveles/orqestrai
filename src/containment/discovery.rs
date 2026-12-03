use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredCapabilities {
    pub language: String,
    pub linter_command: Option<String>,
    pub test_command: Option<String>,
    pub build_command: Option<String>,
    pub has_cargo: bool,
    pub has_package_json: bool,
    pub has_python: bool,
    pub has_swift: bool,
}

pub struct ProjectCapabilityDiscovery;

impl ProjectCapabilityDiscovery {
    pub fn discover<P: AsRef<Path>>(repo_path: P) -> DiscoveredCapabilities {
        let path = repo_path.as_ref();
        let cargo_toml = path.join("Cargo.toml");
        let package_json = path.join("package.json");
        let pyproject = path.join("pyproject.toml").exists() || path.join("requirements.txt").exists();
        let swift_package = path.join("Package.swift").exists() || path.join("project.pbxproj").exists();

        if cargo_toml.exists() {
            DiscoveredCapabilities {
                language: "Rust".to_string(),
                linter_command: Some("cargo clippy -- -D warnings".to_string()),
                test_command: Some("cargo test".to_string()),
                build_command: Some("cargo check".to_string()),
                has_cargo: true,
                has_package_json: package_json.exists(),
                has_python: false,
                has_swift: false,
            }
        } else if package_json.exists() {
            DiscoveredCapabilities {
                language: "TypeScript/JavaScript".to_string(),
                linter_command: Some("npm run lint".to_string()),
                test_command: Some("npm test".to_string()),
                build_command: Some("npm run build".to_string()),
                has_cargo: false,
                has_package_json: true,
                has_python: false,
                has_swift: false,
            }
        } else if swift_package {
            DiscoveredCapabilities {
                language: "Swift".to_string(),
                linter_command: Some("swiftlint --strict".to_string()),
                test_command: Some("swift test".to_string()),
                build_command: Some("swift build".to_string()),
                has_cargo: false,
                has_package_json: false,
                has_python: false,
                has_swift: true,
            }
        } else if pyproject {
            DiscoveredCapabilities {
                language: "Python".to_string(),
                linter_command: Some("ruff check .".to_string()),
                test_command: Some("pytest".to_string()),
                build_command: Some("python -m py_compile".to_string()),
                has_cargo: false,
                has_package_json: false,
                has_python: true,
                has_swift: false,
            }
        } else {
            DiscoveredCapabilities {
                language: "Unknown".to_string(),
                linter_command: None,
                test_command: None,
                build_command: None,
                has_cargo: false,
                has_package_json: false,
                has_python: false,
                has_swift: false,
            }
        }
    }
}
