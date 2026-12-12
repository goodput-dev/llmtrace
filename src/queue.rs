//! Queueing system for LLMTrace

use crate::error::Error;
use crate::models::{Observation, Score, Session, Trace};
use crate::storage::Database;
use crate::storage::Db;
use std::sync::Arc;
use tokio::sync::{mpsc, Mutex};
use tokio::task::JoinHandle;
use tokio::time::{interval, Duration};
use tracing::{error, warn};

/// Default queue capacity (bounded channel)
const DEFAULT_QUEUE_CAPACITY: usize = 10_000;

/// Queue item types
#[derive(Debug)]
pub enum QueueItem {
    Trace(Trace),
    Observation(Observation),
    Score(Score),
    Session(Session),
}

/// Queueing system for batching database writes
pub struct Queue {
    /// Database instance
    db: Arc<Db>,
    /// Channel sender for queue items (Option to allow taking ownership on close)
    sender: Mutex<Option<mpsc::Sender<QueueItem>>>,
    /// Channel receiver for queue items
    receiver: Arc<Mutex<Option<mpsc::Receiver<QueueItem>>>>,
    /// Batch size
    batch_size: usize,
    /// Flush interval
    flush_interval: Duration,
    /// Channel sender for flush signals
    flush_sender: mpsc::UnboundedSender<()>,
    /// Channel receiver for flush signals
    flush_receiver: Arc<Mutex<mpsc::UnboundedReceiver<()>>>,
    /// Processor task handle (for graceful shutdown)
    processor_handle: Mutex<Option<JoinHandle<()>>>,
    /// Queue capacity
    capacity: usize,
}

impl Queue {
    /// Create a new queue with default capacity
    pub fn new(db: Arc<Db>, batch_size: usize, flush_interval: Duration) -> Self {
        Self::with_capacity(db, batch_size, flush_interval, DEFAULT_QUEUE_CAPACITY)
    }

    /// Create a new queue with specified capacity
    pub fn with_capacity(
        db: Arc<Db>,
        batch_size: usize,
        flush_interval: Duration,
        capacity: usize,
    ) -> Self {
        // Use bounded channel to prevent unbounded memory growth under backpressure
        let (sender, receiver) = mpsc::channel(capacity);
        let (flush_sender, flush_receiver) = mpsc::unbounded_channel();

        Self {
            db,
            sender: Mutex::new(Some(sender)),
            receiver: Arc::new(Mutex::new(Some(receiver))),
            batch_size,
            flush_interval,
            flush_sender,
            flush_receiver: Arc::new(Mutex::new(flush_receiver)),
            processor_handle: Mutex::new(None),
            capacity,
        }
    }

    /// Start the queue processor
    pub async fn start(&self) {
        let receiver = Arc::clone(&self.receiver);
        let flush_receiver = Arc::clone(&self.flush_receiver);
        let db = Arc::clone(&self.db);
        let batch_size = self.batch_size;
        let flush_interval = self.flush_interval;

        let handle = tokio::spawn(async move {
            let mut interval = interval(flush_interval);
            let mut batch = Vec::new();

            // Take receiver out of the Option
            let mut receiver_guard = receiver.lock().await;
            let mut receiver = match receiver_guard.take() {
                Some(r) => r,
                None => {
                    warn!("Queue processor started but receiver already taken");
                    return;
                }
            };
            drop(receiver_guard); // Release lock early

            let mut flush_receiver = flush_receiver.lock().await;
            loop {
                tokio::select! {
                    // Receive items from the channel
                    result = receiver.recv() => {
                        match result {
                            Some(item) => {
                                batch.push(item);

                                // If we've reached the batch size, process the batch
                                if batch.len() >= batch_size {
                                    if let Err(e) = Self::process_batch(&db, &mut batch).await {
                                        error!("Error processing batch: {}", e);
                                    }
                                }
                            }
                            None => {
                                // Channel is closed, process any remaining items
                                if !batch.is_empty() {
                                    if let Err(e) = Self::process_batch(&db, &mut batch).await {
                                        error!("Error processing final batch: {}", e);
                                    }
                                }
                                break;
                            }
                        }
                    }
                    // Flush the batch on interval
                    _ = interval.tick() => {
                        if !batch.is_empty() {
                            if let Err(e) = Self::process_batch(&db, &mut batch).await {
                                error!("Error processing timed batch: {}", e);
                            }
                        }
                    }
                    // Flush the batch on signal
                    _ = flush_receiver.recv() => {
                        if !batch.is_empty() {
                            if let Err(e) = Self::process_batch(&db, &mut batch).await {
                                error!("Error processing signaled batch: {}", e);
                            }
                        }
                    }
                }
            }
        });

        // Store the handle for graceful shutdown
        *self.processor_handle.lock().await = Some(handle);
    }

