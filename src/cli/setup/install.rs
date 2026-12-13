use std::path::{Path, PathBuf};

use anyhow::Result;
use colored::Colorize;

use crate::cli::setup::rule_format::RuleFormat;

const BOOTSTRAP_SCRIPT: &str = include_str!("templates/init.sh");
const RC_SHIM: &str = include_str!("templates/rc_shim.sh");

/// Writes the rule to `dest` in `format`. A format that appends adds the rule
/// to the end of an existing file, once, instead of replacing it.
pub fn rule(dest: &Path, format: RuleFormat) -> Result<()> {
    let content = format.render();

    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }

    if format.appends() && dest.exists() {
        append_rule(dest, &content)
    } else {
        std::fs::write(dest, content)?;
        Ok(())
    }
}

/// Adds the rule to the end of the file at `dest`, unless the file already
/// contains it.
fn append_rule(dest: &Path, content: &str) -> Result<()> {
    let existing = std::fs::read_to_string(dest)?;
    if existing.contains("# Insights CLI") {
        return Ok(());
    }
    let mut merged = existing;
    if !merged.ends_with('\n') {
        merged.push('\n');
    }
    merged.push('\n');
    merged.push_str(content);
    merged.push('\n');
    std::fs::write(dest, merged)?;
    Ok(())
}

pub fn bootstrap_script() -> Result<()> {
    let config_dir = xdg_config_dir().join("insights");
    std::fs::create_dir_all(&config_dir)?;

    let dest = config_dir.join("init.sh");
    std::fs::write(&dest, BOOTSTRAP_SCRIPT)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755))?;
    }

    Ok(())
}

pub fn shell_shim(rc_path: &Path) -> Result<()> {
    let existing = std::fs::read_to_string(rc_path).unwrap_or_default();
    if existing.contains("insights/init.sh") {
        return Ok(());
    }

    let mut content = existing;
    if !content.ends_with('\n') {
        content.push('\n');
    }
    content.push('\n');
    content.push_str(RC_SHIM);
    content.push('\n');

    std::fs::write(rc_path, content)?;
    Ok(())
}

pub fn shellexpand_tilde(path: &str) -> String {
    if let Some(rest) = path.strip_prefix("~/") {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("~"));
        home.join(rest).display().to_string()
    } else {
        path.to_string()
    }
}

pub fn from_answer(
    answers: &serde_json::Value,
    key: &str,
    action: impl FnOnce(&Path) -> Result<()>,
) -> Result<Option<PathBuf>> {
    let raw = answers.get(key).and_then(|v| v.as_str()).unwrap_or("");
    if raw.is_empty() {
        return Ok(None);
    }
    let path = PathBuf::from(shellexpand_tilde(raw));
    action(&path)?;
    Ok(Some(path))
}

/// Points the insight store at the git remote the operator named.
///
/// Prints the remote that was set, or nothing when they left the answer blank.
pub fn sync_remote(answers: &serde_json::Value) -> Result<Option<String>> {
    let remote = answers
        .get("SYNC_REMOTE")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .trim();

    if remote.is_empty() {
        return Ok(None);
    }

    crate::sync::init(remote)?;

    Ok(Some(remote.to_string()))
}

pub fn print_summary(
    rule_path: &Option<PathBuf>,
    shim_path: &Option<PathBuf>,
    sync_remote: &Option<String>,
) {
    println!();
    println!("{}", "Setup complete!".green().bold());
    println!();
    if let Some(rc) = shim_path {
        println!("  {} Shell shim: {}", "✓".green(), rc.display());
    }
    if let Some(rule) = rule_path {
        println!("  {} Rule: {}", "✓".green(), rule.display());
    }
    if let Some(remote) = sync_remote {
        println!("  {} Sync remote: {}", "✓".green(), remote);
    }
    if rule_path.is_none() && shim_path.is_none() && sync_remote.is_none() {
        println!("  No changes made.");
    }
    println!();
    println!("{}", "Hints:".cyan().bold());
    println!("  • Re-run `insights setup` to regenerate with latest defaults.");
    if sync_remote.is_some() {
        println!("  • Run `insights sync` to share new insights with your other machines.");
    }
}

fn xdg_config_dir() -> PathBuf {
    std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("~"))
                .join(".config")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_bootstrap_exports_the_store_as_insights_root() {
        assert!(BOOTSTRAP_SCRIPT
            .contains("export INSIGHTS_ROOT=\"${INSIGHTS_ROOT:-$HOME/.local/share/insights}\""));
        assert!(!BOOTSTRAP_SCRIPT.contains("INSIGHTS_HOME"));
    }

    #[test]
    fn a_rule_is_written_in_the_format_asked_for() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("skills/use-insights/SKILL.md");

        rule(&dest, RuleFormat::HermesSkill).unwrap();

        let written = std::fs::read_to_string(&dest).unwrap();
        assert_eq!(written, RuleFormat::HermesSkill.render());
    }

    #[test]
    fn an_appending_format_adds_the_rule_to_an_existing_file_once() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("CLAUDE.md");
        std::fs::write(&dest, "# Mine\n").unwrap();

        rule(&dest, RuleFormat::ClaudeMd).unwrap();
        rule(&dest, RuleFormat::ClaudeMd).unwrap();

        let written = std::fs::read_to_string(&dest).unwrap();
        assert!(written.starts_with("# Mine\n\n# Insights CLI"));
        assert_eq!(written.matches("# Insights CLI").count(), 1);
    }

    #[test]
    fn an_agents_md_keeps_the_instructions_already_there() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("AGENTS.md");
        std::fs::write(&dest, "# Agent rules (agents)\n\nKeep these.\n").unwrap();

        rule(&dest, RuleFormat::AgentsMd).unwrap();
        rule(&dest, RuleFormat::AgentsMd).unwrap();

        let written = std::fs::read_to_string(&dest).unwrap();
        assert!(written.starts_with("# Agent rules (agents)\n\nKeep these.\n\n# Insights CLI"));
        assert_eq!(written.matches("# Insights CLI").count(), 1);
        assert_eq!(written.matches("# Agent rules (agents)").count(), 1);
    }
}
