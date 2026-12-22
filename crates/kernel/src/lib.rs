//! どの crate も使ってよい、共通の型だけを置く。

mod id;
mod message;

pub use id::TaskId;
pub use message::{Arg, Message};
