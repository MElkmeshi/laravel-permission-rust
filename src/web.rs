use crate::{
    Directive, MiddlewareKind, PermissionDirective, PermissionGate, PermissionMiddleware,
    PermissionRegistrar,
};
use serde_json::Value;
use spatie_laravel_contracts::{
    Gate, Principal, Result, Runtime,
    http::{Middleware, Request, Response},
    instance,
    lifecycle::{About, Lifecycle},
    resolve,
    routing::{Route, RouteGroup, Router},
    templates::Templates,
};
use std::{any::TypeId, sync::Arc};

#[derive(Clone)]
pub struct ApplicationGate(pub Arc<dyn Gate + Send + Sync>);
impl Gate for ApplicationGate {
    fn allows(&self, principal: &Principal, ability: &str, resource: &Value) -> Result<bool> {
        self.0.allows(principal, ability, resource)
    }
    fn raw(&self, principal: &Principal, ability: &str, resource: &Value) -> Result<Option<bool>> {
        self.0.raw(principal, ability, resource)
    }
    fn raw_guest(&self, ability: &str, resource: &Value) -> Result<Option<bool>> {
        self.0.raw_guest(ability, resource)
    }
}

pub struct Names(pub Vec<String>);
impl From<&str> for Names {
    fn from(name: &str) -> Self {
        Self(vec![name.into()])
    }
}
impl From<String> for Names {
    fn from(name: String) -> Self {
        Self(vec![name])
    }
}
impl<T: AsRef<str>, const N: usize> From<[T; N]> for Names {
    fn from(names: [T; N]) -> Self {
        Self(names.into_iter().map(|name| name.as_ref().into()).collect())
    }
}
impl<T: AsRef<str>> From<Vec<T>> for Names {
    fn from(names: Vec<T>) -> Self {
        Self(names.into_iter().map(|name| name.as_ref().into()).collect())
    }
}

pub trait PermissionRouteExt: Sized {
    fn append(self, middleware: Vec<String>) -> Self;
    fn role(self, roles: impl Into<Names>) -> Self {
        self.append(vec![format!("role:{}", roles.into().0.join("|"))])
    }
    fn permission(self, permissions: impl Into<Names>) -> Self {
        self.append(vec![format!(
            "permission:{}",
            permissions.into().0.join("|")
        )])
    }
    fn role_or_permission(self, names: impl Into<Names>) -> Self {
        self.append(vec![format!(
            "role_or_permission:{}",
            names.into().0.join("|")
        )])
    }
    fn can_any(self, permissions: impl Into<Names>) -> Self {
        self.permission(permissions)
    }
    fn can_all(self, permissions: impl Into<Names>) -> Self {
        self.append(
            permissions
                .into()
                .0
                .into_iter()
                .map(|permission| format!("permission:{permission}"))
                .collect(),
        )
    }
}
impl PermissionRouteExt for Route {
    fn append(mut self, middleware: Vec<String>) -> Self {
        self.middleware.extend(middleware);
        self
    }
}
impl PermissionRouteExt for RouteGroup {
    fn append(mut self, middleware: Vec<String>) -> Self {
        self.middleware.extend(middleware);
        self
    }
}

struct Authenticate {
    guards: Vec<String>,
}
impl Middleware for Authenticate {
    fn handle(
        &self,
        request: &Request,
        next: &dyn Fn(&Request) -> Result<Response>,
    ) -> Result<Response> {
        for guard in &self.guards {
            if request.auth.user(guard).is_some() {
                let mut request = request.clone();
                request.auth.should_use(guard);
                return next(&request);
            }
        }
        Ok(Response {
            status: 401,
            body: "Unauthenticated.".into(),
        })
    }
}

pub(crate) fn register(
    runtime: &mut dyn Runtime,
    registrar: Arc<PermissionRegistrar>,
) -> Result<()> {
    if !runtime.container().contains(TypeId::of::<About>()) {
        instance(runtime.container_mut(), About::default())?;
    }
    if !runtime.container().contains(TypeId::of::<Lifecycle>()) {
        instance(runtime.container_mut(), Lifecycle::default())?;
    }
    let config = registrar.config();
    let mut features = Vec::new();
    for (name, enabled) in [
        ("Teams", config.teams),
        ("Wildcard-Permissions", config.enable_wildcard_permission),
        ("Octane-Listener", config.register_octane_reset_listener),
        ("Passport", config.use_passport_client_credentials),
    ] {
        if enabled {
            features.push(name);
        }
    }
    if features.is_empty() {
        features.push("Default");
    }
    resolve::<About>(runtime.container())?.add("Spatie Permissions", serde_json::json!({"Features Enabled": features.join(", "), "Version": env!("CARGO_PKG_VERSION")}))?;
    if config.register_octane_reset_listener {
        let registrar = registrar.clone();
        resolve::<Lifecycle>(runtime.container())?.on_terminated(Arc::new(move || {
            registrar
                .forget_cached_permissions()
                .map_err(|error| spatie_laravel_contracts::Error::Backend(error.to_string()))
        }))?;
    }
    if !runtime.container().contains(TypeId::of::<Router>()) {
        instance(runtime.container_mut(), Router::default())?;
    }
    if !runtime.container().contains(TypeId::of::<Templates>()) {
        instance(runtime.container_mut(), Templates::default())?;
    }
    let router = resolve::<Router>(runtime.container())?;
    let gate = resolve::<PermissionGate>(runtime.container())?;
    for (alias, kind) in [
        ("role", MiddlewareKind::Role),
        ("permission", MiddlewareKind::Permission),
        ("role_or_permission", MiddlewareKind::RoleOrPermission),
        ("can", MiddlewareKind::Permission),
    ] {
        if router.has_alias(alias)? {
            continue;
        }
        let registrar = registrar.clone();
        let gate = gate.clone();
        router.alias(
            alias,
            Arc::new(move |arguments| {
                let (names, guard) = arguments
                    .split_once(',')
                    .map(|(names, guard)| (names, Some(guard)))
                    .unwrap_or((arguments, None));
                Ok(Arc::new(
                    PermissionMiddleware::using(
                        registrar.clone(),
                        gate.clone(),
                        kind,
                        names,
                        guard,
                    )
                    .map_err(|error| spatie_laravel_contracts::Error::Invalid(error.to_string()))?,
                ))
            }),
        )?;
    }
    let default_guard = registrar.config().default_guard.clone();
    if !router.has_alias("auth")? {
        router.alias(
            "auth",
            Arc::new(move |arguments| {
                Ok(Arc::new(Authenticate {
                    guards: if arguments.is_empty() {
                        vec![default_guard.clone()]
                    } else {
                        arguments.split(',').map(str::to_owned).collect()
                    },
                }))
            }),
        )?;
    }
    let templates = resolve::<Templates>(runtime.container())?;
    for (name, directive) in [
        ("role", Directive::Role),
        ("hasrole", Directive::HasRole),
        ("hasanyrole", Directive::HasAnyRole),
        ("hasallroles", Directive::HasAllRoles),
        ("hasexactroles", Directive::HasExactRoles),
        ("unlessrole", Directive::UnlessRole),
        ("haspermission", Directive::HasPermission),
        ("can", Directive::Can),
        ("cannot", Directive::Cannot),
        ("canany", Directive::CanAny),
        ("guest", Directive::Guest),
    ] {
        templates.register(
            name,
            Arc::new(PermissionDirective {
                directive,
                registrar: registrar.clone(),
                gate: gate.clone(),
                guard: registrar.config().default_guard.clone(),
            }),
        )?;
    }
    Ok(())
}
