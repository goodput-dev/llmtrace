//! Test example demonstrating trace comparison functionality
//! This example shows how to use the trace comparison API endpoints

use std::io::{self, Write};

fn main() {
    println!("=== LLMTrace Trace Comparison API Example ===\n");
    println!("This example demonstrates the trace comparison functionality available in LLMTrace.");
    println!(
        "The comparison API allows you to compare 2-4 traces side-by-side with metrics diff.\n"
    );

    println!("## Overview:\n");
    println!("Trace comparison helps you:");
    println!("- Compare before/after prompt changes");
    println!("- Analyze A/B test results");
    println!("- Compare different model versions");
    println!("- Perform regression testing\n");

    println!("## Available Endpoint:\n");

    println!("### Compare Traces");
    println!("   GET /api/traces/compare");
    println!("   Query parameters:");
    println!("   - ids: string (required) - Comma-separated list of 2-4 trace IDs\n");

    println!("## Response Format:\n");
    println!("The API returns a TraceComparison object with:");
    println!("- baseline: The first trace (baseline for comparison)");
    println!("- variants: Array of variant traces (2nd, 3rd, 4th traces)");
    println!("- cost_diff: Cost comparison between baseline and first variant");
    println!("  - baseline: Baseline cost");
    println!("  - variant: Variant cost");
    println!("  - diff: Absolute difference (variant - baseline)");
    println!("  - percent_change: Percentage change");
    println!("  - status: \"better\" | \"worse\" | \"neutral\"");
    println!("- latency_diff: Latency comparison (same structure as cost_diff)");
    println!("- token_diff: Token usage comparison (same structure as cost_diff)");
    println!("- baseline_observations: All observations from the baseline trace");
    println!("- variant_observations: Array of observation arrays for each variant\n");

    println!("## Example Queries:\n");

    println!("1. Compare two traces (basic comparison):");
    println!("   curl 'http://localhost:8080/api/traces/compare?ids=trace_abc123,trace_def456'\n");

    println!("2. Compare three traces (baseline vs two variants):");
    println!("   curl 'http://localhost:8080/api/traces/compare?ids=trace_1,trace_2,trace_3'\n");

    println!("3. Compare four traces (maximum allowed):");
    println!(
        "   curl 'http://localhost:8080/api/traces/compare?ids=trace_a,trace_b,trace_c,trace_d'\n"
    );

    println!("## Example Response:\n");
    println!(
        r#"{{
  "baseline": {{
    "id": "trace_abc123",
    "name": "baseline_run",
    "metadata": {{ "cost": 0.0023 }},
    ...
  }},
  "variants": [
    {{
      "id": "trace_def456",
      "name": "optimized_run",
      "metadata": {{ "cost": 0.0019 }},
      ...
    }}
  ],
  "cost_diff": {{
    "baseline": 0.0023,
    "variant": 0.0019,
    "diff": -0.0004,
    "percent_change": -17.39,
    "status": "better"
  }},
  "latency_diff": {{
    "baseline": 234.5,
    "variant": 189.2,
    "diff": -45.3,
    "percent_change": -19.32,
    "status": "better"
  }},
  "token_diff": {{
    "baseline": 450.0,
    "variant": 520.0,
    "diff": 70.0,
    "percent_change": 15.56,
    "status": "worse"
  }},
  "baseline_observations": [...],
  "variant_observations": [[...]]
}}"#
    );
    println!();

    println!("## Metric Comparison Rules:\n");
    println!("- Cost & Latency: Lower is better");
    println!("  - Negative diff = Better");
    println!("  - Positive diff = Worse");
    println!("- Tokens: Generally lower is better (fewer tokens used)");
    println!("- Status determination:");
    println!("  - diff < -0.01: \"better\"");
    println!("  - diff > 0.01: \"worse\"");
    println!("  - Otherwise: \"neutral\"\n");

    println!("## Use Cases:\n");

    println!("### 1. Prompt Optimization");
    println!("Compare traces before and after prompt changes to see if:");
    println!("- Cost decreased (better)");
    println!("- Latency improved (better)");
    println!("- Token usage changed\n");

    println!("### 2. Model Version Testing");
    println!("Compare same prompts across different model versions:");
    println!("   # First, run with GPT-3.5");
    println!("   # Then run with GPT-4");
    println!("   # Compare the two traces\n");

    println!("### 3. A/B Testing");
    println!("Run multiple variants simultaneously and compare:");
    println!(
        "   curl 'http://localhost:8080/api/traces/compare?ids=variant_a,variant_b,variant_c'\n"
    );

    println!("### 4. Regression Detection");
    println!("Compare production trace with staging:");
    println!("   curl 'http://localhost:8080/api/traces/compare?ids=prod_trace,staging_trace'\n");

    println!("## Error Responses:\n");

    println!("- 400 Bad Request: Less than 2 or more than 4 trace IDs provided");
    println!("- 404 Not Found: One or more trace IDs don't exist");
    println!("- 500 Internal Server Error: Database or server error\n");

    println!("## How to Use:\n");
    println!("1. Start the LLMTrace server:");
    println!("   ./target/debug/llmtrace local --storage ./llmtrace.db --ui-port 8080\n");

    println!("2. Generate test data by running your application with LLMTrace");
    println!("   Make sure to record the trace IDs returned\n");

    println!("3. Run multiple variants (e.g., different prompts, models, parameters)\n");

    println!("4. Use the comparison endpoint to analyze differences:");
    println!("   curl 'http://localhost:8080/api/traces/compare?ids=<trace1>,<trace2>'\n");

    println!("5. The response will show you:");
    println!("   - Which variant performed better on cost, latency, and tokens");
    println!("   - Exact percentage changes for each metric");
    println!("   - Full trace and observation data for detailed analysis\n");

    println!("## Integration with UI:\n");
    println!("The comparison endpoint is designed to power:");
    println!("- Side-by-side diff views in the Debug UI");
    println!("- Performance regression dashboards");
    println!("- A/B test result visualization");
    println!("- Automated quality gates in CI/CD pipelines\n");

    println!("Press Enter to exit...");
    io::stdout().flush().unwrap();
    let mut buffer = String::new();
    io::stdin().read_line(&mut buffer).ok();
}
