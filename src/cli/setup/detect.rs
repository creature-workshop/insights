use std::path::{Path, PathBuf};

pub fn rule_destinations() -> Vec<(String, String)> {
    let mut options = Vec::new();
    let home = match dirs::home_dir() {
        Some(h) => h,
        None => return options,
    };

    if home.join(".cursor").is_dir() {
        options.push((
            "Cursor (global)".into(),
            "~/.cursor/rules/use-insights.mdc".into(),
        ));
    }

    if Path::new(".cursor").is_dir() {
        options.push((
            "Cursor (project)".into(),
            ".cursor/rules/use-insights.mdc".into(),
        ));
    }

    if home.join(".claude").is_dir() || command_exists("claude") {
        options.push(("Claude Code".into(), "~/.claude/CLAUDE.md".into()));
    }

    if hermes_home(&home).is_dir() || command_exists("hermes") {
        options.push(("Hermes".into(), hermes_skill_path(&home)));
    }

    if Path::new(".windsurf").is_dir() {
        options.push((
            "Windsurf (project)".into(),
            ".windsurf/rules/use-insights.md".into(),
        ));
    }

    if home.join(".config/zed").is_dir() || command_exists("zed") {
        options.push(("Zed".into(), ".zed/rules".into()));
    }

    options
}

/// The directory Hermes keeps its skills and config under: `HERMES_HOME` when
/// the environment names one, which a Hermes session does, else `~/.hermes`.
fn hermes_home(home: &Path) -> PathBuf {
    std::env::var_os("HERMES_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".hermes"))
}

/// Where the rule goes for Hermes. Hermes has no global rules file; it reads
/// a skill, `SKILL.md` under its skills directory, whenever the skill's
/// description matches the work at hand, so the rule is installed as one.
/// Printed with `~` for the home so the wizard shows it the way it shows the
/// others.
fn hermes_skill_path(home: &Path) -> String {
    let path = hermes_home(home).join("skills/use-insights/SKILL.md");
    match path.strip_prefix(home) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

pub fn shell_rcs() -> Vec<(String, String)> {
    let mut found = Vec::new();
    let home = match dirs::home_dir() {
        Some(h) => h,
        None => return found,
    };

    for (filename, display) in [(".zshrc", "~/.zshrc"), (".bashrc", "~/.bashrc")] {
        if home.join(filename).exists() {
            found.push((display.into(), display.into()));
        }
    }
    found
}

fn command_exists(name: &str) -> bool {
    std::process::Command::new("which")
        .arg(name)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
