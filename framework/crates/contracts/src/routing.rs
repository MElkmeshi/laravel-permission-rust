use crate::{
    Error, Result,
    http::{Middleware, Request, Response},
};
use std::{
    collections::BTreeMap,
    sync::{Arc, RwLock},
};

pub type Handler = Arc<dyn Fn(&Request) -> Result<Response> + Send + Sync>;
pub type MiddlewareFactory = Arc<dyn Fn(&str) -> Result<Arc<dyn Middleware>> + Send + Sync>;

#[derive(Clone)]
pub struct Route {
    pub method: String,
    pub path: String,
    pub middleware: Vec<String>,
    pub handler: Handler,
}

impl Route {
    pub fn get(
        path: &str,
        handler: impl Fn(&Request) -> Result<Response> + Send + Sync + 'static,
    ) -> Self {
        Self {
            method: "GET".into(),
            path: path.into(),
            middleware: Vec::new(),
            handler: Arc::new(handler),
        }
    }
    pub fn patch(
        path: &str,
        handler: impl Fn(&Request) -> Result<Response> + Send + Sync + 'static,
    ) -> Self {
        Self {
            method: "PATCH".into(),
            ..Self::get(path, handler)
        }
    }
    pub fn delete(
        path: &str,
        handler: impl Fn(&Request) -> Result<Response> + Send + Sync + 'static,
    ) -> Self {
        Self {
            method: "DELETE".into(),
            ..Self::get(path, handler)
        }
    }
    pub fn middleware(mut self, middleware: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.middleware
            .extend(middleware.into_iter().map(Into::into));
        self
    }
    pub fn controller<C: HasMiddleware>(mut self, action: &str) -> Self {
        self.middleware.extend(
            C::middleware()
                .into_iter()
                .filter(|middleware| middleware.applies(action))
                .map(|middleware| middleware.name),
        );
        self
    }
}

#[derive(Default, Clone)]
pub struct RouteGroup {
    pub prefix: String,
    pub middleware: Vec<String>,
}

impl RouteGroup {
    pub fn prefix(mut self, prefix: &str) -> Self {
        self.prefix = prefix.trim_matches('/').into();
        self
    }
    pub fn middleware(mut self, middleware: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.middleware = middleware.into_iter().map(Into::into).collect();
        self
    }
    pub fn group(&self, router: &Router, routes: impl IntoIterator<Item = Route>) -> Result<()> {
        for mut route in routes {
            route.path = format!("/{}/{}", self.prefix, route.path.trim_start_matches('/'))
                .replace("//", "/");
            route.middleware.splice(0..0, self.middleware.clone());
            router.add(route)?;
        }
        Ok(())
    }
}

pub struct ControllerMiddleware {
    pub name: String,
    pub only: Vec<String>,
    pub except: Vec<String>,
}
impl ControllerMiddleware {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            only: Vec::new(),
            except: Vec::new(),
        }
    }
    pub fn only(mut self, actions: &[&str]) -> Self {
        self.only = actions.iter().map(|action| (*action).into()).collect();
        self
    }
    pub fn except(mut self, actions: &[&str]) -> Self {
        self.except = actions.iter().map(|action| (*action).into()).collect();
        self
    }
    fn applies(&self, action: &str) -> bool {
        (self.only.is_empty() || self.only.iter().any(|only| only == action))
            && !self.except.iter().any(|except| except == action)
    }
}
pub trait HasMiddleware {
    fn middleware() -> Vec<ControllerMiddleware>;
}

#[derive(Default)]
struct Routes {
    routes: Vec<Route>,
    aliases: BTreeMap<String, MiddlewareFactory>,
    priority: Vec<String>,
}

#[derive(Default)]
pub struct Router(RwLock<Routes>);
impl Router {
    pub fn has_alias(&self, name: &str) -> Result<bool> {
        Ok(self
            .0
            .read()
            .map_err(|_| Error::Backend("router lock poisoned".into()))?
            .aliases
            .contains_key(name))
    }
    pub fn alias(&self, name: &str, factory: MiddlewareFactory) -> Result<()> {
        let mut routes = self
            .0
            .write()
            .map_err(|_| Error::Backend("router lock poisoned".into()))?;
        if routes.aliases.contains_key(name) {
            return Err(Error::Duplicate(name.into()));
        }
        routes.aliases.insert(name.into(), factory);
        Ok(())
    }
    pub fn priority(&self, names: &[&str]) -> Result<()> {
        self.0
            .write()
            .map_err(|_| Error::Backend("router lock poisoned".into()))?
            .priority = names.iter().map(|name| (*name).into()).collect();
        Ok(())
    }
    pub fn add(&self, route: Route) -> Result<()> {
        let mut routes = self
            .0
            .write()
            .map_err(|_| Error::Backend("router lock poisoned".into()))?;
        if routes
            .routes
            .iter()
            .any(|existing| existing.method == route.method && existing.path == route.path)
        {
            return Err(Error::Duplicate(route.path));
        }
        routes.routes.push(route);
        Ok(())
    }
    pub fn dispatch(&self, method: &str, path: &str, request: &Request) -> Result<Response> {
        let routes = self
            .0
            .read()
            .map_err(|_| Error::Backend("router lock poisoned".into()))?;
        let matches = |pattern: &str| {
            let a = pattern.trim_matches('/').split('/').collect::<Vec<_>>();
            let b = path
                .split('?')
                .next()
                .unwrap_or(path)
                .trim_matches('/')
                .split('/')
                .collect::<Vec<_>>();
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|(a, b)| *a == b || (a.starts_with('{') && a.ends_with('}')))
        };
        let Some(route) = routes
            .routes
            .iter()
            .find(|route| route.method == method && matches(&route.path))
        else {
            return Ok(Response {
                status: 404,
                body: "Not Found".into(),
            });
        };
        let mut names = route.middleware.clone();
        names.sort_by_key(|name| {
            routes
                .priority
                .iter()
                .position(|priority| priority == name.split(':').next().unwrap_or(name))
                .unwrap_or(usize::MAX)
        });
        let middleware = names
            .iter()
            .map(|name| {
                let (alias, arguments) = name.split_once(':').unwrap_or((name, ""));
                routes
                    .aliases
                    .get(alias)
                    .ok_or_else(|| Error::NotFound(format!("middleware {alias}")))?(
                    arguments
                )
            })
            .collect::<Result<Vec<_>>>()?;
        let handler = route.handler.clone();
        drop(routes);
        fn next(
            middleware: &[Arc<dyn Middleware>],
            handler: &Handler,
            request: &Request,
        ) -> Result<Response> {
            match middleware.split_first() {
                Some((first, rest)) => {
                    first.handle(request, &|request| next(rest, handler, request))
                }
                None => handler(request),
            }
        }
        next(&middleware, &handler, request)
    }
}
