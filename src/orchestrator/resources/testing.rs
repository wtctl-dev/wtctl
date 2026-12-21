//! A kind of resource that is a file, and the records of a real registry. Both can be
//! told to fail.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tempfile::TempDir;
use wtctl_adapters::{Adapter, Adapters, Failure, LeftBehind, Plan, Values};
use wtctl_model::{
    Generator, Id, OutputName, Outputs, ResourceName, ResourceRecord, ResourceSecret,
    ResourceState, Setting, SettingContent, SettingPath, SettingProblem, SettingText, SettingsHash,
    StoredResource, TextLength, Uses, WantedResourceValue,
};
use wtctl_registry::{ChangeError, Files, Registry};

use super::declared::Named;
use super::{Declared, Leftover, NotSetUp, Records, Report, Resources};

const PROJECT: &str = "w8n3r6ty";

/// Parses a name such as `api.dev`.
pub(super) fn name(text: &str) -> ResourceName {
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
        kind: Fake::KIND.to_owned(),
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
            let secret = format!("the secret of {text}").into();
            let written = text;
            named.insert(path.clone(), Named { written, secret });
            SettingContent::Text(SettingText::Named)
        }
        Value::String(text) if Fake::is_password(path) => {
            let (written, secret) = (String::new(), text.into());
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
pub(super) enum FakeStep {
    Check,
    Plan,
    /// Before anything is there.
    Create,
    /// When a part is there.
    CreateHalf,
    Remove,
}

/// Something that happens when a request is sent to the server.
pub(super) enum Event {
    /// The server does what it is asked, and the command does not hear of it.
    LoseAnswer,
    /// Before the request, another command removes the environment.
    RemoveEnvironment,
    /// Before the request, another command records this.
    Record(Box<ResourceRecord>),
}

pub(super) struct World {
    state: Arc<State>,
    pub(super) resources: Resources<TestRecords>,
    _dir: TempDir,
}

struct State {
    /// It has a folder for each server, with a file for each resource.
    folder: PathBuf,
    /// The server that the settings of a resource lead to in the current shell.
    server: Mutex<String>,
    /// The next time that this step is taken for a resource with this in its name, or
    /// this check is made, it fails.
    fails: Mutex<Option<(FakeStep, String)>>,
    log: Mutex<Vec<String>>,
}

impl World {
    pub(super) async fn new() -> Self {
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
                adapters: Adapters::default().with(Fake(Arc::clone(&state))),
                records: TestRecords {
                    registry,
                    environment: environment.unwrap(),
                    event: Mutex::default(),
                },
            },
            state,
            _dir: dir,
        }
    }

    /// Returns the report in both cases.
    pub(super) async fn set_up(
        &self,
        declared: Vec<Declared>,
    ) -> Result<Report, Box<(Report, NotSetUp<String>)>> {
        let ids = [PROJECT, &self.resources.records.environment];
        let [project, environment] = ids.map(|id| Id::parse(id).unwrap());
        let mut report = Report::default();
        let set_up = self
            .resources
            .set_up(&project, &environment, declared, &mut report);
        match set_up.await {
            Ok(()) => Ok(report),
            Err(error) => Err(Box::new((report, error))),
        }
    }

    /// Returns what stays, in both cases.
    pub(super) async fn take_down(&self) -> Result<Vec<Leftover>, Vec<Leftover>> {
        let mut leftovers = Vec::new();
        match self.resources.take_down(&mut leftovers).await {
            Ok(was_there) => {
                assert!(was_there);
                Ok(leftovers)
            }
            Err(_) => Err(leftovers),
        }
    }

    pub(super) fn fail(&self, step: FakeStep, resource: &str) {
        *self.state.fails.lock().unwrap() = Some((step, resource.to_owned()));
    }

    pub(super) fn use_server(&self, server: &str) {
        server.clone_into(&mut self.state.server.lock().unwrap());
    }

    /// Lets something happen at a request such as `forget api.dev`.
    pub(super) fn meanwhile(&self, request: &'static str, event: Event) {
        *self.resources.records.event.lock().unwrap() = Some((request, event));
    }

    /// What the adapter did since the last time.
    pub(super) fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut self.state.log.lock().unwrap())
    }

    /// Every file that the adapter has made, such as `local/api_dev`.
    pub(super) fn files(&self) -> Vec<String> {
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

    pub(super) fn content(&self, file: &str) -> String {
        fs::read_to_string(self.path(file)).unwrap()
    }

    /// Makes a file because of which a part of the resource has to stay.
    pub(super) fn use_by_the_app(&self, file: &str) {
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

    pub(super) async fn stored(&self) -> Vec<StoredResource> {
        self.resources.records.read().await.unwrap()
    }

    /// Every resource that the server knows, with its state.
    pub(super) async fn recorded(&self) -> Vec<String> {
        let stored = self.stored().await.into_iter();
        let shown = stored.map(|StoredResource { record, state, .. }| {
            let state = match state {
                ResourceState::Ready => "ready",
                ResourceState::Creating => "unfinished",
            };
            format!("{} {state}", record.name)
        });
        shown.collect()
    }

    pub(super) async fn has_environment(&self) -> bool {
        let TestRecords {
            registry,
            environment,
            ..
        } = &self.resources.records;
        registry.has_environment(environment.clone()).await.unwrap()
    }

    /// What another command would record.
    pub(super) fn record_of(&self, resource: &str) -> ResourceRecord {
        let file = format!("local/{}", resource.replacen('.', "_", 1));
        let name_outside = self.path(&file);
        let name_outside = name_outside.file_name().unwrap().to_str().unwrap();
        let record = Record {
            server: "local".to_owned(),
            name: name_outside.to_owned(),
            size: String::new(),
            password: None,
        };
        ResourceRecord {
            name: name(resource),
            kind: Fake::KIND.to_owned(),
            details: json!({ "record": record, "stands_for": {} }),
            uses: Uses::default(),
            settings: SettingsHash {
                form: 1,
                hash: String::new(),
            },
        }
    }

    pub(super) async fn record(&self, record: ResourceRecord) {
        let recorded = self
            .resources
            .records
            .record(record, Vec::new(), Vec::new());
        recorded.await.unwrap();
    }
}

/// The name of a resource without the part that is the same for all of them.
fn short(name: &str) -> &str {
    &name["wtctl_w8n3r6ty_k7m2x9qd_".len()..]
}

pub(super) struct TestRecords {
    registry: Registry,
    environment: String,
    event: Mutex<Option<(&'static str, Event)>>,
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

    async fn read(&self) -> Result<Vec<StoredResource>, String> {
        let read = self.registry.read_resources(self.environment.clone());
        self.send("read", read).await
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

/// A resource is a file with its size, its password and a token that is made for it.
struct Fake(Arc<State>);

struct Settings {
    size: String,
    password: Option<SettingPath>,
}

#[derive(Serialize, Deserialize)]
struct Record {
    server: String,
    name: String,
    size: String,
    password: Option<SettingPath>,
}

impl Fake {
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

    fn path(&self, record: &Record) -> PathBuf {
        self.0.folder.join(&record.server).join(&record.name)
    }
}

#[expect(clippy::unused_async_trait_impl, reason = "a fake waits for nothing")]
impl Adapter for Fake {
    const KIND: &'static str = "fake";
    type Settings = Settings;
    type Record = Record;

    fn is_secret(&self, setting: &SettingPath) -> bool {
        Self::is_password(setting)
    }

    fn parse(&self, written: &Setting) -> Result<Settings, Vec<SettingProblem>> {
        let map = |setting: &Setting| match &setting.content {
            SettingContent::Map(settings) => settings.clone(),
            SettingContent::Text(_) | SettingContent::List(_) => BTreeMap::new(),
        };
        let settings = map(written);
        let size = settings.get("size").map(|size| &size.content);
        let server = settings.get("server").map_or_default(map);
        let path = SettingPath::default().key("server").key("password");
        Ok(Settings {
            size: match size {
                Some(SettingContent::Text(SettingText::Plain(size))) => size.clone(),
                _ => String::new(),
            },
            password: server.contains_key("password").then_some(path),
        })
    }

    fn output_names(&self, _: &Settings) -> Vec<OutputName> {
        Vec::new()
    }

    fn outputs(&self, _: &Record, _: &Values) -> Result<Outputs, Failure> {
        Ok(Outputs::new())
    }

    fn describe(&self, record: &Record) -> String {
        format!("the file {} on {}", record.name, record.server)
    }

    async fn check(&self, settings: &Settings, values: &Values) -> Result<(), Failure> {
        if let Some(password) = &settings.password {
            values.setting(password)?;
        }
        // It is not told the name of the resource, so a size has to do.
        self.take(FakeStep::Check, &settings.size)
    }

    async fn plan(
        &self,
        settings: &Settings,
        _: &Values,
        name: &str,
    ) -> Result<Plan<Record>, Failure> {
        self.log("plan", name);
        self.take(FakeStep::Plan, name)?;
        Ok(Plan {
            record: Record {
                server: self.0.server.lock().unwrap().clone(),
                name: name.to_owned(),
                size: settings.size.clone(),
                password: settings.password.clone(),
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

    async fn create(&self, record: &Record, values: &Values) -> Result<(), Failure> {
        self.log("create", &record.name);
        self.take(FakeStep::Create, &record.name)?;
        let path = self.path(record);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "").unwrap();
        self.take(FakeStep::CreateHalf, &record.name)?;
        let password = match &record.password {
            Some(path) => format!("\npassword {}", values.setting(path)?),
            None => String::new(),
        };
        let token = values.made("token")?;
        let content = format!("size {}\ntoken {token}{password}", record.size);
        fs::write(&path, content).unwrap();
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
