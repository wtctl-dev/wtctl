/// The kind of a failure, as callers see it.
///
/// The text and the exit status of a code are a public contract: scripts and
/// agents act on them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    /// wtctl cannot accept the command line.
    Usage,
}

impl ErrorCode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Usage => "usage",
        }
    }

    /// 2 is only for a command line wtctl cannot accept. Every other failure
    /// is 1, and its code tells the caller which one it is.
    #[must_use]
    pub const fn exit_status(self) -> u8 {
        match self {
            Self::Usage => 2,
        }
    }
}
