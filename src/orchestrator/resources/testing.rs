//! A kind of resource that is a file, and the records of a real registry. Both can be
//! told to fail.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};
use wtctl_adapters::{Adapter, Adapters, Effect, Failure, LeftBehind, Plan, Values};
use wtctl_model::{
    GeneratedValue, Generator, Id, InUse, Output, OutputName, Outputs, ResourceName,
    ResourceRecord, ResourceSecret, ResourceState, Rotation, Scope, Setting, SettingContent,
    SettingPath, SettingProblem, SettingText, SettingsHash, StoredResource, StoredVaultValue,
    Suspension, TextLength, Uses, VaultName, VaultScope, WantedResourceValue, WantedValue,
};
use wtctl_registry::{ChangeError, Files, Registry};

use super::super::rotate::{NotRotated, RotationReport, ValueRecords};
use super::super::settings;
use super::super::testing::read;
use super::super::variables::{Sources, wanted_values};
use super::super::vault::needed_from_vault_by_resources;
use super::{
    Action, Declared, Folders, Fragment, Leftover, Named, NotSetUp, Records, Report, Resources,
    SuspensionRecords,
};

const PROJECT: &str = "w8n3r6ty";

const FAKE: &str = "fake";
/// The kind of the same resources when they cannot be stopped.
pub(super) const GUEST: &str = "guest";

/// Where the namespaces are of resources that no config declares.
const NAMESPACES: &str = "\
project: w8n3r6ty
namespaces: {api: {path: apps/api}, app: {path: .}, web: {path: apps/web}}
";

/// A resource whose password is the address of `api.dev`, `times` over.
pub(super) fn using_dev(resource: &str, times: usize) -> Declared {
    let settings = json!({ "server": { "password": "${api.resource.dev.URL}" } });
    let mut declared = declared(resource, settings, &["api.dev"]);
    let url = || Fragment::Output {
        resource: name("api.dev"),
        output: "URL".into(),
    };
    for named in declared.named.values_mut() {
        named.secret = std::iter::repeat_with(url).take(times).collect();
    }
    declared
}

/// A resource that is inside of `api.pg`.
pub(super) fn on_pg(resource: &str) -> Declared {
    inside_of("api.pg", resource)
}

/// The same for any `host`, with a kind that cannot be stopped, such as a database.
pub(super) fn guest(resource: &str, host: &str) -> Declared {
    Declared {
        kind: GUEST.to_owned(),
        ..inside_of(host, resource)
    }
}

fn inside_of(host: &str, resource: &str) -> Declared {
    let settings = json!({ "server": { "host": format!("${{{host}.URL}}") } });
    let mut declared = declared(resource, settings, &[host]);
    for named in declared.named.values_mut() {
        named.secret = vec![Fragment::Output {
            resource: name(host),
            output: "URL".into(),
        }];
    }
    declared
}

/// Parses a name such as `api.dev`.
pub(in crate::orchestrator) fn name(text: &str) -> ResourceName {
    let (namespace, name) = text.split_once('.').unwrap();
    ResourceName {
        namespace: namespace.to_owned(),
        name: name.to_owned(),
    }
}

/// A resource of the kind `fake`. A text that starts with `${` stands for a secret, and
/// that of `server.password` is one.
pub(super) fn declared(resource: &str, settings: Value, uses: &[&str]) -> Declared {
    let mut named = BTreeMap::new();
    Declared {
        name: name(resource),
        kind: FAKE.to_owned(),
        settings: setting(settings, &SettingPath::default(), &mut named),
        named,
        uses: Uses {
            resources: uses.iter().map(|resource| name(resource)).collect(),
            variables: Vec::new(),
        },
    }
}

