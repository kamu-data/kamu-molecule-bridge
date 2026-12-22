use std::error::Error;

use vergen_gitcl::{Build, Cargo, Emitter, Gitcl, Rustc};

fn main() -> Result<(), Box<dyn Error>> {
    // Preparing the build information
    Emitter::default()
        .fail_on_error()
        .add_instructions(&Build::all_build())?
        .add_instructions(&Gitcl::all_git())?
        .add_instructions(&Rustc::all_rustc())?
        .add_instructions(&Cargo::all_cargo())?
        .emit()?;

    Ok(())
}