    /// Add a trace to the queue
    pub async fn add_trace(&self, trace: Trace) -> Result<(), Error> {
        self.send_item(QueueItem::Trace(trace)).await
    }

    /// Add an observation to the queue
    pub async fn add_observation(&self, observation: Observation) -> Result<(), Error> {
        self.send_item(QueueItem::Observation(observation)).await
    }

    /// Add a score to the queue
    pub async fn add_score(&self, score: Score) -> Result<(), Error> {
        self.send_item(QueueItem::Score(score)).await
    }

    /// Add a session to the queue
    pub async fn add_session(&self, session: Session) -> Result<(), Error> {
        self.send_item(QueueItem::Session(session)).await
    }

    /// Internal method to send an item to the queue
    async fn send_item(&self, item: QueueItem) -> Result<(), Error> {
        let sender_guard = self.sender.lock().await;
        match &*sender_guard {
            Some(sender) => sender
                .send(item)
                .await
                .map_err(|_| Error::General("Queue is closed".to_string())),
            None => Err(Error::General("Queue is closed".to_string())),
        }
    }

    /// Try to add an item without blocking (returns error if queue is full)
    pub fn try_add_trace(&self, trace: Trace) -> Result<(), Error> {
        self.try_send_item(QueueItem::Trace(trace))
    }

    /// Internal method to try sending without blocking
    fn try_send_item(&self, item: QueueItem) -> Result<(), Error> {
        // Use try_lock to avoid blocking
        match self.sender.try_lock() {
            Ok(guard) => match &*guard {
                Some(sender) => sender.try_send(item).map_err(|e| match e {
                    mpsc::error::TrySendError::Full(_) => {
                        Error::General("Queue is full".to_string())
                    }
                    mpsc::error::TrySendError::Closed(_) => {
                        Error::General("Queue is closed".to_string())
                    }
                }),
                None => Err(Error::General("Queue is closed".to_string())),
            },
            Err(_) => Err(Error::General("Queue sender is busy".to_string())),
        }
    }

    /// Process a batch of items
    async fn process_batch(db: &Arc<Db>, batch: &mut Vec<QueueItem>) -> Result<(), Error> {
        // Process each item in the batch
        for item in batch.drain(..) {
            match item {
                QueueItem::Trace(trace) => {
                    db.store_trace(&trace).await?;
                }
                QueueItem::Observation(observation) => {
                    db.store_observation(&observation).await?;
                }
                QueueItem::Score(score) => {
                    db.store_score(&score).await?;
                }
                QueueItem::Session(session) => {
                    db.store_session(&session).await?;
                }
            }
        }

        // Flush the database
        db.flush().await?;

        Ok(())
    }

    pub async fn flush(&self) -> Result<(), Error> {
        self.flush_sender
            .send(())
            .map_err(|_| Error::General("Failed to send flush signal".to_string()))
    }

    /// Close the queue gracefully, processing all pending items
    ///
    /// This method:
    /// 1. Drops the sender to signal channel closure
    /// 2. Waits for the processor task to complete (with timeout)
    /// 3. Returns error if processor doesn't complete in time
    pub async fn close(&self) -> Result<(), Error> {
        // Take ownership of the sender and drop it to close the channel
        // This signals to the processor that no more items will arrive
        {
            let mut sender_guard = self.sender.lock().await;
            let _ = sender_guard.take(); // Drop the sender
        }

        // Wait for the processor to finish with a timeout
        let handle = self.processor_handle.lock().await.take();
        if let Some(handle) = handle {
            match tokio::time::timeout(Duration::from_secs(30), handle).await {
                Ok(Ok(())) => {
                    // Processor completed successfully
                    Ok(())
                }
                Ok(Err(e)) => {
                    // Processor task panicked
                    error!("Queue processor task panicked: {}", e);
                    Err(Error::General(format!("Queue processor panicked: {}", e)))
                }
                Err(_) => {
                    // Timeout waiting for processor
                    warn!("Timeout waiting for queue processor to complete");
                    Err(Error::General(
                        "Timeout waiting for queue to drain".to_string(),
                    ))
                }
            }
        } else {
            // No processor handle - maybe start() was never called
            Ok(())
        }
    }

    /// Get the current queue capacity
    pub fn capacity(&self) -> usize {
        self.capacity
    }
}
