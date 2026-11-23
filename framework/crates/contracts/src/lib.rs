//! Provisional package integration interfaces, independent of the stand-in runtime.
//!
//! These are local design choices, not APIs supplied or endorsed by Laravel.

pub mod database;
pub mod http;
mod key;
pub mod lifecycle;
pub mod routing;
pub mod services;
pub mod templates;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;

pub use services::{Binding, Container, Lifetime, bind, instance, resolve};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("already registered: {0}")]
    Duplicate(String),
    #[error("invalid input: {0}")]
    Invalid(String),
    #[error("service resolution failed: {0}")]
    Resolution(String),
    #[error("backend failed: {0}")]
    Backend(String),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

pub trait Config {
    fn get(&self, key: &str) -> Option<Value>;
    fn set(&mut self, key: &str, value: Value) -> Result<()>;
    /// Merge one package's top-level defaults. Application values win, including null.
    fn defaults(&mut self, namespace: &str, values: Value) -> Result<()>;
}

pub trait Runtime {
    fn config(&self) -> &dyn Config;
    fn config_mut(&mut self) -> &mut dyn Config;
    fn container(&self) -> &dyn Container;
    fn container_mut(&mut self) -> &mut dyn Container;
    fn commands(&self) -> &dyn Commands;
    fn commands_mut(&mut self) -> &mut dyn Commands;
}

pub trait ServiceProvider {
    fn register(&self, runtime: &mut dyn Runtime) -> Result<()>;
    fn boot(&self, _runtime: &mut dyn Runtime) -> Result<()> {
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct CommandOutput {
    pub exit_code: u8,
    pub stdout: String,
}

pub trait Command: Send + Sync {
    fn name(&self) -> &'static str;
    fn run(&self, runtime: &dyn Runtime, args: &[String]) -> Result<CommandOutput>;
}

pub trait Commands {
    fn register(&mut self, command: Arc<dyn Command>) -> Result<()>;
    fn find(&self, name: &str) -> Result<Arc<dyn Command>>;
    fn names(&self) -> Vec<String>;
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub name: String,
    pub payload: Value,
}

pub type Listener = Arc<dyn Fn(&Event) -> Result<()> + Send + Sync>;

/// Synchronous, ordered listeners. The first error stops dispatch.
pub trait Events {
    fn listen(&mut self, name: &str, listener: Listener);
    fn dispatch(&self, event: &Event) -> Result<()>;
}

pub trait Clock: Send + Sync {
    fn now(&self) -> std::time::Duration;
}

pub trait Cache: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<Value>>;
    /// A zero TTL expires immediately.
    fn put(&self, key: &str, value: Value, ttl: std::time::Duration) -> Result<()>;
    fn forget(&self, key: &str) -> Result<()>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Principal {
    pub id: String,
    pub guard: String,
    pub tenant: Option<String>,
}

pub trait Gate {
    fn allows(&self, principal: &Principal, ability: &str, resource: &Value) -> Result<bool>;
    fn raw_guest(&self, _ability: &str, _resource: &Value) -> Result<Option<bool>> {
        Ok(None)
    }

    /// Preserve an undecided ability for `after` callbacks. Existing boolean gates
    /// make an explicit decision; adapters with unknown abilities can return `None`.
    fn raw(&self, principal: &Principal, ability: &str, resource: &Value) -> Result<Option<bool>> {
        self.allows(principal, ability, resource).map(Some)
    }
}

pub trait Disk {
    fn put(&mut self, path: &str, bytes: &[u8]) -> Result<()>;
    fn get(&self, path: &str) -> Result<Vec<u8>>;
    fn delete(&mut self, path: &str) -> Result<()>;
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub name: String,
    pub payload: Value,
}

/// Transport only. A worker must handle, retry, and acknowledge dequeued jobs.
pub trait Queue {
    fn push(&mut self, queue: &str, job: Job) -> Result<()>;
    fn pop(&mut self, queue: &str) -> Result<Option<Job>>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub message: String,
    pub context: Value,
}

pub trait Reporter {
    fn report(&mut self, report: Report) -> Result<()>;
}

#[derive(Debug, PartialEq)]
pub struct ErrorResponse {
    pub status: u16,
    pub body: Value,
}

pub trait ExceptionRenderer {
    fn render(&self, error: &dyn std::error::Error, debug: bool) -> ErrorResponse;
}
