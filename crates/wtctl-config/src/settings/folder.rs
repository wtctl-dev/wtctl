use super::report::Place;
use crate::name::working_folder;

/// A folder, and where a config names it.
#[derive(Clone)]
pub(crate) struct Folder {
    pub(crate) path: String,
    pub(crate) place: Place,
}

/// Brings the folder of a namespace into its one form: `./apps/web/` becomes
/// `apps/web`.
pub(super) fn folder(written: &str) -> Result<String, String> {
    if written.is_empty() {
        return Err("it is empty; `.` is the root of the worktree".to_owned());
    }
    if written.starts_with('/') {
        return Err(format!(
            "`{written}` is absolute; write it relative to the root of the worktree"
        ));
    }
    let parts: Vec<_> = written
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    if parts.contains(&"..") {
        return Err(format!(
            "`{written}` holds `..`; write it relative to the root of the worktree"
        ));
    }
    if let Some(folder) = working_folder(&parts) {
        return Err(format!(
            "`{written}` is in `{folder}`, which is not for apps; choose another folder"
        ));
    }
    Ok(if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    })
}
