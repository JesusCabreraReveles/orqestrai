//! Flujo git por sprint: una rama de integración `sprint-N` por repo (creada desde el tronco),
//! una rama + worktree aislado por historia, y squash a la rama de sprint cuando QA aprueba.
//!
//! Nada de esto hace push ni abre PRs: al cerrar el sprint se abre un único PR por repo
//! `sprint-N -> default_branch`. La carpeta principal del repo (la del usuario) nunca se
//! cambia de rama ni se le pisan cambios: los agentes trabajan en worktrees aparte.

use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::process::Command;

/// Serializa las operaciones git que mueven refs (crear ramas, worktrees, squash).
pub static GIT_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Archivos ignorados por git que la carpeta principal tiene y un worktree necesita para
/// compilar o correr tests. Se copian (o se enlazan, en el caso de entornos virtuales).
const LOCAL_FILES_TO_COPY: &[&str] = &[".env", "local.properties", "local-stack/.env"];
const LOCAL_DIRS_TO_LINK: &[&str] = &[".venv", "venv"];

pub async fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    git_timeout(dir, args, 120).await
}

pub async fn git_timeout(dir: &Path, args: &[&str], secs: u64) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
    let out = tokio::time::timeout(Duration::from_secs(secs), cmd.output())
        .await
        .map_err(|_| format!("git {} excedió {}s en {}", args.join(" "), secs, dir.display()))?
        .map_err(|e| format!("no se pudo ejecutar git: {}", e))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(format!(
            "git {} falló en {}: {}",
            args.join(" "),
            dir.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

async fn ref_exists(dir: &Path, r: &str) -> bool {
    git(dir, &["rev-parse", "--verify", "--quiet", &format!("{}^{{commit}}", r)]).await.is_ok()
}

fn slugify(s: &str, max_words: usize) -> String {
    let folded: String = s
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            'ñ' => 'n',
            c if c.is_ascii_alphanumeric() => c,
            _ => ' ',
        })
        .collect();
    folded.split_whitespace().take(max_words).collect::<Vec<_>>().join("-")
}

/// "Sprint 4: Teams de punta a punta" -> "sprint-4". Si el nombre no trae número, usa el id.
pub fn sprint_branch_name(sprint_name: &str, sprint_id: &str) -> String {
    let lower = sprint_name.to_lowercase();
    if let Some(pos) = lower.find("sprint") {
        let digits: String = lower[pos + 6..]
            .trim_start()
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if !digits.is_empty() {
            return format!("sprint-{}", digits);
        }
    }
    format!("sprint-{}", slugify(sprint_id, 3))
}

/// Extrae el código de la historia ("PROJ-S3-05f") del título, si lo hay.
pub fn story_code(title: &str) -> Option<String> {
    let head = title.split(':').next()?.trim();
    let token = head.split_whitespace().last()?;
    let ok = token.contains('-')
        && token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '/')
        && token.chars().any(|c| c.is_ascii_digit());
    ok.then(|| token.replace('/', "-"))
}

/// "PROJ-S3-05f: Outbox transaccional de revocaciones" -> "story/proj-s3-05f-outbox-transaccional-de"
pub fn story_branch_name(title: &str, story_id: &str) -> String {
    let rest = title.splitn(2, ':').nth(1).unwrap_or(title);
    let code = story_code(title).unwrap_or_else(|| story_id.to_string());
    let slug = slugify(rest, 3);
    if slug.is_empty() {
        format!("story/{}", slugify(&code, 6))
    } else {
        format!("story/{}-{}", slugify(&code, 6), slug)
    }
}

