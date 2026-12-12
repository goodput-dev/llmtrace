# Golden Test Framework

Golden tests are regression tests for LLM applications. They capture expected behavior and validate that changes to your application don't introduce regressions.

## Directory Structure

Organize tests by feature or use case:

```
tests/golden/
├── customer_support/
│   ├── greeting_test.json
│   └── refund_request_test.json
├── summarization/
│   └── article_summary_test.json
└── README.md
```

## Test File Format

Each test is a JSON file with the following structure:

```json
{
  "name": "Test Name",
  "version": "1.0",
  "description": "What this test validates",
  "input": {
    "prompt": "The input prompt to send to the LLM",
    "model": "gpt-3.5-turbo",
    "temperature": 0.7,
    "max_tokens": 150,
    "parameters": {}
  },
  "assertions": {
    "output_contains": ["word1", "word2"],
    "output_not_contains": ["error", "fail"],
    "max_latency_ms": 2000.0,
    "max_cost_usd": 0.01,
    "max_tokens": 200,
    "min_similarity": 0.85,
    "eval_functions": ["check_politeness"]
  },
  "expected_output": "The expected LLM response",
  "tags": ["feature", "regression"]
}
```

## Field Descriptions

### input

- **prompt** (required): The input text to send to the LLM
- **model** (required): The model to use (e.g., "gpt-3.5-turbo", "gpt-4")
- **temperature** (optional): Sampling temperature (0.0 to 2.0)
- **max_tokens** (optional): Maximum tokens in the response
- **parameters** (optional): Additional model-specific parameters

### assertions

All assertions are optional. Tests pass only if ALL assertions pass.

- **output_contains**: List of strings that MUST appear in the output
- **output_not_contains**: List of strings that MUST NOT appear in the output
- **max_latency_ms**: Maximum acceptable latency in milliseconds
- **max_cost_usd**: Maximum acceptable cost in USD
- **max_tokens**: Maximum number of tokens in the response
- **min_similarity** (TODO): Minimum semantic similarity score (0.0 to 1.0)
- **eval_functions** (TODO): List of custom evaluation functions to run

### expected_output

The ideal or reference output. Used for:
- Human reference when reviewing test results
- Semantic similarity comparison (when implemented)
- Generating test reports

### tags

Tags for organizing and filtering tests:
- Feature names: `customer_support`, `summarization`, `translation`
- Test types: `regression`, `performance`, `quality`
- Priorities: `critical`, `important`, `nice-to-have`

## Running Tests

### Validate test format (no API key)

This will load and validate all test files without executing them:

```bash
llmtrace test
```

### Execute tests with OpenAI API

Set your API key via environment variable:

```bash
export OPENAI_API_KEY=sk-...
llmtrace test
```

Or pass it directly:

```bash
llmtrace test --api-key sk-...
```

### Run tests from a specific directory

```bash
llmtrace test --dir tests/golden/customer_support
```

### Run a specific test

```bash
llmtrace test --test greeting_test
```

### Control concurrency

By default, 3 tests run in parallel. Adjust with:

```bash
llmtrace test --concurrency 5
```

### Use OpenAI-compatible endpoints

For local models or alternative providers:

```bash
llmtrace test --api-base-url https://api.example.com/v1
```

### Output formats

```bash
# Human-readable text (default)
llmtrace test

# JSON output
llmtrace test --format json

# JUnit XML for CI/CD (coming soon)
llmtrace test --format junit-xml
```

## Generating Tests

You can generate a golden test from any existing trace:

```bash
llmtrace test-generate \
  --from-trace abc123 \
  --output tests/golden/my_test.json \
  --name "My Test Name"
```

This will:
1. Fetch the trace and its observations from storage
2. Extract the LLM call details (input, output, model)
3. Generate reasonable assertion thresholds based on actual performance
4. Save the test file

## Best Practices

### 1. Organize by Feature

Group related tests in directories:
- `customer_support/` - Customer service bot tests
- `summarization/` - Summarization tests
- `translation/` - Translation tests

### 2. Use Descriptive Names

Good: `greeting_test.json`, `refund_request_test.json`
Bad: `test1.json`, `temp_test.json`

### 3. Set Realistic Thresholds

- **Latency**: Set based on P95 of actual performance, not ideal
- **Cost**: Add 20% buffer to account for model variations
- **Tokens**: Account for response variability

### 4. Use Tags Liberally

Tags make it easy to run subsets of tests:
```bash
llmtrace test --filter "regression"
llmtrace test --filter "critical"
```

### 5. Test Critical Paths First

Start with:
- Most common user requests
- Revenue-generating features
- Error-prone operations

### 6. Keep Tests Stable

Avoid:
- Exact output matching (LLMs are non-deterministic)
- Overly strict similarity thresholds
- Time-sensitive content in prompts

Prefer:
- Checking for key concepts/keywords
- Reasonable similarity thresholds (0.7-0.85)
- Timeless example data

## CI/CD Integration

### GitHub Actions

```yaml
name: Golden Tests
on: [push, pull_request]

jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v2
      - name: Run Golden Tests
        run: |
          llmtrace test --format junit-xml > results.xml
      - name: Upload Results
        uses: actions/upload-artifact@v2
        with:
          name: test-results
          path: results.xml
```

### Pre-commit Hook

```bash
#!/bin/bash
# .git/hooks/pre-commit
llmtrace test --filter critical
if [ $? -ne 0 ]; then
  echo "Critical tests failed. Commit aborted."
  exit 1
fi
```

## Troubleshooting

### Test is flaky

- Increase similarity threshold tolerance
- Use `output_contains` instead of exact matching
- Check if prompt has non-deterministic elements

### Test is too slow

- Reduce `max_tokens` in input
- Use faster model (e.g., gpt-3.5-turbo instead of gpt-4)
- Check if latency threshold is realistic

### Test fails after model update

- Review if failure is a regression or expected change
- Update `expected_output` if behavior improved
- Adjust thresholds if performance characteristics changed

## Future Features

- **Semantic similarity**: Automatic similarity scoring
- **Custom evaluators**: Plugin-based evaluation functions
- **Parallel execution**: Run tests concurrently
- **Test coverage**: Track which prompts are tested
- **Trend analysis**: Track test metrics over time
