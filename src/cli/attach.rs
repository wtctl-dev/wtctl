use std::fmt;
use std::path::Path;

use serde::Serialize;
use wtctl_config::Config;
use wtctl_model::{GeneratedValue, InUse, ResourceName};
use wtctl_platform::EnvironmentLock;

use super::client::Removal;
use super::config::InForce;
use super::copies::{Copies, Copy};
use super::detach_lock::refuse_during_detach;
use super::env_files::{self, EnvFile, EnvFiles, LeftOut};
use super::error::Error;
use super::folder::{self, Draft};
use super::hooks::{self, CreateHooks, ListedStep};
use super::output::Warning;
use super::state::State;
use super::{args, client, config, copies, git, resources, vault};
use crate::orchestrator::{self, Action, NamespaceHooks, NoVaultValue, Outcome, Prepared};

#[derive(Serialize)]
pub(super) struct Attach {
    worktree: String,
    environment: String,
    created: bool,
    /// The file that was chosen in place of the config of the project.
    config: Option<String>,
    /// One for each value of the vault that the config refers to and does not get, for each
    /// thing that was left behind, for what could not be copied, for each variable that is not in
    /// an env file, and for each such file that git does not ignore. They are sorted by name.
    warnings: Vec<Warning>,
    /// There was such a file, and now there is none.
    #[serde(skip)]
    has_gone_back: bool,
    /// Those of the config, and those that it no longer has. They are sorted by name.
    resources: Vec<Resource>,
    /// What the project lists of the main checkout. They are sorted by path.
    copies: Vec<Copy>,
    /// They are sorted by path.
    env_files: Vec<EnvFile>,
    /// The steps that have run, in this order.
    hooks: Vec<ListedStep>,
}

#[derive(Serialize)]
struct Resource {
    namespace: String,
    name: String,
    kind: String,
    action: Action,
}

/// Why `set_up` failed, and what it had copied into the worktree by then.
pub(super) struct Failed {
    pub(super) error: Error,
    pub(super) copies: Vec<Copy>,
}

impl From<Error> for Failed {
    fn from(error: Error) -> Self {
        Self {
            error,
            copies: Vec::new(),
        }
    }
}

/// `file` is a config to use from now on, and `go_back` ends the use of one.
pub(super) async fn attach(
    even_a_copy: bool,
    file: Option<&Path>,
    go_back: bool,
    hooks: args::Hooks,
) -> Result<Attach, Error> {
    hooks::refuse_inside()?;
    let root = git::root().await?;
    refuse_during_detach(&root)?;
    let chosen = match file {
        Some(file) => Some(config::choose(&root, file)?),
        None => None,
    };
    let state = State::of(&root).await?;
    if matches!(state, State::Copied) && !even_a_copy {
        return Err(Error::WorktreeCopied { worktree: root });
    }
    let before = state.config();
    let config = match &chosen {
        Some(file) => Some(file.as_path()),
        None if go_back => None,
        None => before,
    };
    let in_force = config::in_force(&root, config).await?;
    let attached = set_up(&root, &state, config, &in_force, hooks).await;
    // The next run keeps the copies.
    attached.map_err(|failed| failed.error)
}

