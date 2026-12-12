# Evaluations

Evaluate your LLM outputs systematically to measure quality, compare approaches, and catch regressions.

## Overview

LLMTrace evaluations help you:

- **Measure Quality** - Score outputs against criteria
- **Compare Models** - A/B test different approaches
- **Track Regressions** - Catch quality drops over time
- **Optimize Prompts** - Find the best prompt variants

## Quick Start

```python
from llmtrace import trace, evaluation

@trace(name="qa-agent")
def answer_question(question: str):
    response = call_llm(question)

    # Evaluate the response
    evaluation(
        name="answer-quality",
        score=evaluate_quality(response),  # 0-1 score
        metadata={
            "question": question,
            "response": response
        }
    )

    return response
```

## Evaluation Types

### Score-Based

Numeric scores (0-1 or 0-100):

```python
from llmtrace import evaluation

evaluation(
    name="relevance",
    score=0.85,  # 0-1 scale
    metadata={"criteria": "topical relevance"}
)
```

### Binary

Pass/fail evaluations:

```python
evaluation(
    name="contains-answer",
    passed=True,
    metadata={"expected": "42", "actual": "The answer is 42"}
)
```

### Categorical

Multi-class evaluations:

```python
evaluation(
    name="response-quality",
    category="good",  # "poor", "fair", "good", "excellent"
    metadata={"rubric": "internal-quality-v2"}
)
```

## Built-in Evaluators

### Similarity

```python
from llmtrace.evaluators import similarity_score

score = similarity_score(
    actual="Paris is the capital of France",
    expected="The capital of France is Paris"
)
# Returns ~0.9 (semantic similarity)
```

### Factuality

```python
from llmtrace.evaluators import factuality_score

score = factuality_score(
    response="Paris has a population of 2 million",
    context="Paris's population is approximately 2.1 million"
)
# Returns score based on factual accuracy
```

### Toxicity

```python
from llmtrace.evaluators import toxicity_score

score = toxicity_score(response)
# Returns 0 (safe) to 1 (toxic)
```

### Coherence

```python
from llmtrace.evaluators import coherence_score

score = coherence_score(response)
# Returns 0 (incoherent) to 1 (coherent)
```

## LLM-as-Judge

Use LLMs to evaluate outputs:

```python
from llmtrace.evaluators import LLMJudge

judge = LLMJudge(
    model="gpt-4",
    criteria="Evaluate if the response is helpful, accurate, and concise.",
    scoring="1-5"
)

result = judge.evaluate(
    input=question,
    output=response
)

evaluation(
    name="llm-judge",
    score=result.score / 5,  # Normalize to 0-1
    metadata={
        "reasoning": result.reasoning,
        "model": "gpt-4"
    }
)
```

### Custom Rubric

```python
judge = LLMJudge(
    model="gpt-4",
    rubric="""
    Score the response on:
    1. Accuracy (0-5): Is the information correct?
    2. Helpfulness (0-5): Does it answer the question?
    3. Clarity (0-5): Is it easy to understand?

    Provide a score and reasoning for each.
    """
)
```

## Evaluation Datasets

### Define Dataset

```python
from llmtrace.evaluators import EvaluationDataset

dataset = EvaluationDataset([
    {
        "input": "What is the capital of France?",
        "expected": "Paris",
        "metadata": {"category": "geography"}
    },
    {
        "input": "What is 2+2?",
        "expected": "4",
        "metadata": {"category": "math"}
    }
])
```

### Run Evaluation

```python
from llmtrace.evaluators import run_evaluation

results = run_evaluation(
    dataset=dataset,
    function=my_agent,
    evaluators=[
        similarity_score,
        factuality_score
    ]
)

print(f"Average similarity: {results.scores['similarity'].mean():.2f}")
print(f"Average factuality: {results.scores['factuality'].mean():.2f}")
```

### From File

```python
# Load from CSV
dataset = EvaluationDataset.from_csv("eval_data.csv")

# Load from JSON
dataset = EvaluationDataset.from_json("eval_data.json")
```

## Comparison Experiments

### A/B Test Models

```python
from llmtrace.evaluators import compare

results = compare(
    dataset=dataset,
    variants={
        "gpt-4": lambda x: run_with_model(x, "gpt-4"),
        "gpt-3.5": lambda x: run_with_model(x, "gpt-3.5-turbo")
    },
    evaluators=[similarity_score, factuality_score]
)

print(results.summary())
# Model      | Similarity | Factuality | Latency | Cost
# gpt-4      | 0.92       | 0.95       | 2.3s    | $0.05
# gpt-3.5    | 0.85       | 0.88       | 0.8s    | $0.002
```

