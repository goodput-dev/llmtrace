from setuptools import setup, find_packages

setup(
    name="llmtrace",
    version="0.1.0",
    packages=find_packages(),
    install_requires=[
        "websocket-client>=1.0.0",
    ],
    license="Apache-2.0",
    python_requires=">=3.8",
    author="Goodput",
    description="Python shim for LLMTrace observability with debug support",
    long_description=open("README.md").read() if __file__ else "",
    long_description_content_type="text/markdown",
    url="https://github.com/goodput-dev/llmtrace",
    classifiers=[
        "Development Status :: 3 - Alpha",
        "Intended Audience :: Developers",
        "License :: OSI Approved :: Apache Software License",
        "Programming Language :: Python :: 3",
        "Programming Language :: Python :: 3.8",
        "Programming Language :: Python :: 3.9",
        "Programming Language :: Python :: 3.10",
        "Programming Language :: Python :: 3.11",
    ],
)