fn setting(
    written: Value,
    path: &SettingPath,
    named: &mut BTreeMap<SettingPath, Named>,
) -> Setting {
    let content = match written {
        Value::String(text) if text.starts_with("${") => {
            let secret = vec![Fragment::Text(format!("the secret of {text}"))];
            let written = text;
            named.insert(path.clone(), Named { written, secret });
            SettingContent::Text(SettingText::Named)
        }
        Value::String(text) if Fake::<true>::is_password(path) => {
            let (written, secret) = (String::new(), vec![Fragment::Text(text)]);
            named.insert(path.clone(), Named { written, secret });
            SettingContent::Text(SettingText::Named)
        }
        Value::String(text) => SettingContent::Text(SettingText::Plain(text)),
        Value::Array(items) => {
            let items = items.into_iter().enumerate();
            let items = items.map(|(index, item)| setting(item, &path.item(index), named));
            SettingContent::List(items.collect())
        }
        Value::Object(settings) => {
            let settings = settings.into_iter().map(|(key, value)| {
                let value = setting(value, &path.key(&key), named);
                (key, value)
            });
            SettingContent::Map(settings.collect())
        }
        other => panic!("{other} is no setting"),
    };
    Setting { line: 1, content }
}

/// Where something can go wrong in the fake adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::orchestrator) enum FakeStep {
    Check,
    Plan,
    /// Before anything is there.
    Create,
    /// When a part is there.
    CreateHalf,
    Start,
    Stop,
    Resume,
    Renew,
    Remove,
}

/// Something that happens when a request is sent to the server.
pub(in crate::orchestrator) enum Event {
    /// The server does what it is asked, and the command does not hear of it.
    LoseAnswer,
    /// Before the request, another command removes the environment.
    RemoveEnvironment,
    /// Before the request, another command records this.
    Record(Box<ResourceRecord>),
}

pub(in crate::orchestrator) struct World {
    state: Arc<State>,
    pub(in crate::orchestrator) resources: Resources<TestRecords>,
    dir: TempDir,
    /// The name of its folder. It is there once a file was written into it.
    worktree: Mutex<&'static str>,
}

/// A set with the fake adapter alone, for whoever creates nothing.
pub(in crate::orchestrator) fn adapters() -> Adapters {
    Adapters::default().with(Fake::<true>(Arc::new(State {
        folder: PathBuf::new(),
        server: Mutex::default(),
        fails: Mutex::default(),
        log: Mutex::default(),
    })))
}

/// What came of each resource, such as `api.dev created`.
pub(in crate::orchestrator) fn actions(report: &Report) -> Vec<String> {
    let outcomes = report.outcomes.iter();
    let shown = outcomes.map(|(resource, outcome)| {
        let action = match outcome.action {
            Action::Kept => "kept",
            Action::Created => "created",
            Action::Finished => "finished",
            Action::Renewed => "renewed",
            Action::Rebuilt(_) => "rebuilt",
            Action::Removed => "removed",
        };
        format!("{resource} {action}")
    });
    shown.collect()
}

struct State {
    /// It has a folder for each server, with a file for each resource.
    folder: PathBuf,
    /// The server that the settings of a resource lead to in the current shell.
    server: Mutex<String>,
    /// The next time that this step is taken for a resource with this in its name, or a
    /// check is made with this in the size or the password, it fails.
    fails: Mutex<Option<(FakeStep, String)>>,
    log: Mutex<Vec<String>>,
}