pub fn worktrees_root() -> PathBuf {
    if let Ok(dir) = std::env::var("ORQESTRAI_WORKTREES_DIR") {
        return PathBuf::from(dir);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(home).join(".orqestrai").join("worktrees")
}

pub fn worktree_path_for(repo_name: &str, story_branch: &str) -> PathBuf {
    worktree_path_in(&worktrees_root(), repo_name, story_branch)
}

pub fn worktree_path_in(root: &Path, repo_name: &str, story_branch: &str) -> PathBuf {
    root.join(slugify(repo_name, 8)).join(story_branch.replace('/', "-"))
}

/// Crea `sprint_branch` desde el tronco actualizado (origin/<default> si existe; si no, local).
/// Idempotente: si ya existe, no la toca. Devuelve una descripción de la base usada.
pub async fn ensure_sprint_branch(repo: &Path, default_branch: &str, sprint_branch: &str) -> Result<String, String> {
    ensure_sprint_branch_with_base(repo, default_branch, sprint_branch, &[]).await
}

/// Como `ensure_sprint_branch`, pero al crearla integra además `base_refs`: trabajo TERMINADO de
/// sprints anteriores que aún no llegó al tronco (no WIP). Cada ref entra con un merge `--no-ff`
/// propio para que quede registrado qué se tomó como base. Si alguno choca, no se crea la rama.
pub async fn ensure_sprint_branch_with_base(repo: &Path, default_branch: &str, sprint_branch: &str, base_refs: &[String]) -> Result<String, String> {
    if ref_exists(repo, &format!("refs/heads/{}", sprint_branch)).await {
        return Ok(format!("'{}' ya existía", sprint_branch));
    }
    // fetch best-effort: sin red o sin credenciales seguimos con la copia local
    let fetched = git_timeout(repo, &["fetch", "--quiet", "origin", default_branch], 60).await.is_ok();
    let remote = format!("origin/{}", default_branch);
    let base = if fetched && ref_exists(repo, &remote).await {
        remote
    } else if ref_exists(repo, default_branch).await {
        default_branch.to_string()
    } else if ref_exists(repo, &remote).await {
        remote
    } else {
        return Err(format!(
            "No existe la rama por defecto '{}' (ni local ni en origin) en {}. Corrige default_branch en el catálogo de repositorios.",
            default_branch,
            repo.display()
        ));
    };
    for r in base_refs {
        if !ref_exists(repo, r).await {
            return Err(format!("La base de sprint '{}' no existe en {}. Corrige sprint_base_refs en el catálogo de repositorios.", r, repo.display()));
        }
    }
    if base_refs.is_empty() {
        git(repo, &["branch", "--no-track", sprint_branch, &base]).await?;
        return Ok(format!("'{}' creada desde '{}'{}", sprint_branch, base, if fetched { "" } else { " (sin fetch)" }));
    }

    // Integrar la base en un worktree temporal desacoplado; la rama solo se crea si todo entra limpio.
    let tmp = std::env::temp_dir().join(format!("orq-sprint-base-{}", uuid::Uuid::new_v4()));
    let tmp_s = tmp.to_string_lossy().to_string();
    git(repo, &["worktree", "add", "-q", "--detach", &tmp_s, &base]).await?;
    let res = async {
        for r in base_refs {
            let msg = format!(
                "chore({}): base — integra {} (trabajo terminado de sprints anteriores que no está en {})",
                sprint_branch, r, base
            );
            if let Err(e) = git(&tmp, &["merge", "--no-ff", "-q", "-m", &msg, r]).await {
                let _ = git(&tmp, &["merge", "--abort"]).await;
                return Err(format!("La base '{}' choca al integrarla sobre '{}': {}", r, base, e));
            }
        }
        head_commit(&tmp).await
    }
    .await;
    let _ = git(repo, &["worktree", "remove", "--force", &tmp_s]).await;
    let _ = git(repo, &["worktree", "prune"]).await;
    let tip = res?;
    git(repo, &["branch", "--no-track", sprint_branch, &tip]).await?;
    Ok(format!(
        "'{}' creada desde '{}' + base [{}]{}",
        sprint_branch,
        base,
        base_refs.join(", "),
        if fetched { "" } else { " (sin fetch)" }
    ))
}

/// Crea (o reutiliza) el worktree de la historia en la rama `story_branch`, partiendo de `sprint_branch`.
pub async fn ensure_story_worktree(repo: &Path, sprint_branch: &str, story_branch: &str, wt: &Path) -> Result<(), String> {
    if wt.join(".git").exists() {
        let head = current_branch(wt).await?;
        if head == story_branch {
            return Ok(());
        }
        return Err(format!(
            "El worktree {} existe pero está en '{}' en vez de '{}'",
            wt.display(),
            head,
            story_branch
        ));
    }
    let _ = git(repo, &["worktree", "prune"]).await;
    if let Some(parent) = wt.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|e| format!("no se pudo crear {}: {}", parent.display(), e))?;
    }
    let wt_s = wt.to_string_lossy().to_string();
    if ref_exists(repo, &format!("refs/heads/{}", story_branch)).await {
        git(repo, &["worktree", "add", &wt_s, story_branch]).await?;
    } else {
        git(repo, &["worktree", "add", "-b", story_branch, &wt_s, sprint_branch]).await?;
    }
    link_local_files(repo, wt).await;
    Ok(())
}

