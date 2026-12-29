use std::collections::BTreeMap;
use std::path::Path;
use std::pin::Pin;

use serde_json::Value;
use wtctl_model::{OutputName, Outputs, Setting, SettingPath, SettingProblem};

use crate::compose::Compose;
use crate::postgres::Postgres;
use crate::{Adapter, Effect, Failure, LeftBehind, Plan, Values};

/// The adapters that there are, by their kind.
///
/// Records go in and out as JSON, so that nobody else has to know their types. Each
/// operation fails for a kind that is not there, and for a record or settings that the
/// adapter does not understand.
#[derive(Default)]
pub struct Adapters(BTreeMap<&'static str, Box<dyn AnyAdapter>>);

impl Adapters {
    /// All that wtctl has. A new one is added here, and nowhere else.
    #[must_use]
    pub fn built_in() -> Self {
        Self::default().with(Compose).with(Postgres)
    }

    #[must_use]
    pub fn with<A: Adapter>(mut self, adapter: A) -> Self {
        self.0.insert(A::KIND, Box::new(adapter));
        self
    }

    /// Every kind that there is.
    pub fn kinds(&self) -> impl Iterator<Item = &'static str> {
        self.0.keys().copied()
    }

    /// Every kind with the JSON Schema of its settings.
    pub fn schemas(&self) -> impl Iterator<Item = (&'static str, &'static str)> {
        let adapters = self.0.iter();
        adapters.map(|(kind, adapter)| (*kind, adapter.schema()))
    }

    /// The outputs that a resource with these settings has, or what is wrong with them.
    /// There is nothing for a kind that is not there.
    #[must_use]
    pub fn output_names(
        &self,
        kind: &str,
        settings: &Setting,
    ) -> Option<Result<Vec<OutputName>, Vec<SettingProblem>>> {
        let adapter = self.0.get(kind)?;
        Some(adapter.output_names(settings))
    }

    pub fn is_secret(&self, kind: &str, setting: &SettingPath) -> Result<bool, Failure> {
        Ok(self.of(kind)?.is_secret(setting))
    }

    /// Whether the setting says where a resource of the kind is.
    #[must_use]
    pub fn is_place(&self, kind: &str, setting: &SettingPath) -> bool {
        self.of(kind).is_ok_and(|adapter| adapter.is_place(setting))
    }

    pub fn outputs(&self, kind: &str, record: &Value, values: &Values) -> Result<Outputs, Failure> {
        self.of(kind)?.outputs(record, values)
    }

    /// What the resource is and where. For a record that nobody understands, that is the
    /// record itself, which holds no secret.
    #[must_use]
    pub fn describe(&self, kind: &str, record: &Value) -> String {
        self.of(kind)
            .and_then(|adapter| adapter.describe(record))
            .unwrap_or_else(|_| format!("a resource of the kind `{kind}` with the record {record}"))
    }

    pub async fn check(
        &self,
        kind: &str,
        settings: &Setting,
        values: &Values,
        folder: &Path,
    ) -> Result<(), Failure> {
        self.of(kind)?.check(settings, values, folder).await
    }

    pub async fn plan(
        &self,
        kind: &str,
        settings: &Setting,
        values: &Values,
        name: &str,
        folder: &Path,
    ) -> Result<Plan<Value>, Failure> {
        self.of(kind)?.plan(settings, values, name, folder).await
    }

    pub async fn create(
        &self,
        kind: &str,
        record: &Value,
        values: &Values,
        folder: &Path,
    ) -> Result<(), Failure> {
        self.of(kind)?.create(record, values, folder).await
    }

    pub async fn start(
        &self,
        kind: &str,
        record: &Value,
        values: &Values,
        folder: &Path,
    ) -> Result<Effect, Failure> {
        self.of(kind)?.start(record, values, folder).await
    }

    /// Whether resources of the kind can be stopped. Those of one that is not there cannot.
    #[must_use]
    pub fn can_stop(&self, kind: &str) -> bool {
        self.of(kind).is_ok_and(AnyAdapter::can_stop)
    }

    pub async fn stop(&self, kind: &str, record: &Value) -> Result<(), Failure> {
        self.of(kind)?.stop(record).await
    }

    pub async fn resume(
        &self,
        kind: &str,
        record: &Value,
        values: &Values,
        folder: &Path,
    ) -> Result<(), Failure> {
        self.of(kind)?.resume(record, values, folder).await
    }

    pub async fn renew(
        &self,
        kind: &str,
        record: &Value,
        values: &Values,
        folder: &Path,
    ) -> Result<(), Failure> {
        self.of(kind)?.renew(record, values, folder).await
    }

    pub async fn remove(
        &self,
        kind: &str,
        record: &Value,
        values: &Values,
    ) -> Result<Vec<LeftBehind>, Failure> {
        self.of(kind)?.remove(record, values).await
    }

    fn of(&self, kind: &str) -> Result<&dyn AnyAdapter, Failure> {
        let adapter = self.0.get(kind).map(AsRef::as_ref);
        adapter.ok_or_else(|| Failure::new(format!("this wtctl knows no kind `{kind}`")))
    }
}

