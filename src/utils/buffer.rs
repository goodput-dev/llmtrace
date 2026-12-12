//! Buffering utilities for agent mode

use std::collections::VecDeque;
use std::sync::Arc;
use tokio::sync::Mutex;

/// A thread-safe buffer for messages
pub struct Buffer<T> {
    inner: Arc<Mutex<VecDeque<T>>>,
    capacity: usize,
}

impl<T> Buffer<T> {
    /// Create a new buffer with the given capacity
    pub fn new(capacity: usize) -> Self {
        Self {
            inner: Arc::new(Mutex::new(VecDeque::with_capacity(capacity))),
            capacity,
        }
    }

    /// Push an item to the buffer
    /// Returns the dropped item if buffer is full
    pub async fn push(&self, item: T) -> Option<T> {
        let mut buffer = self.inner.lock().await;

        let dropped = if buffer.len() >= self.capacity {
            buffer.pop_front()
        } else {
            None
        };

        buffer.push_back(item);
        dropped
    }

    /// Pop an item from the buffer
    pub async fn pop(&self) -> Option<T> {
        let mut buffer = self.inner.lock().await;
        buffer.pop_front()
    }

    /// Drain up to `count` items from the buffer
    pub async fn drain(&self, count: usize) -> Vec<T> {
        let mut buffer = self.inner.lock().await;
        let take = count.min(buffer.len());
        buffer.drain(..take).collect()
    }

    /// Get the current size of the buffer
    pub async fn len(&self) -> usize {
        let buffer = self.inner.lock().await;
        buffer.len()
    }

    /// Check if the buffer is empty
    pub async fn is_empty(&self) -> bool {
        let buffer = self.inner.lock().await;
        buffer.is_empty()
    }

    /// Clear the buffer
    pub async fn clear(&self) {
        let mut buffer = self.inner.lock().await;
        buffer.clear();
    }
}

impl<T> Clone for Buffer<T> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
            capacity: self.capacity,
        }
    }
}
