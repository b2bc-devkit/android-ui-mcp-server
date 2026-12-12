#![allow(
    missing_docs,
    reason = "docs come from gungraun macro expansion, not real items"
)]
#![allow(
    clippy::significant_drop_tightening,
    reason = "gungraun generates the benchmark lock scope; its lifetime is macro-controlled"
)]

use gungraun::{library_benchmark, library_benchmark_group, main};
use mcp_server::ui::xml_parser::parse_ui_hierarchy;

const HIERARCHY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<hierarchy rotation="0">
  <node index="0" text="Android UI MCP Server" resource-id="com.example:id/title" class="android.widget.TextView" package="com.example" content-desc="" clickable="false" bounds="[0,0][1080,120]" />
  <node index="1" text="Connect" resource-id="com.example:id/connect" class="android.widget.Button" package="com.example" content-desc="Connect device" clickable="true" bounds="[20,140][320,220]" />
</hierarchy>"#;

#[library_benchmark]
fn parse_hierarchy() {
    parse_ui_hierarchy(HIERARCHY).expect("benchmark hierarchy must parse");
}

library_benchmark_group!(name = xml_parser; benchmarks = parse_hierarchy);
main!(library_benchmark_groups = xml_parser);
