use std::io;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};
use signal_hook::flag;
use signal_hook::low_level::emulate_default_handler;
use tokio::signal::unix::{Signal, SignalKind, signal};
use tokio::time::{sleep, timeout};

/// The interrupt and terminate signals. From the moment this exists, they no
/// longer end the process by themselves.
#[derive(Debug)]
pub struct StopSignals {
    interrupt: Signal,
    terminate: Signal,
}

impl StopSignals {
    pub fn new() -> io::Result<Self> {
        Ok(Self {
            interrupt: signal(SignalKind::interrupt())?,
            terminate: signal(SignalKind::terminate())?,
        })
    }

    /// Waits for either signal, and returns its name.
    pub async fn received(&mut self) -> &'static str {
        tokio::select! {
            _ = self.interrupt.recv() => "interrupt",
            _ = self.terminate.recv() => "terminate",
        }
    }
}

/// The signals that end a program which somebody uses in a terminal. From the moment
/// this exists, none of them ends the process by itself, also not after this is gone.
#[derive(Debug)]
pub(crate) struct EndSignals {
    stop: StopSignals,
    hang_up: Signal,
    quit: Signal,
}

/// A signal that this process has caught, and that has yet to end it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Caught(i32);

impl EndSignals {
    pub(crate) fn new() -> io::Result<Self> {
        Ok(Self {
            stop: StopSignals::new()?,
            hang_up: signal(SignalKind::hangup())?,
            quit: signal(SignalKind::quit())?,
        })
    }

    /// Becomes true as soon as one of them arrives, which can be long before `received`
    /// returns it.
    pub(crate) fn arrival() -> io::Result<Arc<AtomicBool>> {
        let has_arrived = Arc::default();
        for signal in [SIGTERM, SIGHUP, SIGINT, SIGQUIT] {
            flag::register(signal, Arc::clone(&has_arrived))?;
        }
        Ok(has_arrived)
    }

    pub(crate) async fn received(&mut self) -> Caught {
        tokio::select! {
            // What draws a list on the terminal adds an interrupt to every other signal.
            biased;

            _ = self.stop.terminate.recv() => Caught(SIGTERM),
            _ = self.hang_up.recv() => Caught(SIGHUP),
            _ = self.stop.interrupt.recv() => Caught(SIGINT),
            // By itself, it would also write the memory of the process to disk.
            _ = self.quit.recv() => Caught(SIGINT),
        }
    }

    /// Waits for this time, and returns the signal to end with. The interrupt that is added
    /// to another signal can be the `first` to arrive, and then the other one counts.
    pub(crate) async fn last_within(&mut self, time: Duration, first: Caught) -> Caught {
        sleep(time).await;
        match timeout(Duration::ZERO, self.received()).await {
            Ok(other) if first.0 == SIGINT => other,
            _ => first,
        }
    }
}

impl Caught {
    /// Ends this process as the signal would have done.
    pub(crate) fn end_process(self) {
        // It fails only for a signal that does not exist.
        let _ = emulate_default_handler(self.0);
    }
}
