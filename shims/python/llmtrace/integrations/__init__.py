"""
Auto-instrumentation for popular LLM SDKs.

Supports:
- OpenAI
- Anthropic
- LangChain
- LlamaIndex
- Langfuse (drop-in replacement)
"""

from .openai import patch_openai, unpatch_openai
from .anthropic import patch_anthropic, unpatch_anthropic
from .langchain import patch_langchain, unpatch_langchain
from .langfuse_compat import LangfuseCompat

__all__ = [
    'patch_openai',
    'unpatch_openai',
    'patch_anthropic',
    'unpatch_anthropic',
    'patch_langchain',
    'unpatch_langchain',
    'LangfuseCompat',
]
