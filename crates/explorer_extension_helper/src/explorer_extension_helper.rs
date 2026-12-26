#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "windows")]
mod appx;

#[cfg(target_os = "windows")]
fn main() -> std::process::ExitCode {
    if let Err(error) = windows_impl::run() {
        log::error!("Explorer extension setup failed: {error:#}");
        eprintln!("Explorer extension setup failed: {error:#}");
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(not(target_os = "windows"))]
fn main() {}

#[cfg(target_os = "windows")]
mod windows_impl {
    use std::path::Path;

    use crate::appx;
    use anyhow::{Context as _, Result, ensure};

    pub(crate) fn run() -> Result<()> {
        let executable = std::env::current_exe()?;
        let helper_dir = executable.parent().context("No parent directory")?;
        if let Err(error) = init_log(helper_dir) {
            eprintln!("Could not open the Explorer extension log: {error:#}");
        }
        let app_dir = helper_dir.parent().context("No parent directory")?;

        let mut arguments = std::env::args().skip(1);
        let action = arguments
            .next()
            .as_deref()
            .and_then(appx::Action::parse)
            .context("Expected an Explorer extension command")?;
        ensure!(
            arguments.next().is_none(),
            "Explorer extension commands take no arguments"
        );
        action.run(app_dir)
    }

    fn init_log(helper_dir: &Path) -> Result<()> {
        simplelog::WriteLogger::init(
            simplelog::LevelFilter::Info,
            simplelog::Config::default(),
            std::fs::File::options()
                .append(true)
                .create(true)
                .open(helper_dir.join("explorer_extension_helper.log"))?,
        )?;
        Ok(())
    }
}
