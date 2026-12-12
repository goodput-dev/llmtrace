//! LLMTrace Core Binary
//!
//! Unified binary that can run in three modes:
//! - Local: Development mode with embedded DuckDB
//! - Agent: Sidecar proxy that forwards to cloud
//! - Cloud: Multi-tenant collector with abstract storage

use mimalloc::MiMalloc;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

use clap::{Parser, Subcommand};
use llmtrace_core::modes::{AgentModeConfig, CloudModeConfig, LocalModeConfig};
use llmtrace_core::{AgentMode, CloudMode, LocalMode};

#[derive(Parser)]
#[command(name = "llmtrace")]
#[command(about = "LLMTrace - High-Performance LLM Observability Platform", long_about = None)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run in local development mode
    Local {
        /// Path to DuckDB storage file
        #[arg(long, default_value = "/tmp/llmtrace.db")]
        storage: String,

        /// IPC URL to listen on
        #[arg(long, default_value = "ipc:///tmp/llmtrace.ipc")]
        listen: String,

        /// HTTP UI port (0 to disable)
        #[arg(long, default_value = "8080")]
        ui_port: u16,

        /// Plugins directory
        #[arg(long)]
        plugins_dir: Option<String>,

        /// Plugins manifest file
        #[arg(long)]
        plugins_manifest: Option<String>,
    },

    /// Run as agent/sidecar (proxy to cloud)
    Agent {
        /// IPC URL to listen on
        #[arg(long, default_value = "ipc:///tmp/llmtrace.ipc")]
        listen: String,

        /// Cloud collector URL to forward to
        #[arg(long)]
        forward: String,

        /// Project ID
        #[arg(long)]
        project_id: String,

        /// API key
        #[arg(long)]
        api_key: String,

        /// Buffer size
        #[arg(long, default_value = "10000")]
        buffer_size: usize,

        /// Batch size
        #[arg(long, default_value = "100")]
        batch_size: usize,

        /// Enable compression
        #[arg(long, default_value = "true")]
        compress: bool,

        /// TLS certificate path
        #[arg(long)]
        tls_cert: Option<String>,

        /// TLS key path
        #[arg(long)]
        tls_key: Option<String>,

        /// TLS CA path
        #[arg(long)]
        tls_ca: Option<String>,
    },

    /// Run as cloud collector (multi-tenant)
    Cloud {
        /// TCP URL to listen on
        #[arg(long, default_value = "tcp://0.0.0.0:9001")]
        listen: String,

        /// Storage connection string
        #[arg(long)]
        storage: String,

        /// Storage type (clickhouse, postgres, s3)
        #[arg(long, default_value = "clickhouse")]
        storage_type: String,

        /// PostgreSQL connection string for tenant metadata
        #[arg(long, default_value = "postgres://localhost/llmtrace_tenants")]
        postgres_url: String,

        /// HTTP UI port
        #[arg(long, default_value = "8080")]
        ui_port: u16,

        /// Enable authentication
        #[arg(long, default_value = "true")]
        auth_enabled: bool,

        /// TLS certificate path
        #[arg(long)]
        tls_cert: Option<String>,

        /// TLS key path
        #[arg(long)]
        tls_key: Option<String>,

        /// TLS CA path
        #[arg(long)]
        tls_ca: Option<String>,

        /// Plugins directory
        #[arg(long)]
        plugins_dir: Option<String>,

        /// Plugins manifest file
        #[arg(long)]
        plugins_manifest: Option<String>,
    },

    /// Run golden tests
    Test {
        /// Test directory (default: tests/golden/)
        #[arg(long, default_value = "tests/golden")]
        dir: String,

        /// Specific test file or suite to run
        #[arg(long)]
        test: Option<String>,

        /// Output format (text, json, junit-xml)
        #[arg(long, default_value = "text")]
        format: String,

        /// OpenAI API key or compatible endpoint key (env: OPENAI_API_KEY)
        #[arg(long)]
        api_key: Option<String>,

        /// Base URL for API endpoint (for OpenAI-compatible APIs)
        #[arg(long)]
        api_base_url: Option<String>,

        /// Number of tests to run concurrently
        #[arg(long, default_value = "3")]
        concurrency: usize,

        /// Storage path for test results
        #[arg(long)]
        storage: Option<String>,
    },

    /// Generate a golden test from a trace ID
    TestGenerate {
        /// Trace ID to generate test from
        #[arg(long)]
        from_trace: String,

        /// Output file path
        #[arg(long)]
        output: String,

        /// Test name
        #[arg(long)]
        name: Option<String>,

        /// Storage path to read trace from
        #[arg(long, default_value = "/tmp/llmtrace.db")]
        storage: String,
    },

    /// Launch Terminal User Interface
    Tui {
        /// Server URL to connect to
        #[arg(long, default_value = "http://localhost:8080")]
        url: String,

        /// Start in live streaming mode
        #[arg(long)]
        live: bool,

        /// Initial filter expression
        #[arg(long)]
        filter: Option<String>,

        /// Tick rate in milliseconds
        #[arg(long, default_value = "250")]
        tick_rate: u64,
    },

    /// Run MCP server for Claude Code integration
    Mcp {
        /// LLMTrace server URL to connect to
        #[arg(long, default_value = "http://localhost:8080")]
        url: String,

        /// Query timeout in seconds
        #[arg(long, default_value = "30")]
        query_timeout: u64,

        /// Maximum rows to return
        #[arg(long, default_value = "10000")]
        max_rows: usize,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    env_logger::init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Local {
            storage,
            listen,
            ui_port,
            plugins_dir,
            plugins_manifest,
        } => {
            let config = LocalModeConfig {
                storage_path: storage,
                listen_url: listen,
                ui_port,
                plugins_dir,
                plugins_manifest,
            };

            let mut local_mode = LocalMode::new(config);
            local_mode.start().await?;
        }

        Commands::Agent {
            listen,
            forward,
            project_id,
            api_key,
            buffer_size,
            batch_size,
            compress,
            tls_cert,
            tls_key,
            tls_ca,
        } => {
            let tls_config = if tls_cert.is_some() || tls_key.is_some() {
                Some(llmtrace_core::modes::agent::TlsConfig {
                    cert_path: tls_cert,
                    key_path: tls_key,
                    ca_path: tls_ca,
                })
            } else {
                None
            };

            let config = AgentModeConfig {
                listen_url: listen,
                forward_url: forward,
                project_id,
                api_key,
                buffer_size,
                batch_size,
                compress,
                tls_config,
                flush_interval_ms: 1000,   // 1 second flush interval
                max_retries: 5,            // 5 retry attempts
                retry_base_delay_ms: 100,  // 100ms base delay
                retry_max_delay_ms: 30000, // 30 second max delay
            };

            let mut agent_mode = AgentMode::new(config);
            agent_mode.start().await?;
        }

        Commands::Cloud {
            listen,
            storage,
            storage_type,
            postgres_url,
            ui_port,
            auth_enabled,
            tls_cert,
            tls_key,
            tls_ca,
            plugins_dir,
            plugins_manifest,
        } => {
            let tls_config = match (tls_cert, tls_key) {
                (Some(cert_path), Some(key_path)) => Some(llmtrace_core::modes::cloud::TlsConfig {
                    cert_path,
                    key_path,
                    ca_path: tls_ca,
                }),
                _ => None,
            };

            let config = CloudModeConfig {
                listen_url: listen,
                storage_url: storage,
                storage_type,
                postgres_url,
                ui_port,
                auth_enabled,
                tls_config,
                plugins_dir,
                plugins_manifest,
                ..Default::default()
            };

            let mut cloud_mode = CloudMode::new(config);
            cloud_mode.start().await?;
        }

        Commands::Test {
            dir,
            test,
            format,
            api_key,
            api_base_url,
            concurrency,
            storage,
        } => {
            run_golden_tests(
                &dir,
                test.as_deref(),
                &format,
                api_key,
                api_base_url,
                concurrency,
                storage.as_deref(),
            )
            .await?;
        }

        Commands::TestGenerate {
            from_trace,
            output,
            name,
            storage,
        } => {
            generate_golden_test(&from_trace, &output, name.as_deref(), &storage).await?;
        }

        Commands::Tui {
            url,
            live,
            filter,
            tick_rate,
        } => {
            let config = llmtrace_core::tui::TuiConfig {
                server_url: url,
                live_mode: live,
                filter,
                tick_rate_ms: tick_rate,
            };

            llmtrace_core::tui::run(config).await?;
        }

        Commands::Mcp {
            url,
            query_timeout,
            max_rows,
        } => {
            run_mcp_server(&url, query_timeout, max_rows).await?;
        }
    }

    Ok(())
}

