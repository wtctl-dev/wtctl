use std::path::Path;
use std::time::Duration;

use tokio::io::AsyncReadExt;
use tokio::time::timeout;
use wtctl_platform::{ConnectError, Stream};

use super::error::Error;
use crate::protocol::{self, Answer, ErrorKind, Request};

const EXIT_LIMIT: Duration = Duration::from_secs(10);

/// A server that did what it was asked.
pub(super) struct Answered {
    /// The version of the server.
    pub(super) version: String,
    stream: Stream,
}

/// Sends one request to the server that listens on `socket`, and reads its
/// reply.
pub(super) async fn send(socket: &Path, request: Request) -> Result<Answered, Error> {
    let mut stream = match wtctl_platform::connect(socket).await {
        Ok(stream) => stream,
        Err(ConnectError::NoListener) => {
            return Err(Error::ServerNotRunning {
                socket: socket.to_owned(),
            });
        }
        Err(error) => return Err(unreachable(socket, &error.to_string())),
    };

    let exchange = async {
        protocol::write_request(&mut stream, request).await?;
        protocol::read_reply(&mut stream).await
    };
    let reply = exchange
        .await
        .map_err(|error: protocol::Error| unreachable(socket, &error.to_string()))?;

    match reply.answer {
        Answer::Ok {} => Ok(Answered {
            version: reply.version,
            stream,
        }),
        Answer::Error {
            kind: ErrorKind::VersionMismatch,
        } => Err(Error::VersionMismatch {
            server: reply.version,
        }),
    }
}

impl Answered {
    /// Waits for the server to exit. A server that was asked to stop keeps the
    /// connection open for as long as it lives.
    pub(super) async fn exited(mut self, socket: &Path) -> Result<(), Error> {
        // However the connection ends, the server is gone.
        match timeout(EXIT_LIMIT, self.stream.read_to_end(&mut Vec::new())).await {
            Ok(_) => Ok(()),
            Err(_) => Err(unreachable(
                socket,
                &format!(
                    "it agreed to stop, but has not exited after {} seconds",
                    EXIT_LIMIT.as_secs()
                ),
            )),
        }
    }
}

fn unreachable(socket: &Path, reason: &str) -> Error {
    Error::ServerUnreachable {
        socket: socket.to_owned(),
        reason: reason.to_owned(),
    }
}
