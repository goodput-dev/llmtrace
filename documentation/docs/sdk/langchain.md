# LangChain Integration

Automatically trace LangChain chains, agents, and tools with comprehensive observability.

## Installation

```bash
pip install llmtrace[langchain]
```

## Quick Start

```python
from llmtrace.integrations.langchain import LLMTraceCallbackHandler
from langchain_openai import ChatOpenAI
from langchain.chains import LLMChain
from langchain.prompts import PromptTemplate

# Create the callback handler
handler = LLMTraceCallbackHandler()

# Use it with any LangChain component
llm = ChatOpenAI(model="gpt-4", callbacks=[handler])
chain = LLMChain(llm=llm, prompt=prompt, callbacks=[handler])

result = chain.invoke({"input": "Hello!"})
```

## Callback Handler

The `LLMTraceCallbackHandler` implements LangChain's callback interface:

```python
from llmtrace.integrations.langchain import LLMTraceCallbackHandler

handler = LLMTraceCallbackHandler(
    trace_name="my-chain",           # Default trace name
    capture_input=True,              # Capture inputs
    capture_output=True,             # Capture outputs
    capture_intermediate_steps=True  # Capture agent steps
)
```

## Chains

### Simple Chain

```python
from langchain.chains import LLMChain
from langchain.prompts import PromptTemplate

prompt = PromptTemplate(
    input_variables=["topic"],
    template="Write a short poem about {topic}"
)

chain = LLMChain(
    llm=ChatOpenAI(model="gpt-4"),
    prompt=prompt,
    callbacks=[handler]
)

result = chain.invoke({"topic": "coding"})
```

Creates:

```
TRACE: my-chain
└── SPAN: LLMChain
    └── GENERATION: ChatOpenAI (gpt-4)
```

### Sequential Chain

```python
from langchain.chains import SequentialChain

chain1 = LLMChain(llm=llm, prompt=prompt1, output_key="outline")
chain2 = LLMChain(llm=llm, prompt=prompt2, output_key="article")

sequential = SequentialChain(
    chains=[chain1, chain2],
    input_variables=["topic"],
    output_variables=["outline", "article"],
    callbacks=[handler]
)

result = sequential.invoke({"topic": "AI"})
```

Creates:

```
TRACE: my-chain
└── SPAN: SequentialChain
    ├── SPAN: LLMChain (outline)
    │   └── GENERATION: ChatOpenAI
    └── SPAN: LLMChain (article)
        └── GENERATION: ChatOpenAI
```

## Agents

### ReAct Agent

```python
from langchain.agents import create_react_agent, AgentExecutor
from langchain_openai import ChatOpenAI
from langchain import hub

# Get the ReAct prompt
prompt = hub.pull("hwchase17/react")

# Define tools
tools = [search_tool, calculator_tool]

# Create agent
agent = create_react_agent(
    llm=ChatOpenAI(model="gpt-4"),
    tools=tools,
    prompt=prompt
)

# Create executor with handler
executor = AgentExecutor(
    agent=agent,
    tools=tools,
    callbacks=[handler],
    verbose=True
)

result = executor.invoke({"input": "What's the weather in Paris?"})
```

Creates:

```
TRACE: my-agent
└── SPAN: AgentExecutor
    ├── GENERATION: ChatOpenAI (thought)
    ├── SPAN: Tool: search_tool
    ├── GENERATION: ChatOpenAI (thought)
    ├── SPAN: Tool: calculator_tool
    └── GENERATION: ChatOpenAI (final answer)
```

### OpenAI Functions Agent

```python
from langchain.agents import create_openai_functions_agent

agent = create_openai_functions_agent(
    llm=ChatOpenAI(model="gpt-4"),
    tools=tools,
    prompt=prompt
)

executor = AgentExecutor(
    agent=agent,
    tools=tools,
    callbacks=[handler]
)
```

## Tools

Tool executions are automatically traced:

```python
from langchain.tools import tool

@tool
def search_database(query: str) -> str:
    """Search the database for information."""
    results = db.search(query)
    return format_results(results)

# When used in an agent, creates:
# SPAN: Tool: search_database
#   input: {"query": "..."}
#   output: "..."
```

### Custom Tool with Tracing

```python
from langchain.tools import BaseTool
from llmtrace import span

class MyTool(BaseTool):
    name = "my_tool"
    description = "Does something useful"

    def _run(self, query: str) -> str:
        with span(name="custom-processing"):
            result = process(query)
        return result
```

## Retrievers

RAG retrievers are traced:

```python
from langchain.chains import RetrievalQA
from langchain_community.vectorstores import FAISS

# Create retriever
vectorstore = FAISS.from_documents(docs, embeddings)
retriever = vectorstore.as_retriever()

# Create QA chain
qa_chain = RetrievalQA.from_chain_type(
    llm=ChatOpenAI(model="gpt-4"),
    chain_type="stuff",
    retriever=retriever,
    callbacks=[handler]
)

result = qa_chain.invoke({"query": "What is LangChain?"})
```

