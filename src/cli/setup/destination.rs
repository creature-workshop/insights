//! The tools the rule can be installed for.

use std::path::{Path, PathBuf};

use blizz::{SelectEnum, SelectOption};

use crate::cli::setup::detect::command_exists;
use crate::cli::setup::rule_format::RuleFormat;

/// A tool the wizard installs the rule for. The wizard lists the ones it
/// finds on the machine or in the current directory, and then `Other`, a path
/// the user types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, SelectEnum)]
pub enum RuleDestination {
    #[select(label = "Cursor (global)")]
    CursorGlobal,
    #[select(label = "Cursor (project)")]
    CursorProject,
    #[select(label = "Claude Code")]
    ClaudeCode,
    Hermes,
    Codex,
    #[select(label = "Windsurf (project)")]
    WindsurfProject,
    Zed,
    Other,
}

impl RuleDestination {
    /// The tools found on this machine, in the order the wizard lists them.
    /// `Other` is never found.
    pub fn detected(home: &Path) -> Vec<Self> {
        Self::all()
            .into_iter()
            .filter(|destination| destination.is_detected(home))
            .collect()
    }

    /// The options the wizard offers for these destinations, with `Other`
    /// last, as the label it shows and the value it returns for each.
    pub fn options_for(destinations: &[Self]) -> Vec<SelectOption> {
        Self::options()
            .into_iter()
            .filter(|option| {
                Self::from_value(&option.value).is_some_and(|destination| {
                    destination == Self::Other || destinations.contains(&destination)
                })
            })
            .collect()
    }

    /// The destination the wizard's answer under `key` names, or `Other` when
    /// it names none.
    pub fn from_answer(answers: &serde_json::Value, key: &str) -> Self {
        answers
            .get(key)
            .and_then(|value| value.as_str())
            .and_then(Self::from_value)
            .unwrap_or(Self::Other)
    }

    /// Where the rule goes for this destination, or `None` for `Other`, whose
    /// path the user types.
    pub fn path(self, home: &Path) -> Option<PathBuf> {
        match self {
            Self::CursorGlobal => Some(home.join(".cursor/rules/use-insights.mdc")),
            Self::CursorProject => Some(PathBuf::from(".cursor/rules/use-insights.mdc")),
            Self::ClaudeCode => Some(home.join(".claude/CLAUDE.md")),
            Self::Hermes => Some(hermes_home(home).join("skills/use-insights/SKILL.md")),
            Self::Codex => Some(codex_home(home).join("AGENTS.md")),
            Self::WindsurfProject => Some(PathBuf::from(".windsurf/rules/use-insights.md")),
            Self::Zed => Some(PathBuf::from(".zed/rules")),
            Self::Other => None,
        }
    }

    /// How the rule is written for this destination. `Other` is judged by the
    /// path the user types, with `RuleFormat::for_path`.
    pub fn format(self) -> RuleFormat {
        match self {
            Self::CursorGlobal | Self::CursorProject => RuleFormat::Cursor,
            Self::ClaudeCode => RuleFormat::ClaudeMd,
            Self::Hermes => RuleFormat::HermesSkill,
            Self::Codex => RuleFormat::AgentsMd,
            Self::WindsurfProject | Self::Zed | Self::Other => RuleFormat::Markdown,
        }
    }

    /// Every destination, in the order the enum declares them.
    fn all() -> Vec<Self> {
        Self::options()
            .iter()
            .filter_map(|option| Self::from_value(&option.value))
            .collect()
    }

    fn is_detected(self, home: &Path) -> bool {
        match self {
            Self::CursorGlobal => cursor_global_detected(home),
            Self::CursorProject => cursor_project_detected(),
            Self::ClaudeCode => claude_code_detected(home),
            Self::Hermes => hermes_detected(home),
            Self::Codex => codex_detected(home),
            Self::WindsurfProject => windsurf_project_detected(),
            Self::Zed => zed_detected(home),
            Self::Other => false,
        }
    }
}

fn cursor_global_detected(home: &Path) -> bool {
    home.join(".cursor").is_dir()
}

fn cursor_project_detected() -> bool {
    Path::new(".cursor").is_dir()
}

fn claude_code_detected(home: &Path) -> bool {
    home.join(".claude").is_dir() || command_exists("claude")
}

fn hermes_detected(home: &Path) -> bool {
    hermes_home(home).is_dir() || command_exists("hermes")
}

fn codex_detected(home: &Path) -> bool {
    codex_home(home).is_dir() || command_exists("codex")
}

fn windsurf_project_detected() -> bool {
    Path::new(".windsurf").is_dir()
}

fn zed_detected(home: &Path) -> bool {
    home.join(".config/zed").is_dir() || command_exists("zed")
}