/// Run golden tests from a directory
async fn run_golden_tests(
    dir: &str,
    test_filter: Option<&str>,
    output_format: &str,
    api_key: Option<String>,
    api_base_url: Option<String>,
    concurrency: usize,
    _storage: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    use llmtrace_core::golden_tests::{
        create_test_summary, execute_tests, load_tests_from_dir, OpenAIClient,
    };
    use std::path::Path;
    use std::time::Instant;

    println!("Loading golden tests from: {}", dir);

    let test_path = Path::new(dir);
    let mut loaded_tests = load_tests_from_dir(test_path)?;

    // Filter tests if specified
    if let Some(filter) = test_filter {
        loaded_tests.retain(|(path, test)| {
            path.to_string_lossy().contains(filter) || test.name.contains(filter)
        });
    }

    if loaded_tests.is_empty() {
        println!("No tests found in {}", dir);
        return Ok(());
    }

    println!("Found {} test(s)\n", loaded_tests.len());

    let start_time = Instant::now();

    // Check for API key from argument or environment
    let api_key = api_key.or_else(|| std::env::var("OPENAI_API_KEY").ok());

    // Check if we should execute tests
    let results = if let Some(key) = api_key {
        // Create LLM client
        let client: Box<OpenAIClient> = if let Some(base_url) = api_base_url {
            Box::new(OpenAIClient::with_base_url(key, base_url))
        } else {
            Box::new(OpenAIClient::new(key))
        };

        println!(
            "Executing {} test(s) with concurrency={}...\n",
            loaded_tests.len(),
            concurrency
        );

        // Extract just the tests (not paths)
        let tests: Vec<_> = loaded_tests.into_iter().map(|(_, test)| test).collect();

        // Execute tests
        let test_results = execute_tests(tests, client.as_ref(), concurrency).await;

        // Print results
        for result in &test_results {
            if result.passed {
                println!("✅ {} - PASSED", result.test_name);
            } else {
                println!("❌ {} - FAILED", result.test_name);
            }

            // Show assertion details
            for assertion in &result.assertions {
                if !assertion.passed {
                    println!(
                        "    ✗ {}: {}",
                        assertion.assertion_type,
                        assertion.message.as_ref().unwrap_or(&assertion.actual)
                    );
                }
            }

            // Show metrics
            if let Some(latency) = result.actual_latency_ms {
                println!("    Latency: {:.0}ms", latency);
            }
            if let Some(cost) = result.actual_cost_usd {
                println!("    Cost: ${:.6}", cost);
            }
            if let Some(tokens) = result.actual_tokens {
                println!("    Tokens: {}", tokens);
            }
            println!();
        }

        test_results
    } else {
        // Just validate test loading
        println!("⚠️  No API key provided - only validating test format");
        println!("⚠️  Set OPENAI_API_KEY environment variable or use --api-key to execute tests\n");
        println!("Loaded tests:");

        for (path, test) in &loaded_tests {
            println!("  ✓ {} - {}", test.name, path.display());
            println!("    Model: {}", test.input.model);
            println!(
                "    Assertions: {} output_contains, {} output_not_contains",
                test.assertions.output_contains.len(),
                test.assertions.output_not_contains.len()
            );
            if let Some(max_latency) = test.assertions.max_latency_ms {
                println!("    Max latency: {} ms", max_latency);
            }
            if let Some(max_cost) = test.assertions.max_cost_usd {
                println!("    Max cost: ${}", max_cost);
            }
            println!();
        }

        Vec::new()
    };

    let duration_ms = start_time.elapsed().as_secs_f64() * 1000.0;

    // Create summary
    let summary = create_test_summary(results, duration_ms);

    match output_format {
        "json" => {
            println!("\n{}", serde_json::to_string_pretty(&summary)?);
        }
        "junit-xml" => {
            println!("JUnit XML output not yet implemented");
        }
        _ => {
            println!("Test Summary:");
            println!("  Total: {}", summary.total_tests);
            println!("  Passed: {}", summary.passed_tests);
            println!("  Failed: {}", summary.failed_tests);
            println!("  Duration: {:.2}ms", summary.duration_ms);

            if summary.failed_tests > 0 {
                std::process::exit(1);
            }
        }
    }

    Ok(())
}

