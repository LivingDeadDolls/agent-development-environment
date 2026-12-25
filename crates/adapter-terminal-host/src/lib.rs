//! シェルを、アプリとは別のプロセス（端末ホスト）で動かす。

mod client;
mod host;
mod kept;
mod launch;
mod wire;

pub use client::{Client, Found, HostError};
pub use host::serve;
pub use launch::Launcher;

use std::sync::{Mutex, MutexGuard};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests;
