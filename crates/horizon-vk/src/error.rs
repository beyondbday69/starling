//! Thread-local error scopes and uncaptured error callbacks for Vulkan operations.

use std::fmt;
use std::sync::Arc;

use parking_lot::Mutex;

/// Category of errors captured by [`ErrorScopeGuard`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErrorFilter {
    Validation,
    OutOfMemory,
    Internal,
}

/// GPU / Vulkan / shader compiler error returned by an error scope or uncaptured callback.
#[derive(Clone, Debug)]
pub enum Error {
    Validation { source: String, description: String },
    OutOfMemory { source: String },
    Internal { source: String, description: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation { description, .. } => write!(f, "Validation error: {description}"),
            Self::OutOfMemory { source } => write!(f, "Out of memory: {source}"),
            Self::Internal { description, .. } => write!(f, "Internal error: {description}"),
        }
    }
}

impl std::error::Error for Error {}

/// Future-like handle returned by [`ErrorScopeGuard::pop`] matching `pollster::block_on(guard.pop())`.
pub struct ErrorScopePop(Option<Error>);

impl std::future::Future for ErrorScopePop {
    type Output = Option<Error>;

    fn poll(
        mut self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        std::task::Poll::Ready(self.0.take())
    }
}

/// Active error scope pushed onto a [`crate::Device`].
pub struct ErrorScopeGuard {
    state: Arc<Mutex<ErrorState>>,
    scope_id: u64,
}

impl ErrorScopeGuard {
    /// Pops this error scope and returns the first matching error, if any.
    pub fn pop(self) -> ErrorScopePop {
        let mut guard = self.state.lock();
        if let Some(pos) = guard.scopes.iter().rposition(|s| s.id == self.scope_id) {
            let scope = guard.scopes.remove(pos);
            return ErrorScopePop(scope.captured);
        }
        ErrorScopePop(None)
    }
}

struct Scope {
    id: u64,
    filter: ErrorFilter,
    captured: Option<Error>,
}

pub(crate) type UncapturedHandler = Arc<dyn Fn(Error) + Send + Sync>;

pub(crate) struct ErrorState {
    next_id: u64,
    scopes: Vec<Scope>,
    uncaptured: Option<UncapturedHandler>,
}

impl Default for ErrorState {
    fn default() -> Self {
        Self {
            next_id: 1,
            scopes: Vec::new(),
            uncaptured: None,
        }
    }
}

impl ErrorState {
    pub(crate) fn push(state: &Arc<Mutex<Self>>, filter: ErrorFilter) -> ErrorScopeGuard {
        let mut guard = state.lock();
        let id = guard.next_id;
        guard.next_id += 1;
        guard.scopes.push(Scope {
            id,
            filter,
            captured: None,
        });
        ErrorScopeGuard {
            state: state.clone(),
            scope_id: id,
        }
    }

    pub(crate) fn set_uncaptured(state: &Arc<Mutex<Self>>, cb: UncapturedHandler) {
        state.lock().uncaptured = Some(cb);
    }

    pub(crate) fn record(state: &Arc<Mutex<Self>>, error: Error) {
        let filter = match &error {
            Error::Validation { .. } => ErrorFilter::Validation,
            Error::OutOfMemory { .. } => ErrorFilter::OutOfMemory,
            Error::Internal { .. } => ErrorFilter::Internal,
        };
        let mut guard = state.lock();
        for scope in guard.scopes.iter_mut().rev() {
            if scope.filter == filter {
                if scope.captured.is_none() {
                    scope.captured = Some(error);
                }
                return;
            }
        }
        let handler = guard.uncaptured.clone();
        drop(guard);
        if let Some(handler) = handler {
            handler(error);
        } else {
            log::error!("horizon-vk uncaptured error: {error}");
        }
    }
}