### Prompt Variants

```python
prompts = {
    "v1": "Answer the question: {question}",
    "v2": "You are an expert. Answer: {question}",
    "v3": "Think step by step and answer: {question}"
}

results = compare(
    dataset=dataset,
    variants={
        name: lambda x, p=prompt: run_with_prompt(x, p)
        for name, prompt in prompts.items()
    },
    evaluators=[quality_score]
)
```

## Continuous Evaluation

### CI Integration

```yaml
# .github/workflows/eval.yml
name: Evaluations

on:
  pull_request:
    paths:
      - 'prompts/**'
      - 'agents/**'

jobs:
  evaluate:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v3

      - name: Run Evaluations
        run: |
          python -m llmtrace.eval \
            --dataset eval_data.json \
            --threshold 0.9

      - name: Comment Results
        uses: actions/github-script@v6
        with:
          script: |
            // Post results as PR comment
```

### Regression Detection

```python
from llmtrace.evaluators import detect_regression

baseline = get_baseline_metrics("main")
current = run_evaluation(dataset, my_agent, evaluators)

regression = detect_regression(
    baseline=baseline,
    current=current,
    threshold=0.05  # 5% drop is regression
)

if regression:
    print(f"Regression detected in: {regression.metrics}")
    raise Exception("Quality regression!")
```

## Viewing Results

### Dashboard

The UI shows evaluation metrics:

- **Score Distribution** - Histogram of scores
- **Trend Over Time** - Score changes
- **By Category** - Breakdown by metadata
- **Failed Cases** - Low-scoring examples

### Trace Integration

Evaluations appear in trace details:

```
Trace: qa-agent
├── GENERATION: gpt-4
│   └── Output: "Paris is the capital..."
└── EVALUATION: answer-quality
    ├── Score: 0.95
    └── Metadata: {...}
```

### Query Evaluations

```python
from llmtrace import query_evaluations

evals = query_evaluations(
    trace_name="qa-agent",
    evaluation_name="answer-quality",
    start_time=datetime.now() - timedelta(days=7)
)

print(f"Average score: {evals.mean_score:.2f}")
print(f"Pass rate: {evals.pass_rate:.1%}")
```

## Custom Evaluators

### Function Evaluator

```python
from llmtrace.evaluators import register_evaluator

@register_evaluator("custom-metric")
def my_evaluator(input: str, output: str, expected: str) -> float:
    """Custom evaluation logic."""
    score = calculate_score(input, output, expected)
    return score  # 0-1

# Use it
run_evaluation(
    dataset=dataset,
    function=my_agent,
    evaluators=["custom-metric"]
)
```

### Composite Evaluator

```python
from llmtrace.evaluators import CompositeEvaluator

evaluator = CompositeEvaluator(
    components=[
        ("relevance", relevance_score, 0.4),
        ("accuracy", accuracy_score, 0.4),
        ("fluency", fluency_score, 0.2)
    ]
)

score = evaluator(input, output, expected)
# Weighted average of component scores
```

## Best Practices

### 1. Start Simple

Begin with basic metrics:

```python
# Start with similarity
evaluation(name="similarity", score=similarity_score(actual, expected))

# Add more as needed
evaluation(name="toxicity", score=toxicity_score(actual))
```

### 2. Use Representative Data

```python
dataset = EvaluationDataset.from_production(
    trace_name="qa-agent",
    sample_size=100,
    stratify_by="category"
)
```

### 3. Track Over Time

```python
# Tag evaluations with version
evaluation(
    name="quality",
    score=score,
    metadata={
        "model_version": "v2.1",
        "prompt_version": "p3"
    }
)
```

### 4. Automate

```python
# Add to post-deploy hook
@on_deploy
def evaluate_after_deploy():
    results = run_evaluation(dataset, my_agent, evaluators)
    if results.mean_score < 0.9:
        rollback()
```

## Next Steps

- [Live Debugging](live-debugging.md) - Debug low-scoring traces
- [Cost Tracking](cost-tracking.md) - Balance quality and cost
- [Python SDK](../sdk/python.md) - Full API reference
