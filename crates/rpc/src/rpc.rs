#[cfg(feature = "gpui")]
mod proto_client;

pub use proto;
pub use proto::{Receipt, TypedEnvelope, error::*};
#[cfg(feature = "gpui")]
pub use proto_client::*;
