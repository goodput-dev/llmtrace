//! Client SDK for LLMTrace
//!
//! This module provides the client library that applications embed to send
//! traces to LLMTrace collectors (local, agent, or cloud).

pub mod client;

pub use client::LLMTraceClient;
