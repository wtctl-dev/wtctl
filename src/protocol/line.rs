use std::io;
use std::time::Duration;

use serde::Serialize;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::time::timeout;

const TIME_LIMIT: Duration = Duration::from_secs(5);

/// Why a message could not be sent or read.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    #[error("nothing was received within {} seconds", TIME_LIMIT.as_secs())]
    TimedOut,
    #[error("the connection was closed before a whole message arrived")]
    Closed,
    #[error("the message is larger than {0} bytes")]
    TooLarge(u64),
    #[error("the message cannot be read: {0}")]
    Unreadable(#[from] serde_json::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Reads the one line that a side of a connection sends, of at most `limit` bytes.
pub(super) async fn read(
    stream: &mut (impl AsyncRead + Unpin),
    limit: u64,
) -> Result<Vec<u8>, Error> {
    let mut line = Vec::new();
    let mut reader = BufReader::new(stream.take(limit));
    timeout(TIME_LIMIT, reader.read_until(b'\n', &mut line))
        .await
        .map_err(|_| Error::TimedOut)??;

    if line.ends_with(b"\n") {
        Ok(line)
    } else if line.len() as u64 == limit {
        Err(Error::TooLarge(limit))
    } else {
        Err(Error::Closed)
    }
}

/// Sends `message` on one line. Compact JSON never holds a raw newline, so the
/// newline marks its end.
pub(super) async fn write(
    stream: &mut (impl AsyncWrite + Unpin),
    message: &impl Serialize,
) -> Result<(), Error> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    timeout(TIME_LIMIT, stream.write_all(&line))
        .await
        .map_err(|_| Error::TimedOut)??;
    Ok(())
}
