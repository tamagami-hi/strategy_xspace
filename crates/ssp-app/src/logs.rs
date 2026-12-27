use tracing_subscriber::EnvFilter;

const USUAL: &str = "info";
const NOT_FOR_THE_ASKING: [&str; 5] = ["tungstenite", "reqwest", "hyper", "h2", "rustls"];
const HELD: [&str; 6] = [
    "tungstenite=off",
    "tokio_tungstenite=off",
    "reqwest=info",
    "hyper=info",
    "h2=info",
    "rustls=info",
];

fn directives(asked: Option<&str>) -> String {
    let asked = asked.filter(|asked| !asked.trim().is_empty());
    let open = asked.unwrap_or(USUAL).split(',');
    let open = open.filter(|directive| {
        let mut named = NOT_FOR_THE_ASKING.iter();
        !named.any(|library| directive.contains(library))
    });
    open.chain(HELD).collect::<Vec<_>>().join(",")
}

pub fn filter(asked: Option<&str>) -> EnvFilter {
    EnvFilter::new(directives(asked))
}

#[cfg(test)]
#[path = "../../../tests/unit/app/logs.rs"]
mod tests;