impl World {
    pub(in crate::orchestrator) async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let files = Files {
            database: dir.path().join("wtctl.db"),
            key: dir.path().join("vault.key"),
        };
        let registry = Registry::open(files).await.unwrap();
        let environment = registry.create_environment(PROJECT, "1", "/w").await;
        let state = Arc::new(State {
            folder: dir.path().join("servers"),
            server: Mutex::new("local".to_owned()),
            fails: Mutex::default(),
            log: Mutex::default(),
        });
        Self {
            resources: Resources {
                adapters: Adapters::default()
                    .with(Fake::<true>(Arc::clone(&state)))
                    .with(Fake::<false>(Arc::clone(&state))),
                records: TestRecords {
                    registry,
                    environment: environment.unwrap(),
                    event: Mutex::default(),
                    is_key_lost: AtomicBool::new(false),
                    lock: Arc::default(),
                },
            },
            state,
            dir,
            worktree: Mutex::new("worktree"),
        }
    }

    /// Returns the report in both cases.
    pub(in crate::orchestrator) async fn set_up(
        &self,
        declared: Vec<Declared>,
    ) -> Result<Report, Box<(Report, NotSetUp<String>)>> {
        let lock = self.resources.records.lock().await.unwrap();
        self.set_up_in(lock, self.folders(), declared).await
    }

    async fn set_up_in(
        &self,
        lock: OwnedMutexGuard<()>,
        folders: Folders,
        declared: Vec<Declared>,
    ) -> Result<Report, Box<(Report, NotSetUp<String>)>> {
        let ids = [PROJECT, &self.resources.records.environment];
        let [project, environment] = ids.map(|id| Id::parse(id).unwrap());
        let mut report = Report::default();
        let set_up = async {
            let resources = &self.resources;
            let mut not_resumed = None;
            let prepared = resources.prepare(lock, declared, folders, &mut not_resumed);
            let prepared = prepared.await?;
            let set_up = resources.set_up(&project, &environment, prepared, &mut report);
            set_up.await
        };
        match set_up.await {
            Ok(()) => Ok(report),
            Err(error) => Err(Box::new((report, error))),
        }
    }

    /// Makes the values that this config asks for, and sets up its resources, as `attach`
    /// does.
    pub(in crate::orchestrator) async fn attach(
        &self,
        config: &str,
    ) -> Result<Report, Box<(Report, NotSetUp<String>)>> {
        let config = read(config.to_owned());
        let lock = self.resources.records.lock().await.unwrap();
        let TestRecords {
            registry,
            environment,
            ..
        } = &self.resources.records;
        let wanted = wanted_values(&config);
        let made = registry.make_values(environment.clone(), wanted, InUse::Replace, None);
        let needed = needed_from_vault_by_resources(&config);
        let vault = self.resources.records.vault_values(&config.project, needed);
        let sources = Sources {
            environment,
            generated: made.await.unwrap().unwrap().values,
            vault: vault.await.unwrap(),
            outputs: BTreeMap::new(),
            shell: no_shell,
        };
        let declared = settings::declared(&config, &self.resources.adapters, &sources);
        let folders = Folders::new(&self.worktree(), &config);
        self.set_up_in(lock, folders, declared.unwrap()).await
    }

    pub(in crate::orchestrator) async fn rotate(
        &self,
        config: &str,
        scope: Scope,
    ) -> Result<Rotation, NotRotated<String>> {
        let environment = &self.resources.records.environment;
        let mut report = RotationReport::default();
        let config = read(config.to_owned());
        let (resources, worktree) = (&self.resources, self.worktree());
        let rotated = resources.rotate(
            config,
            &scope,
            environment,
            &worktree,
            no_shell,
            &mut report,
        );
        rotated.await
    }

    fn worktree(&self) -> PathBuf {
        self.dir.path().join(*self.worktree.lock().unwrap())
    }

    pub(super) fn folders(&self) -> Folders {
        Folders::new(&self.worktree(), &read(NAMESPACES.to_owned()))
    }

    /// Writes a file of the worktree, such as `apps/api/seed`.
    pub(in crate::orchestrator) fn write(&self, file: &str, content: &str) {
        let path = self.worktree().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    pub(super) fn move_worktree(&self) {
        let before = self.worktree();
        *self.worktree.lock().unwrap() = "moved";
        fs::rename(before, self.worktree()).unwrap();
    }

    pub(super) fn delete_worktree(&self) {
        fs::remove_dir_all(self.worktree()).unwrap();
    }

    /// Stores a value in the vault, or removes it.
    pub(in crate::orchestrator) async fn set_vault_value(&self, name: &str, value: Option<&str>) {
        let registry = &self.resources.records.registry;
        let (scope, name) = (VaultScope::Project(PROJECT.to_owned()), name.parse());
        let name: VaultName = name.unwrap();
        if let Some(value) = value {
            let value = value.as_bytes().to_vec().try_into().unwrap();
            registry.set_vault_value(scope, name, value).await.unwrap();
        } else {
            registry.remove_vault_value(scope, name).await.unwrap();
        }
    }

    /// Returns what stays, in both cases.
    pub(in crate::orchestrator) async fn take_down(&self) -> Result<Vec<Leftover>, Vec<Leftover>> {
        let mut leftovers = Vec::new();
        match self.resources.take_down(&mut leftovers).await {
            Ok(was_there) => {
                assert!(was_there);
                Ok(leftovers)
            }
            Err(_) => Err(leftovers),
        }
    }

    pub(in crate::orchestrator) fn fail(&self, step: FakeStep, resource: &str) {
        *self.state.fails.lock().unwrap() = Some((step, resource.to_owned()));
    }

    pub(in crate::orchestrator) fn use_server(&self, server: &str) {
        server.clone_into(&mut self.state.server.lock().unwrap());
    }

    /// From now on, no stored value can be decrypted, as when the server was started
    /// without its key.
    pub(in crate::orchestrator) fn lose_key(&self) {
        self.resources
            .records
            .is_key_lost
            .store(true, Ordering::Relaxed);
    }

    /// Lets something happen at a request such as `forget api.dev`.
    pub(in crate::orchestrator) fn meanwhile(&self, request: &'static str, event: Event) {
        *self.resources.records.event.lock().unwrap() = Some((request, event));
    }

    /// What the adapter did since the last time.
    pub(in crate::orchestrator) fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut self.state.log.lock().unwrap())
    }

    /// Every file that the adapter has made, such as `local/api_dev`.
    pub(in crate::orchestrator) fn files(&self) -> Vec<String> {
        let mut files = Vec::new();
        for server in fs::read_dir(&self.state.folder).into_iter().flatten() {
            let server = server.unwrap();
            for file in fs::read_dir(server.path()).unwrap() {
                let [server, file] = [server.file_name(), file.unwrap().file_name()];
                let [server, file] = [server, file].map(|name| name.into_string().unwrap());
                files.push(format!("{server}/{}", short(&file)));
            }
        }
        files.sort();
        files
    }

    pub(in crate::orchestrator) fn content(&self, file: &str) -> String {
        fs::read_to_string(self.path(file)).unwrap()
    }

    /// Puts something in the resource, as the app does.
    pub(in crate::orchestrator) fn add_data(&self, file: &str, data: &str) {
        let content = format!("{}\ndata {data}", self.content(file));
        fs::write(self.path(file), content).unwrap();
    }

    /// Stops the resource, as when the machine is restarted.
    pub(super) fn stop(&self, file: &str) {
        let content = format!("{}\n{STOPPED}", self.content(file));
        fs::write(self.path(file), content).unwrap();
    }

    /// Makes a file because of which a part of the resource has to stay.
    pub(in crate::orchestrator) fn use_by_the_app(&self, file: &str) {
        let mut path = self.path(file).into_os_string();
        path.push(".app");
        fs::write(path, "").unwrap();
    }

    fn path(&self, file: &str) -> PathBuf {
        let (server, file) = file.split_once('/').unwrap();
        let name = name(&file.replacen('_', ".", 1));
        let ids = [PROJECT, &self.resources.records.environment];
        let [project, environment] = ids.map(|id| Id::parse(id).unwrap());
        let folder = self.state.folder.join(server);
        folder.join(name.outside(&project, &environment))
    }

    pub(in crate::orchestrator) async fn stored(&self) -> Vec<StoredResource> {
        self.resources.records.read().await.unwrap()
    }

    /// Every resource that the server knows, with its state.
    pub(in crate::orchestrator) async fn recorded(&self) -> Vec<String> {
        let stored = self.stored().await.into_iter();
        let shown = stored.map(|StoredResource { record, state, .. }| {
            let state = match state {
                ResourceState::Ready => "ready",
                ResourceState::Creating => "unfinished",
                ResourceState::Renewing => "renewing",
            };
            format!("{} {state}", record.name)
        });
        shown.collect()
    }

    pub(in crate::orchestrator) async fn has_environment(&self) -> bool {
        let TestRecords {
            registry,
            environment,
            ..
        } = &self.resources.records;
        let found = registry.environment(environment.clone()).await;
        found.unwrap().is_some()
    }

    /// What another command would record.
    pub(in crate::orchestrator) fn record_of(&self, resource: &str) -> ResourceRecord {
        let file = format!("local/{}", resource.replacen('.', "_", 1));
        let name_outside = self.path(&file);
        let name_outside = name_outside.file_name().unwrap().to_str().unwrap();
        let record = Record {
            server: "local".to_owned(),
            name: name_outside.to_owned(),
            size: String::new(),
            password: None,
            file: None,
        };
        ResourceRecord {
            name: name(resource),
            kind: FAKE.to_owned(),
            details: json!({ "record": record, "stands_for": {} }),
            uses: Uses::default(),
            settings: SettingsHash {
                form: 1,
                hash: String::new(),
            },
        }
    }

    pub(in crate::orchestrator) async fn record(&self, record: ResourceRecord) {
        let recorded = self
            .resources
            .records
            .record(record, Vec::new(), Vec::new());
        recorded.await.unwrap();
    }
}

