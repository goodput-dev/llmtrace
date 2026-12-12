//! Example program demonstrating the batch queue

use llmtrace_simple::{BatchQueue, Item};
use tokio::time::{Duration, sleep};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("Starting batch queue example...");
    
    // Create a batch queue with batch size of 5 and flush interval of 1 second
    let queue = BatchQueue::new(5, Duration::from_secs(1));
    
    // Start the queue processor
    queue.start(|batch| {
        println!("Processing batch of {} items:", batch.len());
        for item in &batch {
            println!("  - Item {}: {}", item.id, item.data);
        }
        println!("Batch processed!\n");
    });
    
    // Add some items to the queue
    println!("Adding items to queue...");
    for i in 0..12 {
        queue.add_item(Item {
            id: i,
            data: format!("Data for item {}", i),
        })?;
        
        // Add a small delay between items
        sleep(Duration::from_millis(100)).await;
    }
    
    // Wait a bit longer to see the final batch processing
    println!("Waiting for final batch processing...");
    sleep(Duration::from_secs(2)).await;
    
    println!("Example completed!");
    Ok(())
}