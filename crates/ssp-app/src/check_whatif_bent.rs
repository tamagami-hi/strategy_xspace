use crate::check_whatif_exam::chosen;
use crate::cli_whatif::BentArgs;
use ssp_core::whatif::bends_read::Bends;
use ssp_core::whatif::form::Form;
use std::path::Path;

pub(crate) struct Bent {
    pub(crate) bends: Bends,
    pub(crate) form: Form,
    pub(crate) rule_sha256: String,
}

pub(crate) fn bent_rule(args: &BentArgs) -> Result<Bent, String> {
    let named = |path: &Path, error: String| format!("{}: {error}", path.display());
    let bytes = std::fs::read(&args.bends);
    let bytes = bytes.map_err(|error| named(&args.bends, error.to_string()))?;
    let bends = Bends::parse(&bytes).map_err(|error| named(&args.bends, error))?;
    let chosen = chosen(&args.rule)?;
    match chosen.rule.bends_sha256 {
        Some(_) => Err(named(
            &args.rule,
            "it bends already; the form is taken from the rule that does not".to_string(),
        )),
        None => Ok(Bent {
            bends,
            form: chosen.rule.form,
            rule_sha256: chosen.sha256,
        }),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif_bent.rs"]
mod tests;
