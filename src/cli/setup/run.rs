//! Running the interactive setup wizard.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};
use blizz::create_wizard;

use crate::cli::setup::destination::RuleDestination;
use crate::cli::setup::rule_format::RuleFormat;
use crate::cli::setup::{detect, install, wizard};

pub fn setup() -> Result<()> {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("~"));
    let rc_files = detect::shell_rcs();
    let rule_destinations = RuleDestination::detected(&home);
    let has_detected_aides = !rule_destinations.is_empty();

    let steps = wizard::build_steps(&rc_files, &rule_destinations, has_detected_aides);
    let answers = create_wizard("insights", &steps)
        .run()
        .map_err(|e| anyhow!("wizard failed: {e}"))?;

    install::bootstrap_script()?;

    let shim_path = if wizard::is_yes(&answers, "INSTALL_SHIM") {
        install::from_answer(&answers, "SHIM_PATH", install::shell_shim)?
    } else {
        None
    };

    let rule_path = if wizard::is_yes(&answers, "INSTALL_RULE") {
        install_rule(&answers, &home)?
    } else {
        None
    };

    let sync_remote = if wizard::is_yes(&answers, "INSTALL_SYNC") {
        install::sync_remote(&answers)?
    } else {
        None
    };

    install::print_summary(&rule_path, &shim_path, &sync_remote);
    Ok(())
}

/// Writes the rule for the tool the wizard's answers chose, in the format
/// that tool reads, and returns the path it went to. A path the user typed is
/// judged by its file name. Returns `None` when the answers name no path.
fn install_rule(answers: &serde_json::Value, home: &Path) -> Result<Option<PathBuf>> {
    let destination = RuleDestination::from_answer(answers, "RULE_DESTINATION");
    match destination.path(home) {
        Some(path) => {
            install::rule(&path, destination.format())?;
            Ok(Some(path))
        }
        None => install::from_answer(answers, "RULE_PATH", |path| {
            install::rule(path, RuleFormat::for_path(path))
        }),
    }
}
