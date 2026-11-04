use std::path::{Path, PathBuf};

use anyhow::Result;
use colored::Colorize;

const RULE_CONTENT: &str = include_str!("../../../.cursor/rules/use-insights.mdc");
const BOOTSTRAP_SCRIPT: &str = include_str!("templates/init.sh");
const RC_SHIM: &str = include_str!("templates/rc_shim.sh");

/// The frontmatter a Hermes skill opens with: the name Hermes lists the skill
/// under, and the description it reads to decide when to load the skill.
const SKILL_FRONTMATTER: &str = "---
name: use-insights
description: >-
  How and when to use the insights CLI for knowledge management. Use at the
  start of unfamiliar work, when you discover a pattern, when you correct
  out-of-date knowledge, and at the end of a session.
---
";

pub fn rule(dest: &Path) -> Result<()> {
    let is_mdc = dest.extension().is_some_and(|e| e == "mdc");
    let is_claude_md = dest
        .file_name()
        .is_some_and(|f| f.eq_ignore_ascii_case("CLAUDE.md"));
    let is_skill_md = dest.file_name().is_some_and(|f| f == "SKILL.md");

    let content = if is_mdc {
        RULE_CONTENT.to_string()
    } else if is_skill_md {
        as_skill(RULE_CONTENT)
    } else {
        strip_frontmatter(RULE_CONTENT)
    };

    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }

    if is_claude_md && dest.exists() {
        let existing = std::fs::read_to_string(dest)?;
        if existing.contains("# Insights CLI") {
            return Ok(());
        }
        let mut merged = existing;
        if !merged.ends_with('\n') {
            merged.push('\n');
        }
        merged.push('\n');
        merged.push_str(&content);
        merged.push('\n');
        std::fs::write(dest, merged)?;
    } else {
        std::fs::write(dest, content)?;
    }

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

fn strip_frontmatter(content: &str) -> String {
    let mut lines = content.lines();
    if lines.next() != Some("---") {
        return content.to_string();
    }
    for line in lines.by_ref() {
        if line == "---" {
            break;
        }
    }
    lines
        .collect::<Vec<_>>()
        .join("\n")
        .trim_start()
        .to_string()
}

/// The rule as a Hermes skill: the Cursor frontmatter replaced by the one a
/// skill carries, the body kept as it is.
fn as_skill(content: &str) -> String {
    format!("{SKILL_FRONTMATTER}{}", strip_frontmatter(content))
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
    fn a_skill_destination_gets_the_skill_frontmatter_and_the_rule_body() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("skills/use-insights/SKILL.md");

        rule(&dest).unwrap();

        let written = std::fs::read_to_string(&dest).unwrap();
        assert!(written.starts_with("---\nname: use-insights\ndescription: >-\n"));
        assert_eq!(written.matches("\n---\n").count(), 1);
        assert!(!written.contains("alwaysApply"));
        assert!(written.contains("# Insights CLI"));
        assert!(written.contains("insights search <terms...>"));
    }

    #[test]
    fn a_markdown_destination_gets_the_body_alone() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("rules/use-insights.md");

        rule(&dest).unwrap();

        let written = std::fs::read_to_string(&dest).unwrap();
        assert!(written.starts_with("# Insights CLI"));
    }
}
