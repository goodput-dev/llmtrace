//! Test example demonstrating search and filter functionality
//! This example shows how to use the search API endpoints

use std::io::{self, Write};

fn main() {
    println!("=== LLMTrace Search & Filter API Example ===\n");
    println!(
        "This example demonstrates the search and filter functionality available in LLMTrace."
    );
    println!("The search API allows you to query traces and observations using various filters.\n");

    println!("## Available Search Endpoints:\n");

    println!("### 1. Search Traces");
    println!("   GET /api/traces/search");
    println!("   Query parameters:");
    println!("   - error: bool           - Filter traces with errors");
    println!("   - min_cost: float       - Minimum total cost");
    println!("   - max_cost: float       - Maximum total cost");
    println!("   - tags: string          - Comma-separated list of tags");
    println!("   - environment: string   - Environment name (e.g., production, development)");
    println!("   - user_id: string       - Filter by user ID");
    println!("   - session_id: string    - Filter by session ID");
    println!("   - start_time: string    - ISO 8601 datetime (e.g., 2025-01-01T00:00:00Z)");
    println!("   - end_time: string      - ISO 8601 datetime");
    println!("   - limit: integer        - Maximum number of results\n");

    println!("### 2. Search Observations");
    println!("   GET /api/observations/search");
    println!("   Query parameters:");
    println!("   - trace_id: string          - Filter by trace ID");
    println!("   - error: bool               - Filter observations with errors");
    println!("   - min_cost: float           - Minimum cost");
    println!("   - max_cost: float           - Maximum cost");
    println!("   - min_latency: float        - Minimum latency in milliseconds");
    println!("   - max_latency: float        - Maximum latency in milliseconds");
    println!("   - model: string             - Filter by model name (e.g., gpt-4)");
    println!("   - observation_type: string  - Type: generation, span, or event");
    println!("   - environment: string       - Environment name");
    println!("   - start_time: string        - ISO 8601 datetime");
    println!("   - end_time: string          - ISO 8601 datetime");
    println!("   - limit: integer            - Maximum number of results\n");

    println!("## Example Queries:\n");

    println!("1. Find all traces with errors in production:");
    println!(
        "   curl 'http://localhost:8080/api/traces/search?error=true&environment=production'\n"
    );

    println!("2. Find expensive traces (cost > $0.10):");
    println!("   curl 'http://localhost:8080/api/traces/search?min_cost=0.10'\n");

    println!("3. Find traces with specific tags:");
    println!("   curl 'http://localhost:8080/api/traces/search?tags=production,high-priority'\n");

    println!("4. Find traces for a specific user:");
    println!("   curl 'http://localhost:8080/api/traces/search?user_id=user_123'\n");

    println!("5. Find observations using GPT-4:");
    println!("   curl 'http://localhost:8080/api/observations/search?model=gpt-4'\n");

    println!("6. Find slow observations (latency > 1000ms):");
    println!("   curl 'http://localhost:8080/api/observations/search?min_latency=1000'\n");

    println!("7. Find observations by type:");
    println!(
        "   curl 'http://localhost:8080/api/observations/search?observation_type=generation'\n"
    );

    println!("8. Complex query combining multiple filters:");
    println!("   curl 'http://localhost:8080/api/traces/search?environment=production&error=true&min_cost=0.05&limit=10'\n");

    println!("9. Time-based search:");
    println!("   curl 'http://localhost:8080/api/traces/search?start_time=2025-01-01T00:00:00Z&end_time=2025-12-31T23:59:59Z'\n");

    println!("10. Find observations in a specific trace:");
    println!("    curl 'http://localhost:8080/api/observations/search?trace_id=<TRACE_ID>'\n");

    println!("\n## How to Use:\n");
    println!("1. Start the LLMTrace server:");
    println!("   ./target/debug/llmtrace local --storage ./llmtrace.db --ui-port 8080\n");

    println!("2. Generate some test data by running your application with LLMTrace enabled\n");

    println!("3. Use curl or your browser to query the search endpoints\n");

    println!("4. The responses are returned in JSON format containing arrays of traces or observations\n");

    println!("\nPress Enter to exit...");
    io::stdout().flush().unwrap();
    let mut buffer = String::new();
    io::stdin().read_line(&mut buffer).ok();
}
