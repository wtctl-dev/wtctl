//! The list on the terminal in which somebody ticks agents.

use std::io;
use std::path::Path;
use std::time::Duration;

use dialoguer::MultiSelect;
use dialoguer::console::{Term, truncate_str};
use tokio::task::block_in_place;
use tokio::time::sleep;
use wtctl_platform::HiddenCursor;
use wtctl_skill::{Harness, Place, Skills};

use crate::cli::error::Error;
use crate::cli::{confirm, output};

const QUESTION: &str =
    "Which coding agents do you use? (space ticks, return confirms, escape cancels)\n";

/// What the list puts before an entry, as in `> [x] `, and a column that stays free.
const MARGIN: usize = 7;

/// How long a signal may take to end this process after it has cut the list short.
const SIGNAL_LIMIT: Duration = Duration::from_secs(1);

/// Shows the list, and returns every agent of the entries that are ticked in the end.
pub(super) async fn choose(skills: &Skills, home: &Path) -> Result<Vec<&'static Harness>, Error> {
    if !confirm::can_ask() {
        let names: Vec<_> = Harness::all().iter().map(|harness| harness.name).collect();
        return Err(Error::NoTerminal(format!(
            "there is no terminal to show the list of agents on; name them with `--agents`, \
             separated by commas: {}",
            names.join(", ")
        )));
    }

    let places = skills.places();
    let entries = entries(places, home);
    let ticked = ticked_at_first(places, home)?;
    match show(entries.into_iter().zip(ticked)) {
        Ok(Some(ticked)) => {
            let ticked = ticked
                .into_iter()
                .flat_map(|entry| places[entry].harnesses());
            Ok(ticked.copied().collect())
        }
        Ok(None) => Err(Error::NotConfirmed(
            "nothing was changed, because the list was left without a choice",
        )),
        Err(error) => {
            // The signal of Ctrl-C ends this process, but on another thread.
            if error.kind() == io::ErrorKind::Interrupted {
                sleep(SIGNAL_LIMIT).await;
            }
            Err(Error::NoTerminal(format!(
                "cannot show the list of agents on the terminal: {error}"
            )))
        }
    }
}

/// Returns the entries that are ticked, or nothing when somebody has left the list.
fn show(entries: impl Iterator<Item = (String, bool)>) -> io::Result<Option<Vec<usize>>> {
    let hidden = HiddenCursor::open()?;
    wtctl_platform::discard_typed_ahead()?;
    output::question(QUESTION)?;
    let list = MultiSelect::new().items_checked(entries).report(false);
    let ticked = block_in_place(|| list.interact_opt());
    // Without its terminal, the list fails in other ways too, before the signal ends this.
    if hidden.close() {
        return Err(io::ErrorKind::Interrupted.into());
    }
    ticked.map_err(|dialoguer::Error::IO(error)| error)
}

/// The places that have the skill, or those of the agents on this machine when none has it.
fn ticked_at_first(places: &[Place], home: &Path) -> Result<Vec<bool>, Error> {
    let installed: Vec<_> = places
        .iter()
        .map(Place::is_installed)
        .collect::<Result<_, _>>()?;
    if installed.contains(&true) {
        return Ok(installed);
    }
    let has_agent = |place: &Place| place.harnesses().iter().any(|h| h.is_found(home));
    Ok(places.iter().map(has_agent).collect())
}

/// One line for each place, with its folder and its agents. Those that are found come first.
fn entries(places: &[Place], home: &Path) -> Vec<String> {
    let columns = usize::from(Term::stderr().size().1).saturating_sub(MARGIN);
    let folder_width = places.iter().map(|place| place.skills().len()).max();
    let folder_width = folder_width.unwrap_or(0);

    let entry = |place: &Place| {
        let harnesses = place.harnesses().iter().copied();
        let (mut agents, others): (Vec<&Harness>, Vec<_>) =
            harnesses.partition(|harness| harness.is_found(home));
        let found = agents.len();
        agents.extend(others);
        let mut labels: Vec<_> = agents.iter().map(|h| h.label.to_owned()).collect();
        if let Some(last_found) = found.checked_sub(1) {
            labels[last_found].push_str(" (found)");
        }
        let entry = format!(
            "~/{:<folder_width$}   {}",
            place.skills(),
            labels.join(", ")
        );
        // A line that wraps is not redrawn properly.
        truncate_str(&entry, columns, "...").into_owned()
    };
    places.iter().map(entry).collect()
}
