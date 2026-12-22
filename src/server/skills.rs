use tokio::task::spawn_blocking;
use tracing::{info, warn};
use wtctl_skill::{Action, Skills};

/// Brings every installed copy of the skill for coding agents up to date, because it has to
/// match this wtctl. A server is of use without that, so what fails is only logged.
pub(super) async fn refresh() {
    let Some(home) = wtctl_platform::home() else {
        warn!("cannot tell where the skill is installed: HOME is not an absolute path");
        return;
    };
    let refreshed = spawn_blocking(move || Skills::in_home(&home).refresh()).await;
    for result in refreshed.unwrap_or_default() {
        match result {
            Ok(change) if change.action == Action::Updated => {
                info!("updated the skill {}", change.path.display());
            }
            Ok(_) => {}
            Err(error) => warn!("the skill was not updated: {error}"),
        }
    }
}
