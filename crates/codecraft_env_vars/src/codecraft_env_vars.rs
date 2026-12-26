pub use env_var::{EnvVar, bool_env_var, env_var};
use std::sync::LazyLock;

/// Whether CodeCraft is running in stateless mode.
/// When true, CodeCraft will use in-memory databases instead of persistent storage.
pub static CODECRAFT_STATELESS: LazyLock<bool> = bool_env_var!("CODECRAFT_STATELESS");
