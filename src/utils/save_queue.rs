use std::future::Future;

use dioxus::core::{current_scope_id, Runtime, ScopeId};
use dioxus::prelude::*;

/// Saves one value at a time, newest wins: while a save runs, later values wait and only the
/// last of them is sent next. For "replace the whole thing" saves (a filter, a sort), where two
/// requests in flight could land out of order and bring back an older version.
///
/// The save loop runs in the scope that created the queue, not in the component whose event
/// triggered the save: a plain `spawn` from, say, a filter row's delete button is cancelled as
/// soon as that row unmounts, which dropped the very save that removed it.
pub struct SaveQueue<T: 'static> {
    pending: Signal<Option<T>>,
    busy: Signal<bool>,
    owner: ScopeId,
}

impl<T: 'static> Clone for SaveQueue<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: 'static> Copy for SaveQueue<T> {}

pub fn use_save_queue<T: 'static>() -> SaveQueue<T> {
    SaveQueue { pending: use_signal(|| None), busy: use_signal(|| false), owner: current_scope_id() }
}

impl<T: 'static> SaveQueue<T> {
    pub fn save<F, Fut>(mut self, value: T, send: F)
    where
        F: Fn(T) -> Fut + 'static,
        Fut: Future<Output = ()> + 'static,
    {
        self.pending.set(Some(value));
        if *self.busy.peek() {
            return; // the running loop picks it up
        }
        self.busy.set(true);
        Runtime::current().spawn(self.owner, async move {
            loop {
                let next = self.pending.write().take();
                match next {
                    Some(v) => send(v).await,
                    None => break,
                }
            }
            self.busy.set(false);
        });
    }
}
