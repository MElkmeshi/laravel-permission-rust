use crate::{PermissionConfig, PhpPermissionCache, Registrar, RoleModel, register_commands};
use laravel::{
    auth::Authenticatable,
    container::Inject,
    event::Event,
    foundation::ServiceProvider,
    model::{Deleted, Model},
};
use spatie_package_tools::Package;

/// Install typed configuration, the selected registrar and all five native commands.
/// Authentication, policies, middleware placement and migrations remain application-owned.
pub fn service_provider<U: Model + Authenticatable, R: RoleModel>() -> impl ServiceProvider
where
    U::Id: ToString,
{
    Package::new("permission")
        .config(|config, env| {
            config.set(PermissionConfig::from_env(env));
            if let Some(php_cache) = PhpPermissionCache::from_env(env) {
                config.set(php_cache);
            }
        })
        .register(|app| {
            app.singleton(|app| async move {
                let registrar =
                    Registrar::<R>::new(app.config().section::<PermissionConfig>().clone())?;
                Ok(match app.config().get::<PhpPermissionCache>() {
                    Some(php_cache) => registrar.with_php_cache(php_cache.clone()),
                    None => registrar,
                })
            });
            register_commands::<U, R>(app.commands());
            app.events().listen_at_dispatch(
                |event: Event<Deleted<U>>, registrar: Inject<Registrar<R>>| async move {
                    registrar
                        .delete_model_assignments(U::META.morph, &event.model.auth_id().to_string())
                        .await
                },
            );
        })
        .boot(|app| async move {
            app.resolve::<Registrar<R>>().await?;
            Ok(())
        })
}
