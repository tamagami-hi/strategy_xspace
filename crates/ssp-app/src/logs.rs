use tracing_subscriber::EnvFilter;

const USUAL: &str = "info";
const THE_LINES_LIBRARY: &str = "tungstenite";
const SHUT: [&str; 2] = ["tungstenite=off", "tokio_tungstenite=off"];

fn directives(asked: Option<&str>) -> String {
    let asked = asked.filter(|asked| !asked.trim().is_empty());
    let open = asked.unwrap_or(USUAL).split(',');
    let open = open.filter(|directive| !directive.contains(THE_LINES_LIBRARY));
    open.chain(SHUT).collect::<Vec<_>>().join(",")
}

pub fn filter(asked: Option<&str>) -> EnvFilter {
    EnvFilter::new(directives(asked))
}

#[cfg(test)]
#[path = "../../../tests/unit/app/logs.rs"]
mod tests;