const fn no_shell(_: &str) -> Option<OsString> {
    None
}

/// The name of a resource without the part that is the same for all of them.
fn short(name: &str) -> &str {
    &name["wtctl_w8n3r6ty_k7m2x9qd_".len()..]
}

pub(in crate::orchestrator) struct TestRecords {
    registry: Registry,
    pub(in crate::orchestrator) environment: String,
    event: Mutex<Option<(&'static str, Event)>>,
    is_key_lost: AtomicBool,
    lock: Arc<AsyncMutex<()>>,
}

impl TestRecords {
    /// Runs the request, with what was to happen at it.
    async fn send<T>(
        &self,
        request: &str,
        answer: impl Future<Output = Result<T, ChangeError>>,
    ) -> Result<T, String> {
        let event = self.event.lock().unwrap().take_if(|(at, _)| *at == request);
        let environment = self.environment.clone();
        let mut is_lost = false;
        match event.map(|(_, event)| event) {
            None => {}
            Some(Event::LoseAnswer) => is_lost = true,
            Some(Event::RemoveEnvironment) => {
                let listed = self.registry.resources(environment.clone()).await.unwrap();
                let records = listed.into_iter().map(|listed| listed.record);
                let removed = self
                    .registry
                    .remove_environment(environment, records.collect());
                removed.await.unwrap();
            }
            Some(Event::Record(record)) => {
                let recorded =
                    self.registry
                        .record_resource(environment, *record, Vec::new(), Vec::new());
                recorded.await.unwrap();
            }
        }
        let answer = answer.await.map_err(|error| error.to_string());
        if is_lost {
            Err("the answer was lost".to_owned())
        } else {
            answer
        }
    }
}

impl Records for TestRecords {
    type Error = String;
    /// Whether there was such an environment.
    type Dropped = bool;
    type Lock = OwnedMutexGuard<()>;