/// Rutas relativas configuradas en `project_repositories.local_files` (una por línea o con comas).
/// Descarta rutas absolutas y las que salen del repo (`..`), y quita duplicados.
pub fn parse_local_files(raw: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for f in raw.split(|c| c == '\n' || c == ',').map(str::trim).filter(|f| !f.is_empty()) {
        let p = Path::new(f);
        let safe = p.is_relative()
            && p.components().all(|c| matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir));
        if safe && !out.iter().any(|o| o == f) {
            out.push(f.to_string());
        }
    }
    out
}

/// Copia al worktree los archivos locales extra configurados para el repo (si existen en la carpeta
/// principal y faltan en el worktree). Sirve también para worktrees creados antes de configurarlos.
pub async fn copy_extra_local_files(repo: &Path, wt: &Path, files: &[String]) {
    for f in files {
        copy_local_file(repo, wt, f).await;
    }
}

async fn copy_local_file(repo: &Path, wt: &Path, f: &str) {
    let src = repo.join(f);
    let dst = wt.join(f);
    if src.is_file() && !dst.exists() {
        if let Some(p) = dst.parent() {
            let _ = tokio::fs::create_dir_all(p).await;
        }
        if tokio::fs::copy(&src, &dst).await.is_ok() {
            drop_if_not_ignored(wt, f, &dst).await;
        }
    }
}

async fn link_local_files(repo: &Path, wt: &Path) {
    for f in LOCAL_FILES_TO_COPY {
        copy_local_file(repo, wt, f).await;
    }
    #[cfg(unix)]
    for d in LOCAL_DIRS_TO_LINK {
        let src = repo.join(d);
        let dst = wt.join(d);
        if src.is_dir() && !dst.exists() && std::os::unix::fs::symlink(&src, &dst).is_ok() {
            drop_if_not_ignored(wt, d, &dst).await;
        }
    }
}

/// Un archivo local copiado al worktree (secretos, entornos virtuales) jamás debe poder commitearse.
/// Ojo: un patrón `venv/` no cubre un symlink `venv`, así que se comprueba con git, no se supone.
async fn drop_if_not_ignored(wt: &Path, rel: &str, dst: &Path) {
    if git(wt, &["check-ignore", "-q", "--no-index", rel]).await.is_err() {
        let _ = tokio::fs::remove_file(dst).await;
        println!("⚠️ [Git Flow] '{}' no está ignorado por git en {}; no se copia al worktree.", rel, wt.display());
    }
}

pub async fn current_branch(dir: &Path) -> Result<String, String> {
    git(dir, &["rev-parse", "--abbrev-ref", "HEAD"]).await
}

pub async fn head_commit(dir: &Path) -> Result<String, String> {
    git(dir, &["rev-parse", "HEAD"]).await
}

pub async fn is_dirty(dir: &Path) -> Result<bool, String> {
    Ok(!git(dir, &["status", "--porcelain"]).await?.is_empty())
}

/// Commitea lo que el agente haya dejado sin commitear, para que no se pierda nada.
pub async fn autocommit(dir: &Path, message: &str) -> Result<bool, String> {
    if !is_dirty(dir).await? {
        return Ok(false);
    }
    git(dir, &["add", "-A"]).await?;
    git(dir, &["commit", "--no-verify", "-q", "-m", message]).await?;
    Ok(true)
}

/// Deshace cualquier cosa que haya tocado un turno que no debía modificar el código (QA).
pub async fn restore_to(dir: &Path, commit: &str) -> Result<(), String> {
    git(dir, &["reset", "--hard", "-q", commit]).await?;
    git(dir, &["clean", "-fdq"]).await?;
    Ok(())
}

pub async fn diff_stat(dir: &Path, sprint_branch: &str) -> Result<String, String> {
    git(dir, &["diff", "--stat", &format!("{}...HEAD", sprint_branch)]).await
}

