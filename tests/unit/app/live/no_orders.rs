use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const NO_ADDRESS: [&str; 6] = [
    "/orders",
    "/gtt",
    "/portfolio",
    "/positions",
    "/session",
    "order_id",
];

fn sources(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    paths
        .flat_map(|path| match path.is_dir() {
            true => sources(&path),
            false => vec![path],
        })
        .collect()
}

#[test]
fn the_live_prices_name_no_address_that_takes_an_order() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let live = [
        crates.join("ssp-app/src/live"),
        crates.join("ssp-core/src/live"),
    ];
    let mut files: Vec<PathBuf> = live.iter().flat_map(|folder| sources(folder)).collect();
    assert!(files.len() > 20, "{files:?}");
    files.extend([
        crates.join("ssp-app/src/live.rs"),
        crates.join("ssp-app/src/http/live.rs"),
    ]);
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap().to_lowercase();
        for address in NO_ADDRESS {
            assert!(
                !text.contains(address),
                "{} names {address}",
                file.display()
            );
        }
    }
}

#[test]
fn the_brokers_two_addresses_are_the_ticker_and_the_public_lists() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let all = ["ssp-app/src", "ssp-core/src", "ssp-feed/src"].map(|path| crates.join(path));
    let files = all.iter().flat_map(|folder| sources(folder));
    let texts = files.filter_map(|file| std::fs::read_to_string(file).ok());
    let named: BTreeSet<String> = texts
        .flat_map(|text| {
            let quoted = text.split('"').map(str::to_string).collect::<Vec<_>>();
            quoted
                .into_iter()
                .filter(|part| part.contains("kite.trade"))
        })
        .collect();
    let expected = ["https://api.kite.trade/instruments", "wss://ws.kite.trade"];
    assert_eq!(named, expected.map(str::to_string).into());
}
