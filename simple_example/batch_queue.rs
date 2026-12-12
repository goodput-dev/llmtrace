//! Simple queueing and batching example

use std::sync::Arc;
use tokio::sync::{Mutex, mpsc};
use tokio::time::{Duration, interval, sleep};

/// A simple item to be queued
#[derive(Debug, Clone)]
pub struct Item {
    pub id: u64,
    pub data: String,
}

/// A queue that batches items
pub struct BatchQueue {
    /// Channel sender for queue items
    sender: mpsc::UnboundedSender<Item>,
}

impl BatchQueue {
    /// Create a new batch queue
    pub fn new(batch_size: usize, flush_interval: Duration) -> Self {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        
        // Start the background processing task
        tokio::spawn(async move {
            let mut batch = Vec::new();
            let mut interval = interval(flush_interval);
            
            loop {
                tokio::select! {
                    // Receive an item from the channel
                    result = receiver.recv() => {
                        match result {
                            Some(item) => {
                                batch.push(item);
                                
                                // If we've reached the batch size, process the batch
                                if batch.len() >= batch_size {
                                    Self::process_batch(batch.drain(..).collect()).await;
                                }
                            }
                            None => {
                                // Channel is closed, process any remaining items
                                if !batch.is_empty() {
                                    Self::process_batch(batch.drain(..).collect()).await;
                                }
                                break;
                            }
                        }
                    }
                    // Flush the batch on interval
                    _ = interval.tick() => {
                        if !batch.is_empty() {
                            Self::process_batch(batch.drain(..).collect()).await;
                        }
                    }
                }
            }
        });
        
        Self { sender }
    }
    
    /// Process a batch of items (simulated)
    async fn process_batch(batch: Vec<Item>) {
        println!("Processing batch of {} items:", batch.len());
        for item in &batch {
            println!("  - Item {}: {}", item.id, item.data);
        }
        // Simulate some processing time
        sleep(Duration::from_millis(10)).await;
        println!("Batch processed!\n");
    }
    
    /// Add an item to the queue
    pub fn add_item(&self, item: Item) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.sender.send(item)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync>)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_batch_queue() {
        let queue = BatchQueue::new(3, Duration::from_millis(100));
        
        // Add items to the queue
        for i in 0..7 {
            queue.add_item(Item {
                id: i,
                data: format!("Item {}", i),
            }).unwrap();
        }
        
        // Wait for processing
        sleep(Duration::from_millis(200)).await;
        
        println!("Test completed!");
    }
}