/// The directory Hermes keeps its skills and config under: `HERMES_HOME` when
/// the environment names one, which a Hermes session does, else `~/.hermes`.
fn hermes_home(home: &Path) -> PathBuf {
    std::env::var_os("HERMES_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".hermes"))
}

/// The directory Codex keeps its instructions under: `CODEX_HOME` when the
/// environment names one, else `~/.codex`.
fn codex_home(home: &Path) -> PathBuf {
    std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".codex"))
}

#[cfg(test)]
mod tests {
    use std::ffi::{OsStr, OsString};

    use super::*;
    use serde_json::json;
    use serial_test::serial;

    /// Puts `CODEX_HOME` back when the test ends, including on a panic.
    struct CodexHome {
        prior: Option<OsString>,
    }

    impl CodexHome {
        fn set(value: Option<&OsStr>) -> Self {
            let prior = std::env::var_os("CODEX_HOME");
            match value {
                Some(value) => std::env::set_var("CODEX_HOME", value),
                None => std::env::remove_var("CODEX_HOME"),
            }
            Self { prior }
        }
    }

    impl Drop for CodexHome {
        fn drop(&mut self) {
            match self.prior.take() {
                Some(value) => std::env::set_var("CODEX_HOME", value),
                None => std::env::remove_var("CODEX_HOME"),
            }
        }
    }

    #[test]
    fn options_for_lists_the_detected_tools_and_then_other() {
        let options =
            RuleDestination::options_for(&[RuleDestination::ClaudeCode, RuleDestination::Hermes]);

        let labels: Vec<&str> = options.iter().map(|o| o.label.as_str()).collect();
        let values: Vec<&str> = options.iter().map(|o| o.value.as_str()).collect();
        assert_eq!(labels, ["Claude Code", "Hermes", "Other"]);
        assert_eq!(values, ["claude_code", "hermes", "other"]);
    }

    #[test]
    fn from_answer_reads_the_selected_tool() {
        let answers = json!({ "RULE_DESTINATION": "hermes" });
        assert_eq!(
            RuleDestination::from_answer(&answers, "RULE_DESTINATION"),
            RuleDestination::Hermes
        );
    }

    #[test]
    fn from_answer_is_other_when_the_answer_names_no_tool() {
        let answers = json!({ "RULE_DESTINATION": "other" });
        assert_eq!(
            RuleDestination::from_answer(&answers, "RULE_DESTINATION"),
            RuleDestination::Other
        );
        assert_eq!(
            RuleDestination::from_answer(&json!({}), "RULE_DESTINATION"),
            RuleDestination::Other
        );
    }

    #[test]
    fn each_tool_has_the_format_it_reads() {
        assert_eq!(RuleDestination::CursorGlobal.format(), RuleFormat::Cursor);
        assert_eq!(RuleDestination::ClaudeCode.format(), RuleFormat::ClaudeMd);
        assert_eq!(RuleDestination::Hermes.format(), RuleFormat::HermesSkill);
        assert_eq!(RuleDestination::Codex.format(), RuleFormat::AgentsMd);
        assert_eq!(RuleDestination::Zed.format(), RuleFormat::Markdown);
    }

    #[test]
    fn options_for_lists_codex_when_it_is_detected() {
        let options = RuleDestination::options_for(&[RuleDestination::Codex]);
        let labels: Vec<&str> = options.iter().map(|o| o.label.as_str()).collect();
        let values: Vec<&str> = options.iter().map(|o| o.value.as_str()).collect();
        assert_eq!(labels, ["Codex", "Other"]);
        assert_eq!(values, ["codex", "other"]);
    }

    #[test]
    #[serial(codex_home)]
    fn codex_rule_follows_codex_home() {
        let _env = CodexHome::set(Some(OsStr::new("/srv/codex")));
        assert_eq!(
            RuleDestination::Codex.path(Path::new("/home/someone")),
            Some(PathBuf::from("/srv/codex/AGENTS.md"))
        );
    }

    #[test]
    #[serial(codex_home)]
    fn codex_rule_defaults_to_dot_codex() {
        let _env = CodexHome::set(None);
        assert_eq!(
            RuleDestination::Codex.path(Path::new("/home/someone")),
            Some(PathBuf::from("/home/someone/.codex/AGENTS.md"))
        );
    }

    #[test]
    #[serial(codex_home)]
    fn codex_is_detected_from_a_custom_home() {
        let dir = tempfile::tempdir().unwrap();
        let _env = CodexHome::set(Some(dir.path().as_os_str()));
        assert!(
            RuleDestination::detected(Path::new("/no/such/home")).contains(&RuleDestination::Codex)
        );
    }

    #[test]
    fn other_has_no_path_of_its_own() {
        let home = Path::new("/home/someone");
        assert_eq!(RuleDestination::Other.path(home), None);
        assert_eq!(
            RuleDestination::ClaudeCode.path(home),
            Some(PathBuf::from("/home/someone/.claude/CLAUDE.md"))
        );
    }
}
