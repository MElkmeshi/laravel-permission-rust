//! Associate users with roles and permissions.
//!
//! Persistence and integration use package-facing framework contracts.
mod auth;
mod config;
mod error;
mod integration;
mod models;
mod observers;
mod permission;
mod records;
mod registrar;
mod schema;
mod scopes;
mod storage;
mod user;
mod web;
mod wildcard;

pub use config::{ColumnNames, ModelOptions, PermissionConfig, TableNames};
pub use error::{Error, Result};
pub use integration::{
    After, Before, Directive, MiddlewareKind, PermissionDirective, PermissionGate,
    PermissionMiddleware, PermissionServiceProvider,
};
pub use models::{Identifier, Permission, Role, Subject};
pub use permission::{PermissionRoles, PermissionRolesHandle};
pub use records::{PermissionModel, RoleModel};
pub use registrar::{PermissionRegistrar, Registrar};
pub use schema::{AddTeamsFields, CreatePermissionTables};
pub use scopes::{ModelRelations, Scope};
pub use spatie_framework_macros::controller;
pub use spatie_laravel_contracts::database::{Key, KeyType, Ulid, Uuid};
pub use spatie_laravel_contracts::http::{Authenticatable, GuardDefinition};
pub use user::{RolePermissions, RolePermissionsHandle, User, UserHandle};
pub use web::{ApplicationGate, Names, PermissionRouteExt};
pub use wildcard::{Wildcard, WildcardPermission};

#[cfg(doctest)]
mod documentation {
    macro_rules! page {
        ($name:ident, $path:literal) => {
            #[doc = include_str!($path)]
            mod $name {}
        };
    }
    page!(readme, "../README.md");
    page!(introduction, "../docs/introduction.md");
    page!(prerequisites, "../docs/prerequisites.md");
    page!(installation, "../docs/installation-laravel.md");
    page!(basic_usage, "../docs/basic-usage/basic-usage.md");
    page!(
        direct_permissions,
        "../docs/basic-usage/direct-permissions.md"
    );
    page!(role_permissions, "../docs/basic-usage/role-permissions.md");
    page!(guards, "../docs/basic-usage/multiple-guards.md");
    page!(teams, "../docs/basic-usage/teams-permissions.md");
    page!(wildcards, "../docs/basic-usage/wildcard-permissions.md");
    page!(directives, "../docs/basic-usage/blade-directives.md");
    page!(super_admin, "../docs/basic-usage/super-admin.md");
    page!(commands, "../docs/basic-usage/artisan.md");
    page!(enums, "../docs/basic-usage/enums.md");
    page!(middleware, "../docs/basic-usage/middleware.md");
    page!(passport, "../docs/basic-usage/passport.md");
    page!(demo, "../docs/basic-usage/new-app.md");
    page!(testing, "../docs/advanced-usage/testing.md");
    page!(seeding, "../docs/advanced-usage/seeding.md");
    page!(errors, "../docs/advanced-usage/exceptions.md");
    page!(extending, "../docs/advanced-usage/extending.md");
    page!(cache, "../docs/advanced-usage/cache.md");
    page!(
        custom_check,
        "../docs/advanced-usage/custom-permission-check.md"
    );
    page!(uuid, "../docs/advanced-usage/uuid.md");
    page!(timestamps, "../docs/advanced-usage/timestamps.md");
    page!(policies, "../docs/best-practices/using-policies.md");
    page!(performance, "../docs/best-practices/performance.md");
}