pub async fn log_since(dir: &Path, sprint_branch: &str) -> Result<String, String> {
    git(dir, &["log", "--format=- %h %s", &format!("{}..HEAD", sprint_branch)]).await
}

#[derive(Debug, PartialEq)]
pub enum MergeOutcome {
    /// Commit squash creado en la rama de sprint
    Merged(String),
    /// La rama de la historia no difiere de la de sprint
    NothingToMerge,
}

/// Rebasa la historia sobre la rama de sprint y crea UN commit squash en la rama de sprint.
/// No hace checkout de nada en la carpeta del usuario:
/// - si la rama de sprint está abierta en algún worktree (p. ej. la carpeta principal, para revisión),
///   se avanza ahí con `merge --ff-only` (git nunca pisa cambios locales; si chocan, falla);
/// - si no está abierta en ningún lado, se mueve la ref con `update-ref` atómico.
pub async fn squash_into_sprint(repo: &Path, wt: &Path, sprint_branch: &str, message: &str) -> Result<MergeOutcome, String> {
    integrate_into_sprint(repo, wt, sprint_branch, message, false).await
}

/// Igual que `squash_into_sprint`; con `preserve_commits` crea un merge `--no-ff` (dos padres) que
/// conserva los commits de la historia, para historias que exigen un commit por sub-entrega.
pub async fn integrate_into_sprint(repo: &Path, wt: &Path, sprint_branch: &str, message: &str, preserve_commits: bool) -> Result<MergeOutcome, String> {
    // 1. Rebase de la historia sobre la punta actual de sprint (otras historias pudieron entrar antes)
    if let Err(e) = git(wt, &["rebase", "-q", sprint_branch]).await {
        let _ = git(wt, &["rebase", "--abort"]).await;
        return Err(format!("Conflicto al rebasar sobre '{}': {}", sprint_branch, e));
    }
    if git(wt, &["diff", "--quiet", sprint_branch, "HEAD"]).await.is_ok() {
        return Ok(MergeOutcome::NothingToMerge);
    }

    // 2. Commit squash: árbol final de la historia con padre = punta de sprint
    let parent = git(repo, &["rev-parse", &format!("refs/heads/{}", sprint_branch)]).await?;
    let tree = git(wt, &["rev-parse", "HEAD^{tree}"]).await?;
    let new_commit = if preserve_commits {
        let story_head = git(wt, &["rev-parse", "HEAD"]).await?;
        git(repo, &["commit-tree", &tree, "-p", &parent, "-p", &story_head, "-m", message]).await?
    } else {
        git(repo, &["commit-tree", &tree, "-p", &parent, "-m", message]).await?
    };

    // 3. Avanzar la rama de sprint
    advance_branch(repo, sprint_branch, &new_commit, &parent).await?;
    Ok(MergeOutcome::Merged(new_commit))
}

/// Mueve `branch` de `parent` a `new_commit` (que desciende de `parent`) sin hacer checkout:
/// fast-forward en la carpeta que la tenga abierta, o `update-ref` atómico si no está abierta.
async fn advance_branch(repo: &Path, branch: &str, new_commit: &str, parent: &str) -> Result<(), String> {
    match worktree_with_branch(repo, branch).await? {
        Some(checkout) => {
            git(&checkout, &["merge", "--ff-only", "-q", new_commit]).await.map_err(|e| {
                format!(
                    "La carpeta {} tiene '{}' abierta con cambios locales que chocan: {}",
                    checkout.display(),
                    branch,
                    e
                )
            })?;
        }
        None => {
            git(repo, &["update-ref", &format!("refs/heads/{}", branch), new_commit, parent]).await?;
        }
    }
    Ok(())
}

