//! Criterion micro-benchmarks for the UI hierarchy XML parser.

use criterion::{Criterion, criterion_group, criterion_main};
use mcp_server::ui::xml_parser::{find_by_text, find_by_xpath, parse_ui_hierarchy};
use std::fmt::Write as _;
use std::hint::black_box;

const HIERARCHY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<hierarchy rotation="0">
  <node index="0" text="Android UI MCP Server" resource-id="com.example:id/title" class="android.widget.TextView" package="com.example" content-desc="" checkable="false" checked="false" clickable="false" enabled="true" focusable="false" focused="false" scrollable="false" long-clickable="false" password="false" selected="false" bounds="[0,0][1080,120]" />
  <node index="1" text="Connect" resource-id="com.example:id/connect" class="android.widget.Button" package="com.example" content-desc="Connect device" checkable="false" checked="false" clickable="true" enabled="true" focusable="true" focused="false" scrollable="false" long-clickable="false" password="false" selected="false" bounds="[20,140][320,220]" />
</hierarchy>"#;

const CLASSES: [&str; 5] = [
    "android.widget.TextView",
    "android.widget.Button",
    "android.widget.ImageView",
    "android.widget.LinearLayout",
    "androidx.recyclerview.widget.RecyclerView",
];

/// A ~250-node hierarchy shaped like a real `uiautomator dump` of a list screen.
fn realistic_hierarchy() -> String {
    let mut xml = String::from(
        "<?xml version='1.0' encoding='UTF-8' standalone='yes' ?><hierarchy rotation=\"0\">",
    );
    let mut index = 0usize;
    for section in 0..10 {
        let _ = write!(
            xml,
            r#"<node index="{section}" text="" resource-id="com.example:id/section_{section}" class="android.widget.FrameLayout" package="com.example" content-desc="" checkable="false" checked="false" clickable="false" enabled="true" focusable="false" focused="false" scrollable="false" long-clickable="false" password="false" selected="false" bounds="[0,{}][1080,{}]">"#,
            section * 200,
            section * 200 + 200
        );
        for row in 0..24 {
            let class = CLASSES[index % CLASSES.len()];
            let clickable = index.is_multiple_of(3);
            let _ = write!(
                xml,
                r#"<node index="{row}" text="Item {index} &amp; details" resource-id="com.example:id/row_{index}" class="{class}" package="com.example" content-desc="Row {index}" checkable="false" checked="false" clickable="{clickable}" enabled="true" focusable="{clickable}" focused="false" scrollable="false" long-clickable="false" password="false" selected="false" bounds="[ {} , {} ][ {} , {} ]" />"#,
                row * 10,
                section * 200 + row,
                row * 10 + 400,
                section * 200 + row + 8
            );
            index += 1;
        }
        xml.push_str("</node>");
    }
    xml.push_str("</hierarchy>");
    xml
}

fn benchmarks(c: &mut Criterion) {
    c.bench_function("ui_xml_parser/parse_hierarchy", |b| {
        b.iter(|| {
            black_box(
                parse_ui_hierarchy(black_box(HIERARCHY)).expect("benchmark hierarchy must parse"),
            )
        });
    });

    let large = realistic_hierarchy();
    c.bench_function("ui_xml_parser/parse_realistic_250", |b| {
        b.iter(|| black_box(parse_ui_hierarchy(black_box(&large)).expect("must parse")));
    });

    let tree = parse_ui_hierarchy(&large).expect("must parse");
    c.bench_function("ui_xml_parser/xpath_realistic_250", |b| {
        b.iter(|| {
            black_box(find_by_xpath(
                black_box(&tree),
                "//Button[contains(@text,'Item 1')]",
            ))
        });
    });
    c.bench_function("ui_xml_parser/text_realistic_250", |b| {
        b.iter(|| black_box(find_by_text(black_box(&tree), "Item 239")));
    });
    c.bench_function("ui_xml_parser/serialize_realistic_250", |b| {
        b.iter(|| black_box(serde_json::to_string(black_box(&tree)).expect("serialize")));
    });
}

criterion_group!(benches, benchmarks);
criterion_main!(benches);
