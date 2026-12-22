//! どの crate も使ってよい、共通の型だけを置く。

mod message;

pub use message::{Arg, Message};
