use criterion::{Criterion, criterion_group, criterion_main};
use mcp_server::ui::xml_parser::parse_ui_hierarchy;
use std::hint::black_box;

const HIERARCHY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<hierarchy rotation="0">
  <node index="0" text="Android UI MCP Server" resource-id="com.example:id/title" class="android.widget.TextView" package="com.example" content-desc="" checkable="false" checked="false" clickable="false" enabled="true" focusable="false" focused="false" scrollable="false" long-clickable="false" password="false" selected="false" bounds="[0,0][1080,120]" />
  <node index="1" text="Connect" resource-id="com.example:id/connect" class="android.widget.Button" package="com.example" content-desc="Connect device" checkable="false" checked="false" clickable="true" enabled="true" focusable="true" focused="false" scrollable="false" long-clickable="false" password="false" selected="false" bounds="[20,140][320,220]" />
</hierarchy>"#;

fn parse_hierarchy() {
    black_box(parse_ui_hierarchy(black_box(HIERARCHY)).expect("benchmark hierarchy must parse"));
}

fn benchmarks(c: &mut Criterion) {
    c.bench_function("ui_xml_parser/parse_hierarchy", |b| b.iter(parse_hierarchy));
}

criterion_group!(benches, benchmarks);
criterion_main!(benches);
