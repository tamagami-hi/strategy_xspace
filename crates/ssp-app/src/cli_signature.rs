use crate::cli::{DecodeArgs, UsageError, once, parse_decode, value_of};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignatureArgs {
    pub days: DecodeArgs,
    pub admin: PathBuf,
}

pub(crate) fn parse_signature(
    mut args: impl Iterator<Item = String>,
) -> Result<SignatureArgs, UsageError> {
    let mut admin = None;
    let mut rest = Vec::new();
    while let Some(flag) = args.next() {
        if flag == "--admin" {
            once(
                &mut admin,
                PathBuf::from(value_of(&mut args, "--admin")?),
                "--admin",
            )?;
        } else {
            rest.push(flag);
        }
    }
    let days = parse_decode(rest.into_iter(), "signature")?;
    let admin = admin.ok_or(UsageError::MissingSignatureAdmin)?;
    Ok(SignatureArgs { days, admin })
}

#[cfg(test)]
#[path = "../../../tests/unit/app/cli_signature.rs"]
mod tests;
