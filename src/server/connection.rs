use tracing::warn;
use wtctl_platform::Stream;

use crate::protocol::{self, Answer, ErrorKind, Incoming, Request};

/// Answers the one request a connection carries. Gives the connection back
/// when the caller may wait for the server to exit, because it asked for that
/// or because the server is already `stopping`, and closes it otherwise.
pub(super) async fn handle(mut stream: Stream, stopping: bool) -> Option<Stream> {
    let (answer, wait) = match protocol::read_request(&mut stream).await {
        Ok(Incoming::Request(Request::Status)) => (Answer::Ok { stopping }, stopping),
        Ok(Incoming::Request(Request::Stop)) => (Answer::Ok { stopping }, true),
        Ok(Incoming::OtherVersion(version)) => {
            warn!("refused a request from another version of wtctl, {version:?}");
            let kind = ErrorKind::VersionMismatch;
            (Answer::Error { kind }, false)
        }
        Err(error) => {
            warn!("closed a connection: {error}");
            return None;
        }
    };

    if let Err(error) = protocol::write_reply(&mut stream, answer).await {
        warn!("could not answer a request: {error}");
    }
    wait.then_some(stream)
}
