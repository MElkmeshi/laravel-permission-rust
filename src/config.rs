use crate::{Wildcard, WildcardPermission};
use laravel::config::Env;
use std::{sync::Arc, time::Duration};

/// Typed application configuration. Model selection belongs to `Registrar<R>`.
#[derive(Debug, Clone)]
pub struct PermissionConfig {
    /// Namespace used by `Registrar::for_model` and commands without a guard argument.
    pub default_guard: String,
    /// Enable team-scoped authorization contexts. Disabled by default.
    pub teams: bool,
    /// Interpret permission names using the configured wildcard matcher.
    pub enable_wildcard_permission: bool,
    /// Dispatch assignment deltas after the surrounding transaction commits.
    pub events_enabled: bool,
    /// Reveal required permission names in middleware denials. Disabled by default.
    pub display_permission_in_exception: bool,
    /// Reveal required role names in middleware denials. Disabled by default.
    pub display_role_in_exception: bool,
    /// Namespace this key per application/database when sharing a cache store.
    pub cache_key: String,
    /// Catalog lifetime, one day by default. Authorization decisions are never cached.
    pub cache_expiration: Duration,
    /// `None` selects the application's default Laravel cache store.
    pub cache_store: Option<String>,
    /// Override wildcard interpretation without replacing authorization or persistence.
    pub wildcard: Arc<dyn Wildcard>,
}

/// PHP laravel-permission's cache, for applications that share grants with a PHP app.
#[derive(Debug, Clone)]
#[must_use]
pub struct PhpPermissionCache {
    key: String,
    store: Option<String>,
    prefix: Option<String>,
}

impl Default for PhpPermissionCache {
    fn default() -> Self {
        Self {
            key: "spatie.permission.cache".into(),
            store: None,
            prefix: None,
        }
    }
}

impl PhpPermissionCache {
    /// PHP's default key, `spatie.permission.cache`, in the application's default store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Match PHP's `permission.cache.key`.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    /// Select the Laravel store sharing PHP's `permission.cache.store`; `default` uses the default.
    pub fn store(mut self, store: impl Into<String>) -> Self {
        self.store = Some(store.into());
        self
    }

    /// Forget PHP's exact key, `prefix` followed by the key, instead of prefixing the key with this
    /// application's `CACHE_PREFIX`. Use PHP's `cache.prefix`; for Redis, put the Redis
    /// connection's `options.prefix` before it. Database and Redis stores support this.
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }

    /// Enabled by `PERMISSION_PHP_CACHE_STORE`; `PERMISSION_PHP_CACHE_KEY` overrides the key and
    /// `PERMISSION_PHP_CACHE_PREFIX` sets [`prefix`](Self::prefix).
    pub fn from_env(env: &Env) -> Option<Self> {
        let mut cache = Self::new().store(env.get::<String>("PERMISSION_PHP_CACHE_STORE")?);
        if let Some(key) = env.get::<String>("PERMISSION_PHP_CACHE_KEY") {
            cache = cache.key(key);
        }
        if let Some(prefix) = env.get::<String>("PERMISSION_PHP_CACHE_PREFIX") {
            cache = cache.prefix(prefix);
        }
        Some(cache)
    }

    pub(crate) fn key_name(&self) -> &str {
        &self.key
    }

    pub(crate) fn store_name(&self) -> Option<&str> {
        self.store.as_deref()
    }

    pub(crate) fn prefixed_key(&self) -> Option<String> {
        self.prefix
            .as_deref()
            .map(|prefix| format!("{prefix}{}", self.key))
    }
}

impl Default for PermissionConfig {
    fn default() -> Self {
        Self {
            default_guard: "web".into(),
            teams: false,
            enable_wildcard_permission: false,
            events_enabled: false,
            display_permission_in_exception: false,
            display_role_in_exception: false,
            cache_key: "spatie.permission.names".into(),
            cache_expiration: Duration::from_secs(86400),
            cache_store: None,
            wildcard: Arc::new(WildcardPermission),
        }
    }
}

impl PermissionConfig {
    /// Read through Laravel's environment parser, including startup validation.
    pub fn from_env(env: &Env) -> Self {
        let defaults = Self::default();
        Self {
            default_guard: env
                .get("PERMISSION_GUARD")
                .unwrap_or(defaults.default_guard),
            teams: env.get("PERMISSION_TEAMS").unwrap_or(defaults.teams),
            enable_wildcard_permission: env
                .get("PERMISSION_WILDCARD")
                .unwrap_or(defaults.enable_wildcard_permission),
            events_enabled: env
                .get("PERMISSION_EVENTS")
                .unwrap_or(defaults.events_enabled),
            display_permission_in_exception: env
                .get("PERMISSION_DISPLAY_PERMISSION")
                .unwrap_or(defaults.display_permission_in_exception),
            display_role_in_exception: env
                .get("PERMISSION_DISPLAY_ROLE")
                .unwrap_or(defaults.display_role_in_exception),
            cache_key: env
                .get("PERMISSION_CACHE_KEY")
                .unwrap_or(defaults.cache_key),
            cache_expiration: Duration::from_secs(
                env.get("PERMISSION_CACHE_SECONDS")
                    .unwrap_or(defaults.cache_expiration.as_secs()),
            ),
            cache_store: env.get("PERMISSION_CACHE_STORE"),
            wildcard: defaults.wildcard,
        }
    }
}