    async fn lock(&self) -> Result<OwnedMutexGuard<()>, String> {
        Ok(Arc::clone(&self.lock).lock_owned().await)
    }

    async fn read(&self) -> Result<Vec<StoredResource>, String> {
        let read = self.registry.read_resources(self.environment.clone());
        let mut stored = self.send("read", read).await?;
        if self.is_key_lost.load(Ordering::Relaxed) {
            for stored in &mut stored {
                let values = stored.values.iter_mut().chain(&mut stored.secrets);
                values.for_each(|value| value.text = None);
            }
        }
        Ok(stored)
    }

    async fn record(
        &self,
        record: ResourceRecord,
        wanted: Vec<WantedResourceValue>,
        secrets: Vec<ResourceSecret>,
    ) -> Result<StoredResource, String> {
        let request = format!("record {}", record.name);
        let environment = self.environment.clone();
        let recorded = self
            .registry
            .record_resource(environment, record, wanted, secrets);
        Ok(self.send(&request, recorded).await?.resource)
    }

    async fn update(
        &self,
        resource: &ResourceName,
        settings: SettingsHash,
        secrets: Vec<ResourceSecret>,
    ) -> Result<bool, String> {
        let request = format!("update {resource}");
        let environment = self.environment.clone();
        let updated =
            self.registry
                .update_resource(environment, resource.clone(), settings, secrets);
        self.send(&request, updated).await
    }

