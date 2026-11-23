use serde::{Deserialize, Serialize};
use spatie_laravel_contracts::database::{Attributes, Column, KeyType};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ColumnNames {
    pub role_primary_key: String,
    pub permission_primary_key: String,
    pub role_pivot_key: String,
    pub permission_pivot_key: String,
    pub model_morph_key: String,
    pub model_type: String,
    pub team_foreign_key: String,
    pub name: String,
    pub guard_name: String,
}

impl Default for ColumnNames {
    fn default() -> Self {
        Self {
            role_primary_key: "id".into(),
            permission_primary_key: "id".into(),
            role_pivot_key: "role_id".into(),
            permission_pivot_key: "permission_id".into(),
            model_morph_key: "model_id".into(),
            model_type: "model_type".into(),
            team_foreign_key: "team_id".into(),
            name: "name".into(),
            guard_name: "guard_name".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelOptions {
    pub key_type: KeyType,
    pub timestamps: bool,
    pub soft_deletes: bool,
    pub columns: Vec<Column>,
    pub defaults: Attributes,
    pub scope: Attributes,
}

impl Default for ModelOptions {
    fn default() -> Self {
        Self {
            key_type: KeyType::Integer,
            timestamps: true,
            soft_deletes: false,
            columns: vec![],
            defaults: Attributes::new(),
            scope: Attributes::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TableNames {
    pub roles: String,
    pub permissions: String,
    pub model_has_roles: String,
    pub model_has_permissions: String,
    pub role_has_permissions: String,
    pub cache_versions: String,
}

impl Default for TableNames {
    fn default() -> Self {
        Self {
            roles: "roles".into(),
            permissions: "permissions".into(),
            model_has_roles: "model_has_roles".into(),
            model_has_permissions: "model_has_permissions".into(),
            role_has_permissions: "role_has_permissions".into(),
            cache_versions: "permission_cache_versions".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PermissionConfig {
    pub default_guard: String,
    pub default_model: Option<String>,
    pub guards: Vec<spatie_laravel_contracts::http::GuardDefinition>,
    pub teams: bool,
    pub enable_wildcard_permission: bool,
    pub events_enabled: bool,
    pub register_permission_check_method: bool,
    pub register_octane_reset_listener: bool,
    pub use_passport_client_credentials: bool,
    pub cache_key: String,
    pub cache_expiration: Duration,
    pub table_names: TableNames,
    pub column_names: ColumnNames,
    pub role_model: ModelOptions,
    pub permission_model: ModelOptions,
    pub pivot_timestamps: bool,
}

impl Default for PermissionConfig {
    fn default() -> Self {
        Self {
            default_guard: "web".into(),
            default_model: None,
            guards: vec![],
            teams: false,
            enable_wildcard_permission: false,
            events_enabled: false,
            register_permission_check_method: true,
            register_octane_reset_listener: false,
            use_passport_client_credentials: false,
            cache_key: "spatie.permission.cache".into(),
            cache_expiration: Duration::from_secs(86_400),
            table_names: TableNames::default(),
            column_names: ColumnNames::default(),
            role_model: ModelOptions::default(),
            permission_model: ModelOptions::default(),
            pivot_timestamps: false,
        }
    }
}
