//! The background side of wtctl: the socket listener, and the jobs that run
//! with nobody present.
//!
//! The server removes and suspends. It never creates a worktree or a
//! resource, never starts a container, and never copies data. This module
//! never uses `cli`: what the two share lives in `orchestrator` and
//! `protocol`.
