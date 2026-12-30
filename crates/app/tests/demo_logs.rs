//! A demo build keeps its own log (feature 032 FR-016, SC-007): the Worker's demo `logger()` writes to the
//! demo log, not only to Workers Logs, and nothing in a demo build wires a Sentry key. A source scan in
//! the style of `demo_mailbox.rs`, plus a behaviour check of `DemoLog`.
#![cfg(feature = "demo")]

use std::sync::Arc;

use app::demo::log::DemoLog;
use app::obs::{Entry, Environment, ErrorClass, Level, LogSink, Logger, MemorySink};

#[test]
fn the_demo_logger_is_built_on_the_demo_log() {
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../worker/src/runtime.rs"
    ))
    .unwrap();
    let demo = source
        .split("#[cfg(feature = \"demo\")]\npub fn logger")
        .nth(1)
        .expect("a demo logger");
    let body = demo.split("\n}\n").next().unwrap();
    assert!(body.contains("DemoLog"), "the demo logger must use DemoLog");
}

#[test]
fn a_line_logged_in_a_demo_reaches_its_ring_and_the_console_sink() {
    let console = MemorySink::new();
    let demo = Arc::new(DemoLog::new(Arc::new(console.clone())));
    let log = Logger::new(
        demo.clone() as Arc<dyn LogSink>,
        Level::Info,
        Environment::Demo,
        "abc1234",
    );
    log.emit(&Entry::error(ErrorClass::Internal).what("probe"));
    assert_eq!(console.lines().len(), 1);
    assert_eq!(demo.lines().len(), 1);
}

#[test]
fn the_demo_metrics_exporter_is_always_noop() {
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../worker/src/runtime.rs"
    ))
    .unwrap();
    let demo = source
        .split("#[cfg(feature = \"demo\")]\npub fn metrics_exporter")
        .nth(1)
        .expect("a demo metrics_exporter");
    let body = demo.split("\n}\n").next().unwrap();
    assert!(body.contains("NoopMetricsExporter"), "demo metrics exporter must be Noop");
    assert!(!body.contains("OtlpHttpMetricsExporter"));
    assert!(!body.contains("GRAFANA_OTLP"));
}
