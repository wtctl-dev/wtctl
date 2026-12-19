//! The messages exchanged between the CLI and the server.
//!
//! They are private to this binary and may change in any release. Nothing
//! outside it may rely on them.
//!
//! One part stays the same in every release, because a CLI has to deal with a
//! server of another version: the fields `version` and `request` of a
//! request, the fields `version`, `ok` and `error.kind` of a reply, the
//! request `stop`, and the error kind `version_mismatch`.

mod line;

use std::ops::Not;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncWrite};

pub(crate) use line::Error;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "request", rename_all = "snake_case")]
pub(crate) enum Request {
    Status,
    Stop,
}

#[derive(Serialize)]
struct RequestMessage {
    version: &'static str,
    #[serde(flatten)]
    request: Request,
}

/// What can be read of a request from any version.
#[derive(Deserialize)]
struct RequestHead {
    version: String,
    request: String,
}

/// A request as the server sees it.
pub(crate) enum Incoming {
    Request(Request),
    /// It comes from this other version, and must be refused.
    OtherVersion(String),
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Reply {
    /// The version of the server.
    pub(crate) version: String,
    #[serde(flatten)]
    pub(crate) answer: Answer,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Answer {
    Ok {
        /// The server was already stopping when the request came. It then keeps
        /// the connection open for as long as it lives.
        #[serde(default, skip_serializing_if = "Not::not")]
        stopping: bool,
        /// Only the answer to `Request::Status` holds it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        database: Option<Database>,
    },
    Error {
        kind: ErrorKind,
    },
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Database {
    pub(crate) path: String,
    /// The version of its layout.
    pub(crate) layout: u32,
}

/// There is no text here, because the CLI owns all wording.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ErrorKind {
    VersionMismatch,
}

pub(crate) async fn write_request(
    stream: &mut (impl AsyncWrite + Unpin),
    request: Request,
) -> Result<(), Error> {
    let message = RequestMessage {
        version: VERSION,
        request,
    };
    line::write(stream, &message).await
}

pub(crate) async fn read_request(stream: &mut (impl AsyncRead + Unpin)) -> Result<Incoming, Error> {
    let line = line::read(stream).await?;

    // The version is checked before the request is understood: a newer CLI may
    // send one this server has never heard of, and the right answer to that is
    // "wrong version".
    let head: RequestHead = serde_json::from_slice(&line)?;
    if head.request == "stop" {
        Ok(Incoming::Request(Request::Stop))
    } else if head.version == VERSION {
        Ok(Incoming::Request(serde_json::from_slice(&line)?))
    } else {
        Ok(Incoming::OtherVersion(head.version))
    }
}

pub(crate) async fn write_reply(
    stream: &mut (impl AsyncWrite + Unpin),
    answer: Answer,
) -> Result<(), Error> {
    let message = Reply {
        version: VERSION.to_owned(),
        answer,
    };
    line::write(stream, &message).await
}

pub(crate) async fn read_reply(stream: &mut (impl AsyncRead + Unpin)) -> Result<Reply, Error> {
    Ok(serde_json::from_slice(&line::read(stream).await?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// If this fails, the change breaks `stop` or `status` between a CLI and a
    /// server of different versions. Change the code, not the test.
    #[tokio::test]
    async fn what_every_release_must_understand_never_changes() {
        let mut request = Vec::new();
        write_request(&mut request, Request::Stop).await.unwrap();
        assert_eq!(
            String::from_utf8(request).unwrap(),
            format!("{{\"version\":\"{VERSION}\",\"request\":\"stop\"}}\n")
        );

        let mut refusal = Vec::new();
        let answer = Answer::Error {
            kind: ErrorKind::VersionMismatch,
        };
        write_reply(&mut refusal, answer).await.unwrap();
        assert_eq!(
            String::from_utf8(refusal).unwrap(),
            format!("{{\"version\":\"{VERSION}\",\"error\":{{\"kind\":\"version_mismatch\"}}}}\n")
        );
    }
}
