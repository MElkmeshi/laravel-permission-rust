use crate::{GrantModel, PermissionKey, PermissionModel, Role, RoleModel};
use laravel::db::AnyTransaction;
use laravel::model::Model;

/// Create the permission tables in a real Laravel migration transaction.
///
/// Call this from a file included by `laravel::db::migrations!`.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    migrate_for::<Role>(tx).await
}

/// Create tables for native application models, including their selected keys and columns.
pub async fn migrate_for<R: RoleModel>(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create(R::Permission::META.table, |table| {
            R::Key::column(table, R::Permission::META.key.name(), true);
            table.string(R::Permission::NAME.name());
            table.string(R::Permission::GUARD.name());
            table.unique([R::Permission::NAME.name(), R::Permission::GUARD.name()]);
            R::Permission::additional_columns(table);
        })
        .await?;
    tx.schema()
        .create(R::META.table, |table| {
            R::Key::column(table, R::META.key.name(), true);
            table.string(R::NAME.name());
            table.string(R::GUARD.name());
            table.string(R::TEAM.name());
            table.unique([R::NAME.name(), R::GUARD.name(), R::TEAM.name()]);
            R::additional_columns(table);
        })
        .await?;
    tx.schema()
        .create(R::ROLE_PERMISSIONS, |table| {
            R::Key::column(table, "role_id", false);
            R::Key::column(table, "permission_id", false);
            table
                .foreign(["role_id"])
                .references(R::META.table, [R::META.key.name()])
                .cascade_on_delete();
            table
                .foreign(["permission_id"])
                .references(R::Permission::META.table, [R::Permission::META.key.name()])
                .cascade_on_delete();
            table.unique(["role_id", "permission_id"]);
        })
        .await?;
    for (name, foreign, parent, key) in [
        (R::MODEL_ROLES, "role_id", R::META.table, R::META.key.name()),
        (
            R::Permission::MODEL_PERMISSIONS,
            "permission_id",
            R::Permission::META.table,
            R::Permission::META.key.name(),
        ),
    ] {
        tx.schema()
            .create(name, |table| {
                R::Key::column(table, foreign, false);
                table
                    .foreign([foreign])
                    .references(parent, [key])
                    .cascade_on_delete();
                table.string("model_type");
                table.string("model_id");
                table.string("guard_name");
                table.string("team_id");
                table.unique([foreign, "model_type", "model_id", "guard_name", "team_id"]);
                table.index(["model_type", "model_id", "guard_name", "team_id"]);
            })
            .await?;
    }
    Ok(())
}
