use serde_json::json;
use spatie_laravel_contracts::{
    Cache,
    database::{Attributes, Column, ColumnType, Database, Query, Table},
};
use spatie_laravel_standin::{adapters::MemoryCache, database::SqliteDatabase};
use spatie_permission::{
    ColumnNames, Error, Key, KeyType, ModelOptions, PermissionConfig, PermissionRegistrar, Subject,
};
use std::sync::Arc;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct CustomRole {
    uuid: Option<spatie_permission::Uuid>,
    name: String,
    guard_name: String,
    team_id: String,
    department: String,
    created_at: Option<String>,
    updated_at: Option<String>,
    deleted_at: Option<String>,
}

impl spatie_laravel_contracts::database::Model for CustomRole {
    const TABLE: &'static str = "custom_roles";
    const PRIMARY_KEY: &'static str = "uuid";
    const KEY_TYPE: KeyType = KeyType::Uuid;
    fn id(&self) -> Option<i64> {
        None
    }
    fn set_id(&mut self, _: i64) {
        panic!("UUID model")
    }
    fn key(&self) -> Option<Key> {
        self.uuid.map(Key::Uuid)
    }
    fn set_key(&mut self, key: Key) -> spatie_laravel_contracts::Result<()> {
        let Key::Uuid(uuid) = key else {
            return Err(spatie_laravel_contracts::Error::Invalid(
                "expected UUID".into(),
            ));
        };
        self.uuid = Some(uuid);
        Ok(())
    }
}