type Answer<'a, T> = Pin<Box<dyn Future<Output = Result<T, Failure>> + Send + 'a>>;

/// An adapter whose own types are hidden.
trait AnyAdapter: Send + Sync {
    fn schema(&self) -> &'static str;
    fn can_stop(&self) -> bool;
    fn output_names(&self, settings: &Setting) -> Result<Vec<OutputName>, Vec<SettingProblem>>;
    fn is_secret(&self, setting: &SettingPath) -> bool;
    fn is_place(&self, setting: &SettingPath) -> bool;
    fn outputs(&self, record: &Value, values: &Values) -> Result<Outputs, Failure>;
    fn describe(&self, record: &Value) -> Result<String, Failure>;
    fn check<'a>(
        &'a self,
        settings: &'a Setting,
        values: &'a Values,
        folder: &'a Path,
    ) -> Answer<'a, ()>;
    fn plan<'a>(
        &'a self,
        settings: &'a Setting,
        values: &'a Values,
        name: &'a str,
        folder: &'a Path,
    ) -> Answer<'a, Plan<Value>>;
    fn create<'a>(
        &'a self,
        record: &'a Value,
        values: &'a Values,
        folder: &'a Path,
    ) -> Answer<'a, ()>;
    fn start<'a>(
        &'a self,
        record: &'a Value,
        values: &'a Values,
        folder: &'a Path,
    ) -> Answer<'a, Effect>;
    fn stop<'a>(&'a self, record: &'a Value) -> Answer<'a, ()>;
    fn resume<'a>(
        &'a self,
        record: &'a Value,
        values: &'a Values,
        folder: &'a Path,
    ) -> Answer<'a, ()>;
    fn renew<'a>(
        &'a self,
        record: &'a Value,
        values: &'a Values,
        folder: &'a Path,
    ) -> Answer<'a, ()>;
    fn remove<'a>(&'a self, record: &'a Value, values: &'a Values) -> Answer<'a, Vec<LeftBehind>>;
}

impl<A: Adapter> AnyAdapter for A {
    fn schema(&self) -> &'static str {
        A::SCHEMA
    }

    fn can_stop(&self) -> bool {
        A::CAN_STOP
    }

    fn output_names(&self, settings: &Setting) -> Result<Vec<OutputName>, Vec<SettingProblem>> {
        Ok(Adapter::output_names(self, &self.parse(settings)?))
    }

    fn is_place(&self, setting: &SettingPath) -> bool {
        Adapter::is_place(self, setting)
    }

    fn is_secret(&self, setting: &SettingPath) -> bool {
        Adapter::is_secret(self, setting)
    }

    fn outputs(&self, record: &Value, values: &Values) -> Result<Outputs, Failure> {
        Adapter::outputs(self, &read::<A>(record)?, values)
    }

    fn describe(&self, record: &Value) -> Result<String, Failure> {
        Ok(Adapter::describe(self, &read::<A>(record)?))
    }

    fn check<'a>(
        &'a self,
        settings: &'a Setting,
        values: &'a Values,
        folder: &'a Path,
    ) -> Answer<'a, ()> {
        Box::pin(async move {
            let settings = understand(self, settings)?;
            Adapter::check(self, &settings, values, folder).await
        })
    }

    fn plan<'a>(
        &'a self,
        settings: &'a Setting,
        values: &'a Values,
        name: &'a str,
        folder: &'a Path,
    ) -> Answer<'a, Plan<Value>> {
        Box::pin(async move {
            let settings = understand(self, settings)?;
            let Plan { record, wanted } =
                Adapter::plan(self, &settings, values, name, folder).await?;
            let record = serde_json::to_value(record)
                .map_err(|e| Failure::new(format!("its record cannot be written: {e}")))?;
            Ok(Plan { record, wanted })
        })
    }

    fn create<'a>(
        &'a self,
        record: &'a Value,
        values: &'a Values,
        folder: &'a Path,
    ) -> Answer<'a, ()> {
        Box::pin(async move { Adapter::create(self, &read::<A>(record)?, values, folder).await })
    }

    fn start<'a>(
        &'a self,
        record: &'a Value,
        values: &'a Values,
        folder: &'a Path,
    ) -> Answer<'a, Effect> {
        Box::pin(async move { Adapter::start(self, &read::<A>(record)?, values, folder).await })
    }

    fn stop<'a>(&'a self, record: &'a Value) -> Answer<'a, ()> {
        Box::pin(async move { Adapter::stop(self, &read::<A>(record)?).await })
    }

    fn resume<'a>(
        &'a self,
        record: &'a Value,
        values: &'a Values,
        folder: &'a Path,
    ) -> Answer<'a, ()> {
        Box::pin(async move { Adapter::resume(self, &read::<A>(record)?, values, folder).await })
    }

    fn renew<'a>(
        &'a self,
        record: &'a Value,
        values: &'a Values,
        folder: &'a Path,
    ) -> Answer<'a, ()> {
        Box::pin(async move { Adapter::renew(self, &read::<A>(record)?, values, folder).await })
    }

    fn remove<'a>(&'a self, record: &'a Value, values: &'a Values) -> Answer<'a, Vec<LeftBehind>> {
        Box::pin(async move { Adapter::remove(self, &read::<A>(record)?, values).await })
    }
}

