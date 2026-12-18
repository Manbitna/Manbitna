//! The demo build's own log sink (feature 032 FR-009): the latest entries in memory, plus the
//! platform console that every deployment already has. It reaches no service outside Cloudflare, as
//! the demo mailbox reaches no mail provider. `crates/app/tests/demo_logs.rs` keeps it that way.

use std::sync::Arc;

use crate::obs::{Level, LogSink, MemorySink};

/// How many lines the demo keeps for itself.
pub const RING: usize = 200;

pub struct DemoLog {
    ring: MemorySink,
    console: Arc<dyn LogSink>,
}

impl DemoLog {
    pub fn new(console: Arc<dyn LogSink>) -> DemoLog {
        DemoLog {
            ring: MemorySink::ring(RING),
            console,
        }
    }

    pub fn lines(&self) -> Vec<String> {
        self.ring.lines()
    }
}

impl LogSink for DemoLog {
    fn write(&self, level: Level, line: &str) {
        self.ring.write(level, line);
        self.console.write(level, line);
    }
}