/// Gives a worktree an environment, or brings the one it has in line with the config. `config`
/// is the file that the worktree is to use from now on, if one is chosen.
pub(super) async fn set_up(
    root: &Path,
    state: &State,
    config: Option<&Path>,
    in_force: &InForce,
    hooks: args::Hooks,
) -> Result<Attach, Failed> {
    let before = state.config();
    // These come before anything is made, so that nothing is left behind when one
    // fails.
    let hooks = hooks::find(root, &in_force.config, hooks)?;
    let missing = vault::missing(&in_force.config, state.environment()).await?;
    resources::require_values(&in_force.config, &missing)?;

    let worktree = Worktree {
        root,
        config,
        in_force: &in_force.config,
    };
    let (environment, created, plan) = if let Some(environment) = state.environment() {
        let plan = worktree.renew(environment, config != before, hooks);
        (environment.to_owned(), false, plan.await?)
    } else {
        let (environment, plan) = worktree.create(hooks).await?;
        (environment, true, plan)
    };
    let Plan {
        resources,
        hooks,
        warning,
    } = plan;
    // A resource can need a copied file, such as `.env`, when it is created.
    let Copies {
        made: copies,
        warnings: mut so_far,
    } = copies::copy(root, in_force).await;
    so_far.extend(warning);
    let resources = if let Some(hooks) = &hooks
        && hooks.has_before_create()
    {
        // This lets go of the lock, because a step can call `wtctl exec`.
        drop(resources);
        if let Err(error) = hooks.before_create(&mut so_far).await {
            // The environment stays, because a step can have made something for it.
            let warnings = missing.iter().map(Warning::from).chain(so_far);
            return Err(Failed {
                error: error.after(warnings.collect()),
                copies,
            });
        }
        // Another command can have changed everything meanwhile.
        worktree.prepare(&environment).await
    } else {
        Ok((resources, None))
    };
    let brought_in_line = async {
        let (resources, warning) = resources?;
        so_far.extend(warning);
        // All of them can have failed to start the same resource.
        so_far.dedup();
        resources::set_up(&in_force.config.project, &environment, resources).await
    };
    let report = match brought_in_line.await {
        Ok(report) => report,
        Err(error) => {
            if created {
                go_back_if_unused(root, environment, before).await;
            }
            return Err(Failed {
                error: error.after(so_far),
                copies,
            });
        }
    };

    let mut warnings: Vec<_> = missing.iter().map(Warning::from).collect();
    warnings.extend(report.leftovers.iter().map(Warning::from));
    warnings.extend(so_far);
    // A copy can be an env file of the main checkout, with the values from there.
    let finished = async {
        let (env_files, not_written) = env_files(root, &in_force.config, &environment).await?;
        warnings.extend(not_written);
        if let Some(hooks) = &hooks {
            hooks.after_create().await?;
        }
        Ok::<_, Error>(env_files)
    };
    let env_files = match finished.await {
        Ok(env_files) => env_files,
        Err(error) => {
            // A failure has no result that could say what is gone.
            let removed = report.removed.iter().map(Warning::from);
            return Err(Failed {
                error: error.after(removed.chain(warnings).collect()),
                copies,
            });
        }
    };
    warnings.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Attach {
        worktree: root.display().to_string(),
        environment,
        created,
        config: config.map(|file| file.display().to_string()),
        warnings,
        has_gone_back: before.is_some() && config.is_none(),
        resources: report.outcomes.into_iter().map(Resource::from).collect(),
        copies,
        env_files,
        hooks: hooks.as_ref().map_or_default(CreateHooks::list),
    })
}

/// Writes the env files, and returns them with the warnings about them.
async fn env_files(
    root: &Path,
    config: &Config,
    environment: &str,
) -> Result<(Vec<EnvFile>, Vec<Warning>), Error> {
    let EnvFiles { files, left_out } = env_files::write(root, config, environment).await?;
    let mut warnings = env_files::not_ignored(root, &files).await?;
    // There is a warning about each missing value of the vault already.
    let left_out = left_out.iter().filter(|l| !l.is_missing_in_vault());
    warnings.extend(left_out.map(<Warning as From<&LeftOut>>::from));
    Ok((files, warnings))
}

/// Detaches a worktree that was just attached, unless its environment has a resource by now.
/// From the first one on, the next run goes on in the same environment. Before that, there
/// is nothing to go on with. `before` is the config that was chosen for the worktree before
/// this run.
async fn go_back_if_unused(root: &Path, environment: String, before: Option<&Path>) {
    // The server refuses when there is one.
    let dropped = client::remove_environment(environment.clone(), Vec::new()).await;
    if let Ok(Some(Removal::Removed(_) | Removal::NotFoundOnRepeat)) = dropped {
        // A folder that names an environment which is gone keeps what was chosen, and the
        // worktree counts as not attached. If this fails, the config of this run counts.
        let _ = match before {
            Some(config) => {
                Draft::create(root).and_then(|draft| draft.finish(&environment, Some(config)))
            }
            None => folder::remove(root),
        };
    }
}

/// A worktree that is about to be attached.
struct Worktree<'a> {
    root: &'a Path,
    /// The config that is chosen for it.
    config: Option<&'a Path>,
    in_force: &'a Config,
}

/// What there is to do in a worktree once it has its environment. Whatever can fail without a
/// change has not failed.
struct Plan<'a> {
    /// It holds the lock of the environment.
    resources: Prepared<EnvironmentLock>,
    /// Those that are due, if there are any.
    hooks: Option<CreateHooks<'a>>,
    /// A suspended environment could not be started.
    warning: Option<Warning>,
}

