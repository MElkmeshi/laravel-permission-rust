//! Request-local authentication and authorization boundaries.
use crate::{Error, Principal, Result};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct Authenticated {
    pub model_type: String,
    pub principal: Principal,
}

pub trait UserProvider: Send + Sync {
    fn find(&self, model_type: &str, id: &str, guard: &str) -> Result<Option<Authenticated>>;
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GuardDefinition {
    pub name: String,
    pub model_type: String,
}

pub trait Authenticatable: crate::database::Model {
    const MODEL_TYPE: &'static str;
    fn guard_names(&self) -> Option<Vec<String>> {
        None
    }
    fn guard_name_property(&self) -> Option<Vec<String>> {
        None
    }
    fn default_guard_name(&self) -> Option<String> {
        None
    }
}

#[derive(Default, Clone)]
pub struct Authentication {
    guards: BTreeMap<String, Authenticated>,
    clients: BTreeMap<String, Authenticated>,
    default_guard: Option<String>,
}

impl Authentication {
    pub fn login_client(&mut self, model_type: &str, principal: Principal) {
        self.clients.insert(
            principal.guard.clone(),
            Authenticated {
                model_type: model_type.into(),
                principal,
            },
        );
    }
    pub fn client(&self, guard: &str) -> Option<&Authenticated> {
        self.clients.get(guard)
    }
    pub fn should_use(&mut self, guard: &str) {
        self.default_guard = Some(guard.into());
    }
    pub fn default_guard<'a>(&'a self, fallback: &'a str) -> &'a str {
        self.default_guard.as_deref().unwrap_or(fallback)
    }
    pub fn login(&mut self, model_type: &str, principal: Principal) {
        self.guards.insert(
            principal.guard.clone(),
            Authenticated {
                model_type: model_type.into(),
                principal,
            },
        );
    }
    pub fn user(&self, guard: &str) -> Option<&Authenticated> {
        self.guards.get(guard)
    }
    pub fn logout(&mut self, guard: &str) {
        self.guards.remove(guard);
        self.clients.remove(guard);
    }
}

#[derive(Default, Clone)]
pub struct Request {
    pub auth: Authentication,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: String,
}

pub trait Middleware: Send + Sync {
    fn handle(
        &self,
        request: &Request,
        next: &dyn Fn(&Request) -> Result<Response>,
    ) -> Result<Response>;
}

pub trait ConditionalDirective: Send + Sync {
    fn evaluate(&self, request: &Request, arguments: &[String]) -> Result<bool>;
    fn evaluate_values(&self, request: &Request, arguments: &[serde_json::Value]) -> Result<bool> {
        let arguments = arguments
            .iter()
            .map(|argument| {
                argument
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| Error::Invalid("directive expects string arguments".into()))
            })
            .collect::<Result<Vec<_>>>()?;
        self.evaluate(request, &arguments)
    }
}
