use std::fs;
use std::path::Path;

use goblin::Object;

use crate::error::{Result, SochaError};

/// Checks that the given ELF binary dynamically links against the standard
/// x86_64 GNU loader, i.e. that a `gnu-dynamic` build linked correctly.
pub fn check_dyn_link(bin_path: &Path) -> Result<bool> {
    if !bin_path.exists() {
        return Err(SochaError::BinaryNotFound(bin_path.to_path_buf()));
    }

    let bytes = fs::read(bin_path)?;
    match Object::parse(&bytes).map_err(|goblin_error| {
        SochaError::DynLinkVerificationFaild(format!("goblin faild to parse: {:?}", goblin_error))
    })? {
        Object::Elf(elf) => {
            let dyn_link_path = elf.interpreter;
            println!(
                "The binary links to: {}. expected: /lib64/ld-linux-x86-64.so.2",
                dyn_link_path.unwrap_or("")
            );
            Ok(Some("/lib64/ld-linux-x86-64.so.2") == dyn_link_path)
        }
        Object::Unknown(magic) => Err(SochaError::DynLinkVerificationFaild(format!(
            "unknown magic: {}",
            magic
        ))),
        _ => Err(SochaError::DynLinkVerificationFaild(
            "Unsuported Object!".to_owned(),
        )),
    }
}