    async fn finish(&self, resource: &ResourceName) -> Result<bool, String> {
        let environment = self.environment.clone();
        let finished = self.registry.finish_resource(environment, resource.clone());
        self.send(&format!("finish {resource}"), finished).await
    }

    async fn forget(&self, resource: &ResourceName) -> Result<(), String> {
        let environment = self.environment.clone();
        let forgotten = self.registry.forget_resource(environment, resource.clone());
        self.send(&format!("forget {resource}"), forgotten).await
    }

    async fn drop_environment(&self, left: &[ResourceRecord]) -> Result<Option<bool>, String> {
        let environment = self.environment.clone();
        let removed = async {
            let removed = self.registry.remove_environment(environment, left.to_vec());
            match removed.await {
                Ok(removed) => Ok(Some(removed.is_some())),
                Err(ChangeError::HasResources) => Ok(None),
                Err(error) => Err(error),
            }
        };
        self.send("drop", removed).await
    }
}

impl SuspensionRecords for TestRecords {
    async fn suspension(&self) -> Result<Option<Suspension>, String> {
        let found = self.registry.environment(self.environment.clone());
        let found = self.send("suspension", found).await?;
        Ok(found.ok_or("the environment is gone")?.suspension)
    }

    async fn begin_suspension(&self) -> Result<(), String> {
        let begun = self.registry.begin_suspension(self.environment.clone());
        self.send("begin suspension", begun).await
    }

    async fn finish_suspension(&self) -> Result<Suspension, String> {
        let finished = self.registry.finish_suspension(self.environment.clone());
        Ok(self.send("finish suspension", finished).await?.unwrap())
    }

    async fn end_suspension(&self) -> Result<(), String> {
        let ended = self.registry.end_suspension(self.environment.clone());
        self.send("end suspension", ended).await
    }
}

impl ValueRecords for TestRecords {
    async fn values(&self, wanted: Vec<WantedValue>) -> Result<Vec<GeneratedValue>, String> {
        let environment = self.environment.clone();
        let made = self
            .registry
            .make_values(environment, wanted, InUse::Keep, None);
        Ok(self.send("values", made).await?.unwrap().values)
    }

    async fn rotate(&self, wanted: Vec<WantedValue>, scope: &Scope) -> Result<Rotation, String> {
        let environment = self.environment.clone();
        let rotated = self
            .registry
            .rotate_values(environment, wanted, scope.clone());
        Ok(self.send("rotate", rotated).await?.unwrap())
    }

    async fn vault_values(
        &self,
        project: &Id,
        names: Vec<VaultName>,
    ) -> Result<Vec<StoredVaultValue>, String> {
        let scope = VaultScope::Environment {
            id: self.environment.clone(),
            project: project.to_string(),
        };
        let values = self.registry.vault_values(scope, names);
        self.send("vault", values).await
    }
}

/// The line of a resource that does not run.
const STOPPED: &str = "stopped";

/// A resource is a file with its size, its password and a token that is made for it. It can
/// also hold what a file of the worktree says. The app can add lines to it.
struct Fake<const CAN_STOP: bool>(Arc<State>);

struct Settings {
    size: String,
    password: Option<SettingPath>,
    /// Its path starts at the folder of the namespace.
    file: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Record {
    server: String,
    name: String,
    size: String,
    password: Option<SettingPath>,
    /// Its path starts at the folder of the namespace.
    file: Option<String>,
}

impl<const CAN_STOP: bool> Fake<CAN_STOP> {
    fn is_password(setting: &SettingPath) -> bool {
        setting.as_str() == "server.password"
    }

