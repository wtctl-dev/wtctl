use std::collections::HashSet;
use std::ops::Range;

use wtctl_model::{Generator, PortRange};
use wtctl_platform::is_port_in_use;

use super::{Context, ValueHandler};
use crate::ChangeError;
use crate::generated_value::store::Store;

/// They lie above the ports that tools use by default, and below those that
/// Linux and macOS choose for outgoing connections, from 32768 and from 49152.
/// Kubernetes uses 30000 to 32767.
const fn numbers(range: PortRange) -> Range<u16> {
    match range {
        PortRange::Web => 20000..24000,
        PortRange::Database => 24000..26000,
        PortRange::Common => 26000..30000,
    }
}

/// A port that no environment has and no program uses.
pub(super) struct Port {
    pub(super) range: PortRange,
}

impl ValueHandler for Port {
    /// The port comes from the common range when its own has none.
    fn create(&self, context: &Context<'_>) -> Result<String, ChangeError> {
        let taken = taken(context.store)?;
        for range in [self.range, PortRange::Common] {
            if let Some(port) = find(numbers(range), &taken)? {
                return Ok(port.to_string());
            }
        }
        Err(ChangeError::NoFreePort)
    }

    /// What matters is that nobody else has the port, and not that it is another
    /// one. When `old` is the last free port, it is better than none.
    fn renew(&self, context: &Context<'_>, _old: &str) -> Result<String, ChangeError> {
        self.create(context)
    }
}

/// The ports that environments have.
fn taken(store: &Store<'_>) -> rusqlite::Result<HashSet<u16>> {
    let ports = store.of_kind(Generator::PORT)?;
    Ok(ports.iter().filter_map(|port| port.parse().ok()).collect())
}

/// The search starts at a random place. The lowest free port would often be one
/// that was given back a moment ago, and an open browser tab would then show the
/// app of another worktree.
fn find(range: Range<u16>, taken: &HashSet<u16>) -> Result<Option<u16>, getrandom::Error> {
    let mut bytes = [0; 2];
    getrandom::fill(&mut bytes)?;
    let Range { start, end } = range;
    let first = start + u16::from_le_bytes(bytes) % (end - start);
    Ok((first..end)
        .chain(start..first)
        .find(|port| !taken.contains(port) && !is_port_in_use(*port)))
}

#[cfg(test)]
pub(crate) mod tests {
    use std::net::TcpListener;

    use wtctl_model::{ValueOwner, VariableName};

    use super::*;
    use crate::Registry;
    use crate::generated_value::store::{Kept, Stored};
    use crate::testing::open;

    /// Gives every one of these ports that is free to an environment of its own,
    /// and returns the ID of that.
    pub(crate) async fn take_ports(registry: &Registry, ports: Range<u16>) -> String {
        let attempt = format!("{ports:?}");
        let id = registry.create_environment("other", &attempt, "/w").await;
        let id = id.unwrap();
        let environment = id.clone();
        registry
            .change(move |transaction| {
                let store = Store::new(transaction);
                let taken = taken(&store)?;
                for port in ports.filter(|port| !taken.contains(port)) {
                    let owner = ValueOwner::Variable(VariableName {
                        namespace: "app".to_owned(),
                        name: format!("P{port}"),
                    });
                    let stored = Stored {
                        generator: Generator::Port {
                            range: PortRange::Common,
                        },
                        value: Kept::Plain(port.to_string()),
                    };
                    store.insert(&environment, &owner, &stored)?;
                }
                Ok::<_, ChangeError>(())
            })
            .await
            .unwrap();
        id
    }

    async fn registry() -> (tempfile::TempDir, Registry) {
        let dir = tempfile::tempdir().unwrap();
        let registry = open(dir.path()).await;
        (dir, registry)
    }

    async fn create(registry: &Registry, range: PortRange) -> Result<u16, ChangeError> {
        let created = registry.change(move |transaction| {
            let owner = ValueOwner::Variable(VariableName {
                namespace: "app".to_owned(),
                name: "PORT".to_owned(),
            });
            Port { range }.create(&Context {
                environment: "k7m2x9qd",
                owner: &owner,
                store: &Store::new(transaction),
            })
        });
        Ok(created.await?.parse().unwrap())
    }

    #[tokio::test]
    async fn a_port_comes_from_its_range_and_then_from_the_common_one() {
        let (_dir, registry) = registry().await;
        for (range, numbers) in [
            (PortRange::Web, 20000..24000),
            (PortRange::Database, 24000..26000),
            (PortRange::Common, 26000..30000),
        ] {
            let port = create(&registry, range).await.unwrap();
            assert!(numbers.contains(&port), "{port}");
        }

        take_ports(&registry, 20000..24000).await;
        let port = create(&registry, PortRange::Web).await.unwrap();
        assert!((26000..30000).contains(&port), "{port}");

        take_ports(&registry, 26000..30000).await;
        for range in [PortRange::Web, PortRange::Common] {
            let failed = create(&registry, range).await;
            assert!(matches!(failed, Err(ChangeError::NoFreePort)), "{failed:?}");
        }
    }

    #[tokio::test]
    async fn a_port_that_a_program_uses_is_not_given() {
        let (_dir, registry) = registry().await;
        let listener = (24000..26000).find_map(|port| TcpListener::bind(("127.0.0.1", port)).ok());
        let listener = listener.unwrap();
        let used = listener.local_addr().unwrap().port();
        take_ports(&registry, 24000..used).await;
        take_ports(&registry, used + 1..26000).await;

        let port = create(&registry, PortRange::Database).await.unwrap();
        assert!((26000..30000).contains(&port), "{port}");
    }
}