Creates:

```
TRACE: rag-query
└── SPAN: RetrievalQA
    ├── SPAN: Retriever
    │   └── EVENT: documents_retrieved (4 docs)
    └── SPAN: StuffDocumentsChain
        └── GENERATION: ChatOpenAI
```

## LCEL (LangChain Expression Language)

LCEL chains are supported:

```python
from langchain_core.output_parsers import StrOutputParser
from langchain_core.prompts import ChatPromptTemplate

prompt = ChatPromptTemplate.from_messages([
    ("system", "You are a helpful assistant."),
    ("human", "{input}")
])

chain = prompt | llm | StrOutputParser()

# Wrap with tracing
chain = chain.with_config(callbacks=[handler])

result = chain.invoke({"input": "Hello!"})
```

## Streaming

Streaming is fully supported:

```python
from llmtrace import trace

@trace(name="streaming-chain")
def stream_response(query: str):
    for chunk in chain.stream({"input": query}):
        print(chunk, end="", flush=True)
```

## Custom Trace Names

### Per-Invocation

```python
handler = LLMTraceCallbackHandler(trace_name="customer-query")

# Or dynamically
handler.set_trace_name(f"query-{query_id}")
result = chain.invoke({"input": query})
```

### With Context

```python
from llmtrace import trace

@trace(name="customer-support", user_id=user_id)
def handle_query(query: str):
    # LangChain calls are nested under this trace
    return chain.invoke({"input": query})
```

## Captured Metrics

For each LangChain run:

| Metric | Description |
|--------|-------------|
| `chain_type` | Type of chain/agent |
| `llm_calls` | Number of LLM invocations |
| `tool_calls` | Number of tool uses |
| `tokens` | Total token usage |
| `cost` | Estimated cost |
| `latency` | Total execution time |
| `intermediate_steps` | Agent reasoning steps |

## Configuration

### Selective Capture

```python
handler = LLMTraceCallbackHandler(
    capture_input=True,
    capture_output=True,
    capture_intermediate_steps=True,  # Agent steps
    capture_prompts=True,             # Full prompts
    capture_retriever_docs=False      # Skip document content
)
```

### With LLMTrace Configuration

```python
from llmtrace import configure

configure(
    host="localhost",
    port=8080,
    project_id="langchain-app"
)

handler = LLMTraceCallbackHandler()
```

## Multiple Chains

Use separate handlers or configure trace names:

```python
# Separate handlers
classify_handler = LLMTraceCallbackHandler(trace_name="classify")
respond_handler = LLMTraceCallbackHandler(trace_name="respond")

# Or use with trace decorator
@trace(name="multi-chain-workflow")
def workflow(query: str):
    intent = classify_chain.invoke({"input": query})
    response = respond_chain.invoke({"intent": intent, "query": query})
    return response
```

## Error Handling

Errors are automatically captured:

```python
try:
    result = chain.invoke({"input": query})
except Exception as e:
    # Error is captured in the trace
    # - error type
    # - error message
    # - stack trace
    # - failing component
    raise
```

## Metadata and Tags

```python
handler = LLMTraceCallbackHandler(
    metadata={
        "version": "2.0",
        "experiment": "new-prompt"
    },
    tags=["production", "gpt-4"]
)
```

## Global Handler

Set a default handler for all LangChain calls:

```python
from langchain_core.callbacks import set_handler

handler = LLMTraceCallbackHandler()
set_handler(handler)

# All chains now use this handler automatically
result = chain.invoke({"input": "Hello!"})
```

## Privacy

### Disable Content Capture

```python
handler = LLMTraceCallbackHandler(
    capture_input=False,
    capture_output=False
)
```

### Redaction

```python
from llmtrace.integrations.langchain import configure_redaction

configure_redaction(
    redact_patterns=[
        r'\b\d{16}\b',  # Credit card numbers
    ]
)
```

## Troubleshooting

### Traces Not Appearing

1. Ensure handler is passed to all components
2. Check callback propagation in chains
3. Enable debug mode:

```python
handler = LLMTraceCallbackHandler(debug=True)
```

### Missing Tool Traces

Ensure tools are properly configured:

```python
# Tools should be in the callbacks list
executor = AgentExecutor(
    agent=agent,
    tools=tools,
    callbacks=[handler],  # Applies to all tools
)
```

## Next Steps

- [Python SDK](python.md) - Core SDK documentation
- [Evaluations](../guides/evaluations.md) - Evaluate LangChain outputs
- [Cost Tracking](../guides/cost-tracking.md) - Track LangChain costs
