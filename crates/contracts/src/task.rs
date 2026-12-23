//! Work that takes time and can be stopped.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// What an async method of a trait returns. Write the body as
/// `Box::pin(async move { ... })`.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Asks running work to stop. Every copy shares one flag.
///
/// Work checks it between steps and answers `Problem::Cancelled`. A step that
/// changes something is never dropped halfway: whoever cancels sets the flag
/// and waits for the answer, which can still be a success.
#[derive(Debug, Clone, Default)]
pub struct Cancellation(Arc<AtomicBool>);

impl Cancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}
