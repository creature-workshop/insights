//! How the rule is written for the tool that reads it.

use std::path::Path;

const RULE_CONTENT: &str = include_str!("../../../.cursor/rules/use-insights.mdc");
const HERMES_SKILL_FRONTMATTER: &str = include_str!("templates/hermes_skill_frontmatter.md");

/// The shape the rule takes on disk. Each tool reads a different one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleFormat {
    /// The rule file as it is, with the frontmatter Cursor reads.
    Cursor,
    /// The body of the rule, appended to the file when one already exists.
    ClaudeMd,
    /// The body of the rule, appended to `AGENTS.md` so an existing file stays.
    AgentsMd,
    /// The body of the rule under the frontmatter a Hermes skill opens with.
    HermesSkill,
    /// The body of the rule alone.
    Markdown,
}

impl RuleFormat {
    /// The format for a path the user typed, judged by its file name: `.mdc`
    /// is Cursor, `CLAUDE.md` is Claude Code, `AGENTS.md` is Codex, `SKILL.md`
    /// is a Hermes skill, and anything else is plain Markdown.
    pub fn for_path(path: &Path) -> Self {
        if path.extension().is_some_and(|e| e == "mdc") {
            Self::Cursor
        } else if file_name_is(path, "CLAUDE.md") {
            Self::ClaudeMd
        } else if file_name_is(path, "AGENTS.md") {
            Self::AgentsMd
        } else if file_name_is(path, "SKILL.md") {
            Self::HermesSkill
        } else {
            Self::Markdown
        }
    }

    /// The rule as this format writes it.
    pub fn render(self) -> String {
        match self {
            Self::Cursor => RULE_CONTENT.to_string(),
            Self::HermesSkill => as_hermes_skill(RULE_CONTENT),
            Self::ClaudeMd | Self::AgentsMd | Self::Markdown => strip_frontmatter(RULE_CONTENT),
        }
    }

    /// Whether the rule is added to the end of an existing file instead of
    /// replacing it. Codex and the agents installer share `AGENTS.md`, so
    /// replacing it would drop the rules the installer wrote.
    pub fn appends(self) -> bool {
        matches!(self, Self::ClaudeMd | Self::AgentsMd)
    }
}

fn file_name_is(path: &Path, name: &str) -> bool {
    path.file_name()
        .is_some_and(|f| f.eq_ignore_ascii_case(name))
}

/// The rule as a Hermes skill: the Cursor frontmatter replaced by the one a
/// skill carries, the body kept as it is.
fn as_hermes_skill(content: &str) -> String {
    format!("{HERMES_SKILL_FRONTMATTER}{}", strip_frontmatter(content))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn for_path_judges_the_format_by_the_file_name() {
        assert_eq!(
            RuleFormat::for_path(Path::new("rules/use-insights.mdc")),
            RuleFormat::Cursor
        );
        assert_eq!(
            RuleFormat::for_path(Path::new("CLAUDE.md")),
            RuleFormat::ClaudeMd
        );
        assert_eq!(
            RuleFormat::for_path(Path::new(".codex/AGENTS.md")),
            RuleFormat::AgentsMd
        );
        assert_eq!(
            RuleFormat::for_path(Path::new("skills/x/SKILL.md")),
            RuleFormat::HermesSkill
        );
        assert_eq!(
            RuleFormat::for_path(Path::new("rules/use-insights.md")),
            RuleFormat::Markdown
        );
    }

    #[test]
    fn cursor_keeps_the_frontmatter() {
        let written = RuleFormat::Cursor.render();
        assert!(written.starts_with("---\n"));
        assert!(written.contains("alwaysApply"));
    }

    #[test]
    fn hermes_skill_replaces_the_frontmatter_and_keeps_the_body() {
        let written = RuleFormat::HermesSkill.render();
        assert!(written.starts_with("---\nname: use-insights\ndescription: >-\n"));
        assert_eq!(written.matches("\n---\n").count(), 1);
        assert!(!written.contains("alwaysApply"));
        assert!(written.contains("# Insights CLI"));
        assert!(written.contains("insights search <terms...>"));
    }

    #[test]
    fn markdown_is_the_body_alone() {
        assert!(RuleFormat::Markdown.render().starts_with("# Insights CLI"));
    }

    #[test]
    fn claude_md_and_agents_md_append() {
        assert!(RuleFormat::ClaudeMd.appends());
        assert!(RuleFormat::AgentsMd.appends());
        assert!(RuleFormat::AgentsMd.render().starts_with("# Insights CLI"));
        assert!(!RuleFormat::Cursor.appends());
        assert!(!RuleFormat::HermesSkill.appends());
        assert!(!RuleFormat::Markdown.appends());
    }
}
