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

pub fn command_exists(name: &str) -> bool {
    std::process::Command::new("which")
        .arg(name)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