/// Generate a golden test from a trace
async fn generate_golden_test(
    trace_id: &str,
    _output_path: &str,
    _test_name: Option<&str>,
    _storage_path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("Generating golden test from trace: {}", trace_id);
    println!("\n⚠️  Test generation not yet fully implemented");
    println!("⚠️  This feature requires integration with the observation metadata schema");
    println!("\nPlanned functionality:");
    println!("  1. Fetch trace and observations from storage");
    println!("  2. Extract LLM call details (input, output, model)");
    println!("  3. Generate test JSON file with assertions");
    println!("  4. Set reasonable tolerance thresholds");
    println!("\nFor now, you can manually create test files following the format:");
    println!("See: tests/golden/example_test.json");

    Ok(())
}

/// Run MCP server over stdio for Claude Code integration
async fn run_mcp_server(
    server_url: &str,
    query_timeout: u64,
    max_rows: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    use llmtrace_core::mcp::server::McpRequest;
    use llmtrace_core::mcp::{McpConfig, McpServer};
    use std::io::{BufRead, Write};

    // Create MCP server config
    let config = McpConfig {
        name: "llmtrace-mcp".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        server_url: server_url.to_string(),
        query_timeout_secs: query_timeout,
        max_rows,
    };

    // Create MCP server (connects to LLMTrace via HTTP)
    let server =
        McpServer::new(config).map_err(|e| format!("Failed to create MCP server: {}", e))?;

    // Log startup to stderr (stdout is reserved for JSON-RPC)
    eprintln!("LLMTrace MCP server started");
    eprintln!("Connecting to LLMTrace server at: {}", server_url);
    eprintln!("Protocol: JSON-RPC 2.0 over stdio");
    eprintln!("Available tools: query_traces, get_trace, search_errors");
    eprintln!("Available resources: llmtrace://schema/traces, llmtrace://templates/queries");
    eprintln!();
    eprintln!("NOTE: Make sure LLMTrace server is running:");
    eprintln!("  llmtrace local --ui-port 8080");

    // Read JSON-RPC messages from stdin, write responses to stdout
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut stdout = stdout.lock();

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(e) => {
                eprintln!("Error reading stdin: {}", e);
                continue;
            }
        };

        // Skip empty lines
        if line.trim().is_empty() {
            continue;
        }

        // Parse request
        let request: McpRequest = match serde_json::from_str(&line) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("Error parsing request: {}", e);
                let error_response = serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": {
                        "code": -32700,
                        "message": format!("Parse error: {}", e)
                    }
                });
                writeln!(stdout, "{}", error_response)?;
                stdout.flush()?;
                continue;
            }
        };

        // Handle request
        let response = server.handle_request(request).await;

        // Write response
        let response_json = serde_json::to_string(&response)?;
        writeln!(stdout, "{}", response_json)?;
        stdout.flush()?;
    }

    Ok(())
}