impl<'a> Worktree<'a> {
    /// Brings the values of the environment that the worktree has in line with the
    /// config, and finds out what there is to do after that. `hooks` are those that it has.
    async fn renew(
        &self,
        environment: &str,
        goes_over: bool,
        hooks: Vec<NamespaceHooks>,
    ) -> Result<Plan<'a>, Error> {
        // Making values can replace some. So it comes after the draft, which shows
        // whether the worktree can be written to, and before the worktree goes
        // over to the other config.
        let draft = if goes_over {
            Some(Draft::create(self.root)?)
        } else {
            None
        };
        let (lock, made) = match self.make_values(environment).await {
            Ok(made) => made,
            Err(error) => {
                if let Some(draft) = draft {
                    draft.discard();
                }
                return Err(error);
            }
        };
        // The values are those of the other config by now, so the worktree goes over to it
        // also when a resource cannot be set up.
        if let Some(draft) = draft {
            draft.finish(environment, self.config)?;
        }
        self.plan(lock, environment, made, hooks).await
    }

    /// Gives the worktree a new environment, and returns its ID with what there is to do after
    /// that. `hooks` are those that it has.
    async fn create(&self, hooks: Vec<NamespaceHooks>) -> Result<(String, Plan<'a>), Error> {
        // This comes before the request, so that a worktree that cannot be written
        // to does not leave an environment on the server.
        let draft = Draft::create(self.root)?;
        let attempt = draft.attempt().to_owned();
        let project = self.in_force.project.to_string();
        let created = client::create_environment(project, attempt, self.path());
        let environment = match created.await {
            Ok(environment) => environment,
            Err(error) => {
                draft.discard();
                return Err(error);
            }
        };
        let plan = async {
            let (lock, made) = self.make_values(&environment).await?;
            self.plan(lock, &environment, made, hooks).await
        };
        let finished = match plan.await {
            Ok(plan) => draft.finish(&environment, self.config).map(|()| plan),
            Err(error) => {
                draft.discard();
                Err(error)
            }
        };
        match finished {
            Ok(plan) => Ok((environment, plan)),
            Err(error) => {
                // No worktree has it. If this fails too, `status --all` shows it.
                let _ = client::remove_environment(environment, Vec::new()).await;
                Err(error)
            }
        }
    }

    /// Finds out once more what there is to do for the resources, by what is there by now.
    async fn prepare(
        &self,
        environment: &str,
    ) -> Result<(Prepared<EnvironmentLock>, Option<Warning>), Error> {
        let (lock, made) = self.make_values(environment).await?;
        resources::prepare(lock, self.root, self.in_force, environment, made).await
    }

    async fn plan(
        &self,
        lock: EnvironmentLock,
        environment: &str,
        made: Vec<GeneratedValue>,
        hooks: Vec<NamespaceHooks>,
    ) -> Result<Plan<'a>, Error> {
        let (root, config) = (self.root, self.in_force);
        let prepared = resources::prepare(lock, root, config, environment, made);
        let (resources, warning) = prepared.await?;
        let new = resources.new_resources();
        let hooks = CreateHooks::due(hooks, root, config, environment, new).await?;
        Ok(Plan {
            resources,
            hooks,
            warning,
        })
    }

    /// Makes the values of the variables, which the settings of resources can use. As long as the
    /// lock is held, `rotate` does not replace them.
    async fn make_values(
        &self,
        environment: &str,
    ) -> Result<(EnvironmentLock, Vec<GeneratedValue>), Error> {
        let lock = resources::lock(environment).await?;
        let wanted = orchestrator::wanted_values(self.in_force);
        let path = Some(self.path());
        let made = client::make_values(environment.to_owned(), wanted, InUse::Replace, path);
        match made.await? {
            Some(made) => Ok((lock, made)),
            // Another command can have detached the worktree since.
            None => Err(Error::NotAttached {
                worktree: self.root.to_owned(),
            }),
        }
    }

    /// The server only shows it, so a path that is not text can lose a little.
    fn path(&self) -> String {
        self.root.to_string_lossy().into_owned()
    }
}

impl Attach {
    pub(super) fn worktree(&self) -> &str {
        &self.worktree
    }