    fn take(&self, step: FakeStep, name: &str) -> Result<(), Failure> {
        let mut fails = self.0.fails.lock().unwrap();
        match fails.take_if(|(at, part)| *at == step && name.contains(part.as_str())) {
            Some(_) => Err(Failure::new(format!("no {step:?}"))),
            None => Ok(()),
        }
    }

    fn log(&self, what: &str, name: &str) {
        let line = format!("{what} {}", short(name));
        self.0.log.lock().unwrap().push(line);
    }

    /// What the file holds of the values.
    fn lines(record: &Record, values: &Values, folder: &Path) -> Result<String, Failure> {
        let password = match &record.password {
            Some(path) => format!("\npassword {}", values.setting(path)?),
            None => String::new(),
        };
        let token = values.made("token")?;
        let mut lines = format!("size {}\ntoken {token}{password}", record.size);
        if let Some(line) = Self::line_of_file(record, folder)? {
            lines.push('\n');
            lines.push_str(&line);
        }
        Ok(lines)
    }

    fn line_of_file(record: &Record, folder: &Path) -> Result<Option<String>, Failure> {
        let Some(file) = &record.file else {
            return Ok(None);
        };
        let content = fs::read_to_string(folder.join(file));
        let content = content.map_err(|error| Failure::new(format!("no file {file}: {error}")))?;
        Ok(Some(format!("file {content}")))
    }

    fn path(&self, record: &Record) -> PathBuf {
        self.0.folder.join(&record.server).join(&record.name)
    }
}

#[expect(clippy::unused_async_trait_impl, reason = "a fake waits for nothing")]
impl<const CAN_STOP: bool> Adapter for Fake<CAN_STOP> {
    const KIND: &'static str = if CAN_STOP { FAKE } else { GUEST };
    const SCHEMA: &'static str = "{}";
    const CAN_STOP: bool = CAN_STOP;
    type Settings = Settings;
    type Record = Record;

    fn is_secret(&self, setting: &SettingPath) -> bool {
        Self::is_password(setting)
    }

    fn is_place(&self, setting: &SettingPath) -> bool {
        setting.as_str() == "server.host"
    }

    fn parse(&self, written: &Setting) -> Result<Settings, Vec<SettingProblem>> {
        let map = |setting: &Setting| match &setting.content {
            SettingContent::Map(settings) => settings.clone(),
            SettingContent::Text(_) | SettingContent::List(_) => BTreeMap::new(),
        };
        let settings = map(written);
        let plain = |name: &str| match settings.get(name).map(|setting| &setting.content) {
            Some(SettingContent::Text(SettingText::Plain(text))) => Some(text.clone()),
            _ => None,
        };
        let server = settings.get("server").map_or_default(map);
        let path = SettingPath::default().key("server").key("password");
        Ok(Settings {
            size: plain("size").unwrap_or_default(),
            password: server.contains_key("password").then_some(path),
            file: plain("file"),
        })
    }

    fn output_names(&self, _: &Settings) -> Vec<OutputName> {
        vec!["SIZE".into(), "URL".into()]
    }

    fn outputs(&self, record: &Record, values: &Values) -> Result<Outputs, Failure> {
        let password = match &record.password {
            Some(path) => format!(":{}", values.setting(path)?),
            None => String::new(),
        };
        let token = values.made("token")?;
        let url = format!("fake://{token}{password}@{}", record.server);
        Ok(Outputs::from([
            ("SIZE".into(), Output::Plain(record.size.clone())),
            ("URL".into(), Output::Secret(url.into())),
        ]))
    }

    fn describe(&self, record: &Record) -> String {
        format!("the file {} on {}", record.name, record.server)
    }

    async fn check(&self, settings: &Settings, values: &Values, _: &Path) -> Result<(), Failure> {
        let mut checked = settings.size.clone();
        if let Some(password) = &settings.password
            && !values.later.contains(password)
        {
            checked.push_str(values.setting(password)?);
        }
        // It is not told the name of the resource, so its settings have to do.
        self.take(FakeStep::Check, &checked)
    }