/// Revierte `commit` en `branch` con un commit nuevo (sin reescribir historia), usando un worktree
/// temporal desacoplado para no tocar ninguna carpeta de trabajo. Devuelve el commit de revert.
pub async fn revert_on_branch(repo: &Path, branch: &str, commit: &str, message: &str) -> Result<String, String> {
    let parent = git(repo, &["rev-parse", &format!("refs/heads/{}", branch)]).await?;
    let tmp = std::env::temp_dir().join(format!("orq-revert-{}", uuid::Uuid::new_v4()));
    let tmp_s = tmp.to_string_lossy().to_string();
    git(repo, &["worktree", "add", "-q", "--detach", &tmp_s, &parent]).await?;
    let res = async {
        git(&tmp, &["revert", "--no-edit", "--no-commit", commit]).await
            .map_err(|e| format!("No se pudo revertir {} (lo integrado después lo toca): {}", commit, e))?;
        git(&tmp, &["commit", "-q", "--no-verify", "-m", message]).await?;
        head_commit(&tmp).await
    }
    .await;
    if res.is_err() {
        let _ = git(&tmp, &["revert", "--abort"]).await;
    }
    let _ = git(repo, &["worktree", "remove", "--force", &tmp_s]).await;
    let _ = git(repo, &["worktree", "prune"]).await;
    let new_commit = res?;
    advance_branch(repo, branch, &new_commit, &parent).await?;
    Ok(new_commit)
}

async fn worktree_with_branch(repo: &Path, branch: &str) -> Result<Option<PathBuf>, String> {
    let list = git(repo, &["worktree", "list", "--porcelain"]).await?;
    let target = format!("branch refs/heads/{}", branch);
    let mut current: Option<PathBuf> = None;
    for line in list.lines() {
        if let Some(p) = line.strip_prefix("worktree ") {
            current = Some(PathBuf::from(p));
        } else if line == target {
            return Ok(current);
        }
    }
    Ok(None)
}

/// Borra el worktree y la rama local de la historia (tras el squash ya no hacen falta).
pub async fn remove_story_worktree(repo: &Path, wt: &Path, story_branch: &str) -> Result<(), String> {
    if wt.exists() {
        git(repo, &["worktree", "remove", "--force", &wt.to_string_lossy()]).await?;
    }
    let _ = git(repo, &["worktree", "prune"]).await;
    git(repo, &["branch", "-D", story_branch]).await.map(|_| ())
}

/// Extrae la sección "CÓMO PROBARLO:" que el agente deja al final de su respuesta.
pub fn extract_how_to_test(output: &str) -> Option<String> {
    let lower = output.to_lowercase();
    let idx = ["cómo probarlo", "como probarlo"].iter().filter_map(|k| lower.rfind(k)).max()?;
    let after = &output[idx..];
    let body = after.splitn(2, '\n').nth(1).unwrap_or("").trim();
    let body = body.trim_start_matches(|c: char| c == ':' || c == '*' || c.is_whitespace());
    if body.is_empty() {
        return None;
    }
    Some(body.chars().take(1500).collect())
}

#[derive(Debug, PartialEq)]
pub enum QaVerdict {
    Approved,
    Rejected(String),
}

