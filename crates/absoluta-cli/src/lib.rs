//! Experimental host library target. The default binary has no script
//! file execution route. Experimental local CLI is not a stable API or sandbox.
#![forbid(unsafe_code)]

#[cfg(any(windows, unix))]
pub mod module_adapter;

#[cfg(all(feature = "experimental-files", any(windows, unix)))]
pub mod file_adapter;

#[cfg(all(feature = "experimental-files", any(windows, unix)))]
pub mod ai_transport;
