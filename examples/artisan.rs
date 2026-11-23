use spatie_laravel_contracts::{Runtime, ServiceProvider, instance};
use spatie_laravel_standin::{Application, adapters::MemoryCache, database::SqliteDatabase};
use spatie_permission::{PermissionConfig, PermissionRegistrar, PermissionServiceProvider};
use std::sync::Arc;

fn main() {
    match run() {
        Ok(code) => std::process::exit(i32::from(code)),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

fn run() -> Result<u8, Box<dyn std::error::Error>> {
    let path = std::env::var("PERMISSION_DATABASE").unwrap_or_else(|_| "permission.sqlite".into());
    let config = PermissionConfig {
        teams: std::env::var("PERMISSION_TEAMS").as_deref() == Ok("1"),
        ..PermissionConfig::default()
    };
    let registrar = PermissionRegistrar::new(
        SqliteDatabase::open(path)?,
        Arc::new(MemoryCache::default()),
        config,
    )?;
    registrar.migrate()?;
    let mut app = Application::default();
    instance(app.container_mut(), registrar)?;
    PermissionServiceProvider.register(&mut app)?;
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let Some(name) = arguments.first() else {
        println!("{}", app.commands().names().join("\n"));
        return Ok(0);
    };
    let output = app.commands().find(name)?.run(&app, &arguments[1..])?;
    print!("{}", output.stdout);
    Ok(output.exit_code)
}