    pub(super) fn warnings(&self) -> &[Warning] {
        &self.warnings
    }

    /// Adds what the caller has to say about the worktree.
    pub(super) fn warn(&mut self, warning: Option<Warning>) {
        self.warnings.extend(warning);
        self.warnings.sort_by(|a, b| a.name.cmp(&b.name));
    }
}

impl From<(ResourceName, Outcome)> for Resource {
    fn from((resource, outcome): (ResourceName, Outcome)) -> Self {
        let ResourceName { namespace, name } = resource;
        let Outcome { kind, action } = outcome;
        Self {
            namespace,
            name,
            kind,
            action,
        }
    }
}

impl fmt::Display for Resource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            namespace,
            name,
            action,
            ..
        } = self;
        let resource = format!("the resource {namespace}.{name}");
        match action {
            Action::Kept => write!(f, "kept {resource}"),
            Action::Created => write!(f, "created {resource}"),
            Action::Finished => write!(f, "finished {resource}, which was begun earlier"),
            Action::Renewed => write!(f, "gave {resource} its new values; it kept its data"),
            Action::Rebuilt(cause) => write!(
                f,
                "created {resource} from scratch, without the data it had, because {cause}"
            ),
            Action::Removed => {
                write!(f, "removed {resource}, because the config no longer has it")
            }
        }
    }
}

impl From<&NoVaultValue> for Warning {
    fn from(missing: &NoVaultValue) -> Self {
        Self {
            name: missing.name().to_string(),
            message: missing.to_string(),
        }
    }
}

impl fmt::Display for Attach {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            worktree,
            environment,
            created,
            config,
            warnings: _,
            has_gone_back,
            resources,
            copies,
            env_files,
            // Each was named when it started.
            hooks: _,
        } = self;
        if *created {
            write!(f, "attached {worktree} to new environment {environment}")?;
        } else {
            write!(
                f,
                "{worktree} is already attached to environment {environment}"
            )?;
        }
        if let Some(config) = config {
            write!(f, "\nit uses the config {config}")?;
        } else if *has_gone_back {
            f.write_str("\nit uses the config of the project again")?;
        }
        for resource in resources {
            if resource.action != Action::Kept {
                write!(f, "\n{resource}")?;
            }
        }
        for copy in copies.iter().filter(|copy| !copy.is_kept()) {
            write!(f, "\n{copy}")?;
        }
        for file in env_files.iter().filter(|file| !file.is_kept()) {
            write!(f, "\n{file}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orchestrator::Cause;

    #[test]
    fn a_resource_is_named_unless_it_was_kept() {
        let resource = |name: &str, action| Resource {
            namespace: "api".to_owned(),
            name: name.to_owned(),
            kind: "fake".to_owned(),
            action,
        };
        let host = ResourceName {
            namespace: "api".to_owned(),
            name: "d".to_owned(),
        };
        let attach = Attach {
            worktree: "/w".to_owned(),
            environment: "k3j9x2ab".to_owned(),
            created: false,
            config: None,
            warnings: Vec::new(),
            has_gone_back: false,
            resources: vec![
                resource("a", Action::Kept),
                resource("b", Action::Created),
                resource("c", Action::Finished),
                resource("d", Action::Rebuilt(Cause::SettingsChanged)),
                resource("g", Action::Rebuilt(Cause::HostRemoved(host))),
                resource("e", Action::Removed),
                resource("f", Action::Renewed),
            ],
            copies: Vec::new(),
            env_files: Vec::new(),
            hooks: Vec::new(),
        };
        assert_eq!(
            attach.to_string(),
            "/w is already attached to environment k3j9x2ab\n\
             created the resource api.b\n\
             finished the resource api.c, which was begun earlier\n\
             created the resource api.d from scratch, without the data it had, because its \
             settings have changed\n\
             created the resource api.g from scratch, without the data it had, because the resource \
             api.d that it was in was removed or rebuilt\n\
             removed the resource api.e, because the config no longer has it\n\
             gave the resource api.f its new values; it kept its data"
        );
        let json = serde_json::to_value(&attach).unwrap();
        let expected = serde_json::json!({
            "namespace": "api", "name": "d", "kind": "fake", "action": "rebuilt",
        });
        assert_eq!(json["resources"][3], expected);
        assert_eq!(json["resources"][4]["action"], "rebuilt");
    }
}
