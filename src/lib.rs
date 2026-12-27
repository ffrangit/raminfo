pub mod cli;
pub mod dmi;
pub mod dmi_constants;
pub mod errors;
pub mod meminfo;
pub mod output;

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod support;