    async fn plan(
        &self,
        settings: &Settings,
        _: &Values,
        name: &str,
        _: &Path,
    ) -> Result<Plan<Record>, Failure> {
        self.log("plan", name);
        self.take(FakeStep::Plan, name)?;
        Ok(Plan {
            record: Record {
                server: self.0.server.lock().unwrap().clone(),
                name: name.to_owned(),
                size: settings.size.clone(),
                password: settings.password.clone(),
                file: settings.file.clone(),
            },
            wanted: vec![WantedResourceValue {
                name: "token".to_owned(),
                generator: Generator::Text {
                    length: TextLength::default(),
                    secret: true,
                },
            }],
        })
    }

    async fn create(&self, record: &Record, values: &Values, folder: &Path) -> Result<(), Failure> {
        self.log("create", &record.name);
        self.take(FakeStep::Create, &record.name)?;
        let path = self.path(record);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "").unwrap();
        self.take(FakeStep::CreateHalf, &record.name)?;
        fs::write(&path, Self::lines(record, values, folder)?).unwrap();
        Ok(())
    }

    /// It logs only what changes something.
    async fn start(&self, record: &Record, _: &Values, folder: &Path) -> Result<Effect, Failure> {
        self.take(FakeStep::Start, &record.name)?;
        let path = self.path(record);
        let before = fs::read_to_string(&path).unwrap();
        let of_file = Self::line_of_file(record, folder)?;
        let lines = before.lines().filter(|line| *line != STOPPED);
        let lines = lines.map(|line| match &of_file {
            Some(of_file) if line.starts_with("file ") => of_file,
            _ => line,
        });
        let after = lines.collect::<Vec<_>>().join("\n");
        if after == before {
            return Ok(Effect::Nothing);
        }
        self.log("start", &record.name);
        fs::write(path, after).unwrap();
        Ok(Effect::Changed)
    }

    async fn stop(&self, record: &Record) -> Result<(), Failure> {
        self.log("stop", &record.name);
        self.take(FakeStep::Stop, &record.name)?;
        let path = self.path(record);
        // An unfinished one need not be there.
        if let Ok(content) = fs::read_to_string(&path)
            && !content.ends_with(STOPPED)
        {
            fs::write(path, format!("{content}\n{STOPPED}")).unwrap();
        }
        Ok(())
    }

    /// Unlike `start`, it leaves alone what comes from a file of the worktree.
    async fn resume(&self, record: &Record, _: &Values, _: &Path) -> Result<(), Failure> {
        self.log("resume", &record.name);
        self.take(FakeStep::Resume, &record.name)?;
        let path = self.path(record);
        let content = fs::read_to_string(&path).unwrap();
        let running = content.strip_suffix(STOPPED).unwrap_or(&content);
        fs::write(path, running.trim_end()).unwrap();
        Ok(())
    }

    async fn renew(&self, record: &Record, values: &Values, folder: &Path) -> Result<(), Failure> {
        self.log("renew", &record.name);
        self.take(FakeStep::Renew, &record.name)?;
        let mut content = Self::lines(record, values, folder)?;
        let path = self.path(record);
        for data in fs::read_to_string(&path).unwrap().lines() {
            if data.starts_with("data ") {
                content.push('\n');
                content.push_str(data);
            }
        }
        fs::write(path, content).unwrap();
        Ok(())
    }

    async fn remove(&self, record: &Record, _: &Values) -> Result<Vec<LeftBehind>, Failure> {
        self.log("remove", &record.name);
        self.take(FakeStep::Remove, &record.name)?;
        let path = self.path(record);
        let mut app = path.clone().into_os_string();
        app.push(".app");
        if PathBuf::from(app).exists() {
            return Ok(vec![LeftBehind {
                part: self.describe(record),
                because_of: format!("the file {}.app", record.name),
            }]);
        }
        match fs::remove_file(path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(Failure::new(error.to_string()))
            }
            Ok(()) | Err(_) => Ok(Vec::new()),
        }
    }
}
