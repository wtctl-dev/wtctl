use wtctl_platform::Stream;

use super::log;
use crate::protocol::{self, Answer, ErrorKind, Incoming, Request};

/// Answers the one request a connection carries. Gives the connection back
/// when the caller asked the server to stop, and closes it otherwise.
pub(super) async fn handle(mut stream: Stream) -> Option<Stream> {
    let (answer, stop) = match protocol::read_request(&mut stream).await {
        Ok(Incoming::Request(Request::Status)) => (Answer::Ok {}, false),
        Ok(Incoming::Request(Request::Stop)) => (Answer::Ok {}, true),
        Ok(Incoming::OtherVersion(version)) => {
            log::line(format_args!(
                "refused a request from another version of wtctl, {version:?}"
            ));
            let kind = ErrorKind::VersionMismatch;
            (Answer::Error { kind }, false)
        }
        Err(error) => {
            log::line(format_args!("closed a connection: {error}"));
            return None;
        }
    };

    if let Err(error) = protocol::write_reply(&mut stream, answer).await {
        log::line(format_args!("could not answer a request: {error}"));
    }
    stop.then_some(stream)
}
