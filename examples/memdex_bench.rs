//! Warm memory-index latency, excluding ingestion and model calls.
//! Run with `cargo run --release --example memdex_bench`.
use mosaic_lang::memdex::{Item, Store};
use std::{hint::black_box, time::Instant};

fn main() {
    let dir = std::env::temp_dir().join(format!("mosaic-index-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let store = Store::open(&dir);
    for size in [1_000usize, 10_000, 100_000] {
        let items = (store.len()..size)
            .map(|i| Item {
                at: 1_790_000_000 + u64::try_from(i).unwrap(),
                kind: "user".into(),
                reference: format!("#{i}"),
                text: format!("Message {i} about a project and its repeated edits 🦀."),
            })
            .collect();
        store.ingest(None, items).unwrap();
        let mut samples = [std::time::Duration::ZERO; 11];
        for sample in &mut samples {
            let start = Instant::now();
            let (count, rendered) = store.render_matching(2048, |entry| {
                entry
                    .reference
                    .strip_prefix('#')
                    .and_then(|s| s.parse::<usize>().ok())
                    .is_some_and(|i| i < size - 25)
            });
            black_box(&rendered);
            *sample = start.elapsed();
            assert_eq!(count, size - 25);
            assert!(rendered.len() <= 2048);
            assert!(rendered.contains(&format!("Message {} ", size - 26)));
        }
        samples.sort_unstable();
        println!("{size} entries, median {:?}", samples[5]);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