impl spatie_permission::RoleModel for CustomRole {
    fn options() -> ModelOptions {
        ModelOptions {
            key_type: KeyType::Uuid,
            soft_deletes: true,
            columns: vec![Column {
                name: "department".into(),
                kind: ColumnType::Text,
                nullable: false,
            }],
            scope: Attributes::from_iter([("department".into(), json!("editorial"))]),
            ..ModelOptions::default()
        }
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct Account {
    id: Option<i64>,
    name: String,
}

impl spatie_laravel_contracts::database::Model for Account {
    const TABLE: &'static str = "accounts";
    fn id(&self) -> Option<i64> {
        self.id
    }
    fn set_id(&mut self, id: i64) {
        self.id = Some(id);
    }
}

impl spatie_permission::Authenticatable for Account {
    const MODEL_TYPE: &'static str = "Account";
}

#[test]
fn model_guards_follow_configured_provider_order_and_allow_explicit_guard_selection() {
    let registrar = PermissionRegistrar::new(
        SqliteDatabase::memory().unwrap(),
        Arc::new(MemoryCache::default()),
        PermissionConfig {
            guards: vec![
                spatie_permission::GuardDefinition {
                    name: "api".into(),
                    model_type: "Account".into(),
                },
                spatie_permission::GuardDefinition {
                    name: "admin".into(),
                    model_type: "Account".into(),
                },
            ],
            ..PermissionConfig::default()
        },
    )
    .unwrap();
    registrar.migrate().unwrap();
    let api = registrar
        .create_permission("publish articles", "api")
        .unwrap();
    let admin = registrar
        .create_permission("publish articles", "admin")
        .unwrap();
    let account = Account {
        id: Some(7),
        name: "Alice".into(),
    };
    let user = registrar.for_model(&account).unwrap();
    assert_eq!(user.subject().guard, "api");
    user.give_permission_to(&admin).unwrap();
    assert!(user.has_permission_to(&admin).unwrap());
    assert!(
        user.has_permission_to_on("publish articles", "admin")
            .unwrap()
    );
    assert!(!user.has_permission_to(&api).unwrap());
    user.give_permissions_to([&api, &admin]).unwrap();
    assert!(user.has_all_permissions([&api, &admin]).unwrap());
    let invalid = registrar.create_permission("forbidden", "web").unwrap();
    user.sync_permissions([&invalid, &api]).err().unwrap();
    assert!(user.has_all_permissions([&api, &admin]).unwrap());
    user.revoke_permission_to(&admin).unwrap();
    assert!(user.has_permission_to(&api).unwrap());
    assert!(!user.has_permission_to(&admin).unwrap());
    let role = registrar.create_role("writer", "api", None).unwrap();
    registrar
        .role(&role)
        .unwrap()
        .assign_to_model_ids([7], None, None)
        .unwrap();
    assert!(user.has_role(&role).unwrap());
    assert!(matches!(
        user.for_guard("web"),
        Err(Error::GuardDoesNotMatch { .. })
    ));
    assert!(
        registrar
            .for_model(&Account {
                id: None,
                name: "Unsaved".into()
            })
            .is_err()
    );
}

#[test]
fn migrating_an_existing_database_preserves_grants_and_is_repeatable() {
    let mut database = SqliteDatabase::memory().unwrap();
    database
        .migrate(&[&spatie_permission::CreatePermissionTables(
            PermissionConfig::default(),
        )])
        .unwrap();
    database.drop_table("permission_cache_versions").unwrap();
    database
        .create_table(&Table {
            name: "permission_cache_versions".into(),
            columns: vec![Column {
                name: "revision".into(),
                kind: ColumnType::Integer,
                nullable: false,
            }],
            unique: vec![],
        })
        .unwrap();
    database
        .insert(
            "permission_cache_versions",
            &serde_json::from_value(json!({"revision": 2})).unwrap(),
        )
        .unwrap();
    database
        .insert(
            "permissions",
            &serde_json::from_value(json!({"name":"edit", "guard_name":"web"})).unwrap(),
        )
        .unwrap();
    database
        .insert(
            "model_has_permissions",
            &serde_json::from_value(
                json!({"permission_id":1,"model_type":"User","model_id":"7","team_id":""}),
            )
            .unwrap(),
        )
        .unwrap();
    let registrar = PermissionRegistrar::new(
        database,
        Arc::new(MemoryCache::default()),
        PermissionConfig::default(),
    )
    .unwrap();
    for _ in 0..2 {
        registrar.migrate().unwrap();
        let user = registrar.user(Subject::new("User", "7", "web")).unwrap();
        assert!(user.has_permission_to("edit").unwrap());
    }
    registrar
        .user(Subject::new("User", "7", "web"))
        .unwrap()
        .revoke_permission_to("edit")
        .unwrap();
    assert!(
        !registrar
            .user(Subject::new("User", "7", "web"))
            .unwrap()
            .has_permission_to("edit")
            .unwrap()
    );
}

#[test]
fn team_upgrade_preserves_legacy_assignments_and_enables_team_scoped_uniqueness() {
    let mut database = SqliteDatabase::memory().unwrap();
    for (table, columns) in [
        ("permissions", vec!["name", "guard_name"]),
        ("roles", vec!["name", "guard_name"]),
        ("model_has_roles", vec!["role_id", "model_type", "model_id"]),
        (
            "model_has_permissions",
            vec!["permission_id", "model_type", "model_id"],
        ),
        ("role_has_permissions", vec!["role_id", "permission_id"]),
        ("permission_cache_versions", vec!["revision"]),
    ] {
        database
            .create_table(&Table {
                name: table.into(),
                columns: columns
                    .into_iter()
                    .map(|column| Column {
                        name: column.into(),
                        kind: if column.ends_with("_id") && column != "model_id"
                            || column == "revision"
                        {
                            ColumnType::Integer
                        } else {
                            ColumnType::Text
                        },
                        nullable: false,
                    })
                    .collect(),
                unique: vec![],
            })
            .unwrap();
    }
    let attributes = |value| serde_json::from_value(value).unwrap();
    database
        .insert(
            "permission_cache_versions",
            &attributes(json!({"revision":0})),
        )
        .unwrap();
    database
        .insert(
            "permissions",
            &attributes(json!({"name":"edit articles", "guard_name":"web"})),
        )
        .unwrap();
    database
        .insert(
            "roles",
            &attributes(json!({"name":"writer", "guard_name":"web"})),
        )
        .unwrap();
    database
        .insert(
            "model_has_roles",
            &attributes(json!({"role_id":1,"model_type":"User","model_id":"7"})),
        )
        .unwrap();
    database
        .insert(
            "role_has_permissions",
            &attributes(json!({"role_id":1,"permission_id":1})),
        )
        .unwrap();
    let registrar = PermissionRegistrar::new(
        database,
        Arc::new(MemoryCache::default()),
        PermissionConfig {
            teams: true,
            ..PermissionConfig::default()
        },
    )
    .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = registrar.generate_team_migration(directory.path()).unwrap();
    assert!(path.is_file());
    assert!(!path.file_name().unwrap().to_str().unwrap().contains(':'));
    registrar.upgrade_teams().unwrap();
    registrar.upgrade_teams().unwrap();
    let user = registrar.user(Subject::new("User", 7, "web")).unwrap();
    assert!(user.has_permission_to("edit articles").unwrap());
    let role = registrar.create_role("writer", "web", Some("A")).unwrap();
    user.for_team("A").unwrap().assign_role(&role).unwrap();
    assert!(user.for_team("A").unwrap().has_role(&role).unwrap());
    assert!(!user.for_team("B").unwrap().has_role("writer").unwrap());
    registrar
        .database(|database| {
            database.force_delete_key("roles", 1.into())?;
            assert!(
                database
                    .query("role_has_permissions", &Query::default())?
                    .is_empty()
            );
            Ok(())
        })
        .unwrap();
    assert!(!user.has_permission_to("edit articles").unwrap());
}

#[test]
fn sql_scopes_paginate_after_role_permission_guard_team_and_morph_filters() {
    let registrar = PermissionRegistrar::new(
        SqliteDatabase::memory().unwrap(),
        Arc::new(MemoryCache::default()),
        PermissionConfig {
            teams: true,
            ..PermissionConfig::default()
        },
    )
    .unwrap();
    registrar.migrate().unwrap();
    registrar
        .database(|database| {
            Ok(database.create_table(&Table {
                name: "accounts".into(),
                columns: vec![Column {
                    name: "name".into(),
                    kind: ColumnType::Text,
                    nullable: false,
                }],
                unique: vec![],
            })?)
        })
        .unwrap();
    let role = registrar.create_role("writer", "web", None).unwrap();
    let permission = registrar.create_permission("edit articles", "web").unwrap();
    registrar
        .role(&role)
        .unwrap()
        .give_permission_to(&permission)
        .unwrap();
    for (name, team, morph, direct) in [
        ("Alice", "A", "Account", false),
        ("Bob", "B", "Account", false),
        ("Chris", "A", "Client", false),
        ("Dana", "A", "Account", true),
        ("Eli", "A", "Account", false),
    ] {
        let mut account = Account {
            id: None,
            name: name.into(),
        };
        registrar.save_model(&mut account).unwrap();
        let user = registrar
            .user(Subject::new(morph, account.id.unwrap(), "web").for_team(team))
            .unwrap();
        if direct {
            user.give_permission_to(&permission).unwrap();
        } else {
            user.assign_role(&role).unwrap();
        }
    }
    let scope = spatie_permission::Scope {
        model_type: "Account",
        guard: "web",
        team: Some("A"),
    };
    let role_accounts = registrar
        .query_role::<Account>(
            &scope,
            &["writer".into()],
            false,
            &Query {
                limit: Some(1),
                offset: 1,
                ..Query::default()
            },
        )
        .unwrap();
    assert_eq!(
        role_accounts
            .iter()
            .map(|account| account.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Eli"]
    );
    let permitted = registrar
        .query_permission::<Account>(&scope, &["edit articles".into()], false, &Query::default())
        .unwrap();
    assert_eq!(
        permitted
            .iter()
            .map(|account| account.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Alice", "Dana", "Eli"]
    );
    let excluded = registrar
        .query_permission::<Account>(&scope, &["edit articles".into()], true, &Query::default())
        .unwrap();
    assert_eq!(
        excluded
            .iter()
            .map(|account| account.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Bob", "Chris"]
    );
    assert_eq!(
        registrar
            .query_without_roles::<Account>(&scope, &Query::default())
            .unwrap()
            .into_iter()
            .map(|account| account.name)
            .collect::<Vec<_>>(),
        vec!["Bob", "Chris", "Dana"]
    );
    registrar
        .role(&role)
        .unwrap()
        .revoke_permission_to(&permission)
        .unwrap();
    let permitted = registrar
        .query_permission::<Account>(&scope, &["edit articles".into()], false, &Query::default())
        .unwrap();
    assert_eq!(permitted[0].name, "Dana");
    assert_eq!(permitted.len(), 1);
}

#[test]
fn model_events_are_deferred_until_commit_and_discarded_on_rollback() {
    use spatie_laravel_contracts::Events;
    let recorded = Arc::new(std::sync::Mutex::new(Vec::new()));
    let capture = recorded.clone();
    let mut events = spatie_laravel_standin::adapters::LocalEvents::default();
    events.listen(
        "model.roles.created",
        Arc::new(move |event| {
            capture.lock().unwrap().push(event.clone());
            Ok(())
        }),
    );
    let registrar = PermissionRegistrar::new(
        SqliteDatabase::memory().unwrap(),
        Arc::new(MemoryCache::default()),
        PermissionConfig::default(),
    )
    .unwrap()
    .with_events(Arc::new(events));
    registrar.migrate().unwrap();
    for commit in [false, true] {
        let result = registrar.transaction(|transaction| {
            let mut role = spatie_permission::Role {
                id: None,
                name: "writer".into(),
                guard_name: "web".into(),
                team_id: String::new(),
            };
            transaction.save_role(&mut role)?;
            assert!(recorded.lock().unwrap().is_empty());
            if !commit {
                return Err(Error::Invalid("abort".into()));
            }
            Ok(())
        });
        assert_eq!(result.is_ok(), commit);
    }
    assert_eq!(recorded.lock().unwrap().len(), 1);
    assert_eq!(recorded.lock().unwrap()[0].payload["name"], "writer");
}

#[test]
fn custom_models_scopes_timestamps_and_soft_delete_restoration_preserve_grants() {
    let registrar = PermissionRegistrar::new(
        SqliteDatabase::memory().unwrap(),
        Arc::new(MemoryCache::default()),
        PermissionConfig::default().with_role_model::<CustomRole>(),
    )
    .unwrap();
    registrar.migrate().unwrap();
    let mut role = CustomRole {
        uuid: None,
        name: "writer".into(),
        guard_name: "web".into(),
        team_id: String::new(),
        department: "editorial".into(),
        created_at: None,
        updated_at: None,
        deleted_at: None,
    };
    registrar.save_role(&mut role).unwrap();
    assert!(role.uuid.is_some());
    assert!(role.created_at.is_some());
    let created = role.created_at.clone();
    let updated = role.updated_at.clone();
    role.name = "editor".into();
    registrar.save_role(&mut role).unwrap();
    assert_eq!(role.created_at, created);
    assert!(role.updated_at > updated);
    let user = registrar.user(Subject::new("User", 37, "web")).unwrap();
    user.assign_role(role.uuid.unwrap()).unwrap();
    let permission = registrar.create_permission("edit articles", "web").unwrap();
    let stored = registrar
        .find_role(role.uuid.unwrap(), "web", None)
        .unwrap();
    registrar
        .role(&stored)
        .unwrap()
        .give_permission_to(&permission)
        .unwrap();
    assert!(user.has_permission_to(&permission).unwrap());
    assert!(
        registrar
            .query_models::<CustomRole>(&Query {
                equals: Attributes::from_iter([("department".into(), json!("finance"))]),
                ..Query::default()
            })
            .unwrap()
            .is_empty()
    );
    registrar.delete_role(&stored).unwrap();
    assert!(!user.has_permission_to(&permission).unwrap());
    assert!(
        registrar
            .query_models::<CustomRole>(&Query::default())
            .unwrap()
            .is_empty()
    );
    registrar.restore_model(&role).unwrap();
    assert!(user.has_permission_to(&permission).unwrap());
    registrar.force_delete_model(&role).unwrap();
    assert!(!user.has_permission_to(&permission).unwrap());
    assert!(
        registrar
            .database(|database| Ok(database.query("model_has_roles", &Query::default())?))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn panicking_application_transactions_roll_back_without_poisoning_the_registrar() {
    let registrar = PermissionRegistrar::new(
        SqliteDatabase::memory().unwrap(),
        Arc::new(MemoryCache::default()),
        PermissionConfig::default(),
    )
    .unwrap();
    registrar.migrate().unwrap();
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _: spatie_permission::Result<()> = registrar.transaction(|transaction| {
            transaction.create_role("discarded", "web", None)?;
            panic!("abort application work");
        });
    }));
    assert!(panic.is_err());
    assert!(registrar.find_role("discarded", "web", None).is_err());
    registrar.create_role("committed", "web", None).unwrap();
    assert_eq!(registrar.roles().unwrap().len(), 1);
}

#[test]
fn uuid_and_ulid_primary_keys_use_custom_columns_through_all_relationships() {
    for key_type in [KeyType::Uuid, KeyType::Ulid] {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("permissions.sqlite");
        let config = PermissionConfig {
            teams: true,
            pivot_timestamps: true,
            role_model: ModelOptions {
                key_type,
                ..ModelOptions::default()
            },
            permission_model: ModelOptions {
                key_type,
                ..ModelOptions::default()
            },
            column_names: ColumnNames {
                role_primary_key: "role_uuid".into(),
                permission_primary_key: "permission_uuid".into(),
                role_pivot_key: "role_ref".into(),
                permission_pivot_key: "permission_ref".into(),
                model_morph_key: "subject_id".into(),
                model_type: "subject_type".into(),
                team_foreign_key: "tenant_id".into(),
                name: "label".into(),
                guard_name: "guard".into(),
            },
            ..PermissionConfig::default()
        };
        let registrar = PermissionRegistrar::new(
            SqliteDatabase::open(&path).unwrap(),
            Arc::new(MemoryCache::default()),
            config,
        )
        .unwrap();
        registrar.migrate().unwrap();
        let role = registrar.create_role("writer", "web", Some("23")).unwrap();
        let permission = registrar.create_permission("edit articles", "web").unwrap();
        assert!(matches!(
            (key_type, role.id.unwrap()),
            (KeyType::Uuid, Key::Uuid(_)) | (KeyType::Ulid, Key::Ulid(_))
        ));
        registrar
            .role(&role)
            .unwrap()
            .give_permission_to(permission.id.unwrap())
            .unwrap();
        let subject = Subject::new("User", "customer-7", "web").for_team(23);
        let user = registrar.user(subject.clone()).unwrap();
        user.assign_role(role.id.unwrap()).unwrap();
        assert!(user.has_permission_to(permission.id.unwrap()).unwrap());
        assert_eq!(
            registrar
                .permission(&permission, Some("23"))
                .unwrap()
                .roles()
                .unwrap(),
            vec![role.clone()]
        );
        assert!(
            !registrar
                .user(subject.for_team(9))
                .unwrap()
                .has_permission_to(&permission)
                .unwrap()
        );
        let database = SqliteDatabase::open(&path).unwrap();
        let stored = database
            .find_key("roles", role.id.unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(stored["role_uuid"], json!(role.id.unwrap()));
        assert_eq!(stored["label"], "writer");
        assert_eq!(stored["tenant_id"], "23");
        assert!(stored["created_at"].as_str().is_some());
        assert_eq!(stored["updated_at"], stored["created_at"]);
        let pivot = database
            .query("model_has_roles", &Query::default())
            .unwrap()
            .pop()
            .unwrap();
        assert_eq!(pivot["role_ref"], json!(role.id.unwrap()));
        assert_eq!(pivot["subject_id"], "customer-7");
        assert!(pivot["created_at"].as_str().is_some());
        registrar.delete_role(&role).unwrap();
        assert!(!user.has_permission_to(permission.id.unwrap()).unwrap());
    }
}

#[test]
fn application_writes_and_grants_share_commit_rollback_and_nested_savepoints() {
    let cache = Arc::new(MemoryCache::default());
    let registrar = PermissionRegistrar::new(
        SqliteDatabase::memory().unwrap(),
        cache.clone(),
        PermissionConfig::default(),
    )
    .unwrap();
    registrar.migrate().unwrap();
    registrar
        .database(|database| {
            Ok(database.create_table(&Table {
                name: "users".into(),
                columns: vec![Column {
                    name: "name".into(),
                    kind: ColumnType::Text,
                    nullable: false,
                }],
                unique: vec![],
            })?)
        })
        .unwrap();
    registrar.create_role("writer", "web", None).unwrap();
    let aborted: spatie_permission::Result<()> = registrar.transaction(|transaction| {
        let id = transaction.database(|database| {
            Ok(database.insert("users", &serde_json::from_value(json!({"name":"Alice"}))?)?)
        })?;
        transaction
            .user(Subject::new("User", id, "web"))?
            .assign_role("writer")?;
        assert!(
            transaction
                .user(Subject::new("User", id, "web"))?
                .has_role("writer")?
        );
        assert!(cache.get("spatie.permission.cache")?.is_none());
        Err(Error::Invalid("abort application transaction".into()))
    });
    assert!(aborted.is_err());
    assert!(
        registrar
            .database(|database| Ok(database.query("users", &Query::default())?))
            .unwrap()
            .is_empty()
    );
    assert!(
        !registrar
            .user(Subject::new("User", 1, "web"))
            .unwrap()
            .has_role("writer")
            .unwrap()
    );
    let id = registrar
        .transaction(|transaction| {
            let id = transaction.database(|database| {
                Ok(database.insert("users", &serde_json::from_value(json!({"name":"Bob"}))?)?)
            })?;
            let nested: spatie_permission::Result<()> = transaction.transaction(|nested| {
                nested.create_role("discarded", "web", None)?;
                Err(Error::Invalid("abort savepoint".into()))
            });
            assert!(nested.is_err());
            transaction
                .user(Subject::new("User", id, "web"))?
                .assign_role("writer")?;
            Ok(id)
        })
        .unwrap();
    assert_eq!(
        registrar
            .database(|database| Ok(database.find("users", id)?))
            .unwrap()
            .unwrap()["name"],
        "Bob"
    );
    assert!(
        registrar
            .user(Subject::new("User", id, "web"))
            .unwrap()
            .has_role("writer")
            .unwrap()
    );
    assert!(registrar.find_role("discarded", "web", None).is_err());
    assert!(
        registrar
            .database(|database| Ok(database.query(
                "model_has_roles",
                &Query {
                    equals: Attributes::from_iter([("model_id".into(), json!(id.to_string()))]),
                    ..Query::default()
                }
            )?))
            .unwrap()
            .len()
            == 1
    );
}