/// Busca la última línea `VEREDICTO: APROBADA` / `VEREDICTO: RECHAZADA — motivo`.
pub fn parse_qa_verdict(output: &str) -> Option<QaVerdict> {
    let line = output
        .lines()
        .rev()
        .map(|l| l.trim().trim_matches(|c| c == '*' || c == '`').trim())
        .find(|l| l.to_uppercase().starts_with("VEREDICTO"))?;
    let rest = line.splitn(2, ':').nth(1).unwrap_or("").trim();
    let upper = rest.to_uppercase();
    if upper.starts_with("RECHAZADA") {
        let reason = rest["RECHAZADA".len()..]
            .trim_start_matches(|c: char| c == '—' || c == '-' || c == ':' || c.is_whitespace())
            .trim();
        Some(QaVerdict::Rejected(if reason.is_empty() { "sin motivo".into() } else { reason.to_string() }))
    } else if upper.starts_with("APROBADA") {
        Some(QaVerdict::Approved)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(sprint_branch_name("Sprint 4: Exportación de reportes", "sprint-1a2b3c4d"), "sprint-4");
        assert_eq!(sprint_branch_name("Hardening", "sprint-1a2b3c4d"), "sprint-sprint-1a2b3c4d");
        assert_eq!(
            story_branch_name("PROJ-S3-05f: Outbox transaccional de revocaciones (migración 050)", "story-x"),
            "story/proj-s3-05f-outbox-transaccional-de"
        );
        assert_eq!(
            story_branch_name("PROJ-S3-01/02/04-ENT: Entregar el backend", "story-x"),
            "story/proj-s3-01-02-04-ent-entregar-el-backend"
        );
        assert_eq!(story_branch_name("Sin código aquí", "story-abc"), "story/story-abc-sin-codigo-aqui");
    }

    #[test]
    fn verdicts() {
        assert_eq!(parse_qa_verdict("bla\n**VEREDICTO: APROBADA**"), Some(QaVerdict::Approved));
        assert_eq!(
            parse_qa_verdict("x\nVEREDICTO: RECHAZADA — falta el test de 049\n"),
            Some(QaVerdict::Rejected("falta el test de 049".into()))
        );
        assert_eq!(parse_qa_verdict("todo bien"), None);
        assert_eq!(
            extract_how_to_test("Hecho.\n\nCÓMO PROBARLO:\n1. Entra como B\n2. Acepta").as_deref(),
            Some("1. Entra como B\n2. Acepta")
        );
    }

    async fn sh(dir: &Path, args: &[&str]) {
        git(dir, args).await.unwrap();
    }

    async fn setup_repo() -> PathBuf {
        let root = std::env::temp_dir().join(format!("orq-git-{}", uuid::Uuid::new_v4()));
        let repo = root.join("repo");
        tokio::fs::create_dir_all(&repo).await.unwrap();
        sh(&repo, &["init", "-q", "-b", "develop"]).await;
        sh(&repo, &["config", "user.email", "t@t"]).await;
        sh(&repo, &["config", "user.name", "t"]).await;
        tokio::fs::write(repo.join("a.txt"), "uno\n").await.unwrap();
        tokio::fs::write(repo.join(".env"), "SECRET=1\n").await.unwrap();
        tokio::fs::write(repo.join(".gitignore"), ".env\n.venv\nvenv/\nApp.xcodeproj/**/Package.resolved\n").await.unwrap();
        let resolved = repo.join("App.xcodeproj/project.xcworkspace/xcshareddata/swiftpm");
        tokio::fs::create_dir_all(&resolved).await.unwrap();
        tokio::fs::write(resolved.join("Package.resolved"), "{\"pins\":[]}\n").await.unwrap();
        tokio::fs::create_dir_all(repo.join("venv")).await.unwrap();
        tokio::fs::create_dir_all(repo.join(".venv")).await.unwrap();
        sh(&repo, &["add", "-A"]).await;
        sh(&repo, &["commit", "-q", "-m", "init"]).await;
        repo
    }

    #[tokio::test]
    async fn full_story_flow() {
        let repo = setup_repo().await;
        let root = repo.parent().unwrap().join("wt");
        let worktree_path_for = |r: &str, b: &str| worktree_path_in(&root, r, b);

        // sprint desde develop (sin remoto)
        let desc = ensure_sprint_branch(&repo, "develop", "sprint-4").await.unwrap();
        assert!(desc.contains("creada desde 'develop'"), "{}", desc);
        assert!(ensure_sprint_branch(&repo, "develop", "sprint-4").await.unwrap().contains("ya existía"));
        assert!(ensure_sprint_branch(&repo, "master", "sprint-9").await.is_err());

        // base explícita: una rama terminada que no está en el tronco entra con su propio merge
        sh(&repo, &["checkout", "-q", "-b", "feature/s2-hecho"]).await;
        tokio::fs::write(repo.join("s2.txt"), "s2\n").await.unwrap();
        sh(&repo, &["add", "s2.txt"]).await;
        sh(&repo, &["commit", "-q", "-m", "feat: s2 terminado"]).await;
        sh(&repo, &["checkout", "-q", "-b", "feature/choca", "develop"]).await;
        tokio::fs::write(repo.join("s2.txt"), "otra cosa\n").await.unwrap();
        sh(&repo, &["add", "s2.txt"]).await;
        sh(&repo, &["commit", "-q", "-m", "choca"]).await;
        sh(&repo, &["checkout", "-q", "develop"]).await;
        let d = ensure_sprint_branch_with_base(&repo, "develop", "sprint-5", &["feature/s2-hecho".to_string()]).await.unwrap();
        assert!(d.contains("+ base [feature/s2-hecho]"), "{}", d);
        assert_eq!(git(&repo, &["show", "sprint-5:s2.txt"]).await.unwrap(), "s2");
        assert!(git(&repo, &["log", "-1", "--format=%s", "sprint-5"]).await.unwrap().contains("base — integra feature/s2-hecho"));
        // conflicto: no se crea la rama y no queda basura
        let e = ensure_sprint_branch_with_base(&repo, "develop", "sprint-6", &["feature/s2-hecho".to_string(), "feature/choca".to_string()]).await.unwrap_err();
        assert!(e.contains("choca"), "{}", e);
        assert!(!ref_exists(&repo, "refs/heads/sprint-6").await);
        assert!(!git(&repo, &["worktree", "list"]).await.unwrap().contains("orq-sprint-base"));
        assert!(ensure_sprint_branch_with_base(&repo, "develop", "sprint-7", &["no-existe".to_string()]).await.unwrap_err().contains("no existe"));
        assert_eq!(current_branch(&repo).await.unwrap(), "develop");

        // dos historias en paralelo, la carpeta principal se queda en develop
        let wt1 = worktree_path_for("repo", "story/s1");
        let wt2 = worktree_path_for("repo", "story/s2");
        ensure_story_worktree(&repo, "sprint-4", "story/s1", &wt1).await.unwrap();
        ensure_story_worktree(&repo, "sprint-4", "story/s2", &wt2).await.unwrap();
        ensure_story_worktree(&repo, "sprint-4", "story/s1", &wt1).await.unwrap(); // idempotente
        assert!(wt1.join(".env").exists(), ".env ignorado debe copiarse al worktree");
        assert!(!wt1.join("venv").exists(), "'venv/' no cubre un symlink: no debe enlazarse");
        assert!(wt1.join(".venv").exists(), "'.venv' sí está ignorado: se enlaza");
        // archivos locales extra configurados por repo: se crean las carpetas; lo no ignorado o inseguro no se copia
        let extra = parse_local_files(
            "App.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved, ../fuera.txt\n/etc/hosts\nsuelto.txt",
        );
        tokio::fs::write(repo.join("suelto.txt"), "sin ignorar\n").await.unwrap();
        assert_eq!(extra.len(), 2, "{:?}", extra);
        copy_extra_local_files(&repo, &wt1, &extra).await;
        assert!(wt1.join("App.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved").is_file());
        assert!(!wt1.join("suelto.txt").exists(), "un archivo no ignorado nunca se copia (podría commitearse)");
        let _ = tokio::fs::remove_file(repo.join("suelto.txt")).await;
        assert!(!is_dirty(&wt1).await.unwrap(), "lo copiado no debe aparecer como cambio");
        assert_eq!(current_branch(&repo).await.unwrap(), "develop");

        tokio::fs::write(wt1.join("b.txt"), "historia 1\n").await.unwrap();
        assert!(autocommit(&wt1, "wip 1").await.unwrap());
        tokio::fs::write(wt1.join("b.txt"), "historia 1 v2\n").await.unwrap();
        autocommit(&wt1, "wip 2").await.unwrap();
        tokio::fs::write(wt2.join("c.txt"), "historia 2\n").await.unwrap();
        autocommit(&wt2, "wip s2").await.unwrap();

        // squash s1 (sprint no está abierta en ningún lado -> update-ref)
        let r1 = squash_into_sprint(&repo, &wt1, "sprint-4", "feat(S1): uno").await.unwrap();
        assert!(matches!(r1, MergeOutcome::Merged(_)));
        // s2 se rebasa sobre la punta nueva
        let r2 = squash_into_sprint(&repo, &wt2, "sprint-4", "feat(S2): dos").await.unwrap();
        assert!(matches!(r2, MergeOutcome::Merged(_)));
        let log = git(&repo, &["log", "--format=%s", "sprint-4"]).await.unwrap();
        assert_eq!(log, "feat(S2): dos\nfeat(S1): uno\ninit", "un commit por historia");

        // conservar-commits: merge --no-ff con los commits de la historia a la vista
        let wtp = worktree_path_for("repo", "story/sp");
        ensure_story_worktree(&repo, "sprint-4", "story/sp", &wtp).await.unwrap();
        for (f, m) in [("p1.txt", "feat(S3-02): modelo"), ("p2.txt", "feat(S3-04): tests"), ("p3.txt", "feat(S3-01): stack")] {
            tokio::fs::write(wtp.join(f), m).await.unwrap();
            autocommit(&wtp, m).await.unwrap();
        }
        let MergeOutcome::Merged(mc) = integrate_into_sprint(&repo, &wtp, "sprint-4", "feat(ENT): entrega", true).await.unwrap() else { panic!() };
        assert_eq!(git(&repo, &["rev-list", "--parents", "-n1", &mc]).await.unwrap().split_whitespace().count(), 3, "merge de dos padres");
        let firsts = git(&repo, &["log", "--format=%s", "--first-parent", "-2", "sprint-4"]).await.unwrap();
        assert_eq!(firsts, "feat(ENT): entrega\nfeat(S2): dos", "en primer padre: una entrada por historia");
        let all = git(&repo, &["log", "--format=%s", "sprint-4"]).await.unwrap();
        assert!(all.contains("feat(S3-02): modelo") && all.contains("feat(S3-01): stack"), "{}", all);
        remove_story_worktree(&repo, &wtp, "story/sp").await.unwrap();
        assert_eq!(git(&repo, &["show", "sprint-4:b.txt"]).await.unwrap(), "historia 1 v2");
        assert_eq!(current_branch(&repo).await.unwrap(), "develop", "la carpeta del usuario no se mueve");

        remove_story_worktree(&repo, &wt1, "story/s1").await.unwrap();
        assert!(!wt1.exists());

        // la carpeta principal abierta en sprint-4 (modo revisión): se avanza con ff
        sh(&repo, &["checkout", "-q", "sprint-4"]).await;
        let wt3 = worktree_path_for("repo", "story/s3");
        ensure_story_worktree(&repo, "sprint-4", "story/s3", &wt3).await.unwrap();
        tokio::fs::write(wt3.join("a.txt"), "uno\ntres\n").await.unwrap();
        autocommit(&wt3, "s3").await.unwrap();
        squash_into_sprint(&repo, &wt3, "sprint-4", "feat(S3): tres").await.unwrap();
        assert_eq!(tokio::fs::read_to_string(repo.join("a.txt")).await.unwrap(), "uno\ntres\n");
        assert!(!is_dirty(&repo).await.unwrap());

        // rechazo en review con "descartar": revert del squash de s3, la carpeta de revisión avanza sola
        let s3 = git(&repo, &["rev-parse", "sprint-4"]).await.unwrap();
        let rv = revert_on_branch(&repo, "sprint-4", &s3, "revert(S3): descartado en revisión").await.unwrap();
        assert_eq!(git(&repo, &["rev-parse", "sprint-4"]).await.unwrap(), rv);
        assert_eq!(tokio::fs::read_to_string(repo.join("a.txt")).await.unwrap(), "uno\n");
        assert!(!is_dirty(&repo).await.unwrap());
        // revertir algo inexistente falla limpio y no mueve la rama
        assert!(revert_on_branch(&repo, "sprint-4", "deadbeef", "x").await.is_err());
        assert_eq!(git(&repo, &["rev-parse", "sprint-4"]).await.unwrap(), rv);

        // conflicto: dos historias tocan la misma línea
        let wt4 = worktree_path_for("repo", "story/s4");
        let wt5 = worktree_path_for("repo", "story/s5");
        ensure_story_worktree(&repo, "sprint-4", "story/s4", &wt4).await.unwrap();
        ensure_story_worktree(&repo, "sprint-4", "story/s5", &wt5).await.unwrap();
        tokio::fs::write(wt4.join("a.txt"), "cuatro\n").await.unwrap();
        autocommit(&wt4, "s4").await.unwrap();
        tokio::fs::write(wt5.join("a.txt"), "cinco\n").await.unwrap();
        autocommit(&wt5, "s5").await.unwrap();
        squash_into_sprint(&repo, &wt4, "sprint-4", "feat(S4)").await.unwrap();
        let err = squash_into_sprint(&repo, &wt5, "sprint-4", "feat(S5)").await.unwrap_err();
        assert!(err.contains("Conflicto"), "{}", err);
        assert_eq!(current_branch(&wt5).await.unwrap(), "story/s5", "rebase abortado, rama intacta");

        // sin cambios
        let wt6 = worktree_path_for("repo", "story/s6");
        ensure_story_worktree(&repo, "sprint-4", "story/s6", &wt6).await.unwrap();
        assert_eq!(squash_into_sprint(&repo, &wt6, "sprint-4", "x").await.unwrap(), MergeOutcome::NothingToMerge);

        let _ = tokio::fs::remove_dir_all(repo.parent().unwrap()).await;
    }
}