fn read<A: Adapter>(record: &Value) -> Result<A::Record, Failure> {
    serde::Deserialize::deserialize(record)
        .map_err(|e| Failure::new(format!("its record cannot be read: {e}")))
}

fn understand<A: Adapter>(adapter: &A, settings: &Setting) -> Result<A::Settings, Failure> {
    adapter.parse(settings).map_err(|problems| {
        let problems: Vec<_> = problems.iter().map(ToString::to_string).collect();
        Failure::new(problems.join("; "))
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// Its record is the size of the resource.
    struct Fake;

    #[expect(clippy::unused_async_trait_impl, reason = "a fake waits for nothing")]
    impl Adapter for Fake {
        const KIND: &'static str = "fake";
        const SCHEMA: &'static str = "{}";
        type Settings = ();
        type Record = u32;

        fn is_secret(&self, _: &SettingPath) -> bool {
            false
        }

        fn parse(&self, _: &Setting) -> Result<(), Vec<SettingProblem>> {
            Ok(())
        }

        fn output_names(&self, (): &()) -> Vec<OutputName> {
            Vec::new()
        }

        fn outputs(&self, _: &u32, _: &Values) -> Result<Outputs, Failure> {
            Ok(Outputs::new())
        }

        fn describe(&self, record: &u32) -> String {
            format!("a fake of size {record}")
        }

        async fn check(&self, (): &(), _: &Values, _: &Path) -> Result<(), Failure> {
            Ok(())
        }

        async fn plan(&self, (): &(), _: &Values, _: &str, _: &Path) -> Result<Plan<u32>, Failure> {
            let wanted = Vec::new();
            Ok(Plan { record: 3, wanted })
        }

        async fn create(&self, _: &u32, _: &Values, _: &Path) -> Result<(), Failure> {
            Ok(())
        }

        async fn renew(&self, _: &u32, _: &Values, _: &Path) -> Result<(), Failure> {
            Ok(())
        }

        async fn remove(&self, _: &u32, _: &Values) -> Result<Vec<LeftBehind>, Failure> {
            Ok(Vec::new())
        }
    }

    #[tokio::test]
    async fn an_adapter_is_found_by_its_kind_and_reads_only_its_own_records() {
        let adapters = Adapters::default().with(Fake);
        let values = Values::default();
        for (kind, record, removed, described) in [
            ("fake", json!(3), Ok(Vec::new()), "a fake of size 3"),
            (
                "fake",
                json!("three"),
                Err("its record cannot be read: invalid type: string \"three\", expected u32"),
                "a resource of the kind `fake` with the record \"three\"",
            ),
            (
                "other",
                json!(3),
                Err("this wtctl knows no kind `other`"),
                "a resource of the kind `other` with the record 3",
            ),
        ] {
            let removed = removed.map_err(Failure::new);
            assert_eq!(adapters.remove(kind, &record, &values).await, removed);
            assert_eq!(adapters.describe(kind, &record), described);
        }
    }
}
