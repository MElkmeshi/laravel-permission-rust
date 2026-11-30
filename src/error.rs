/// Permission-specific failures. Database and cache errors retain Laravel's original error.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("There is no permission named `{0}` for guard `{1}`.")]
    PermissionDoesNotExist(String, String),
    #[error("There is no role named `{0}` for guard `{1}`.")]
    RoleDoesNotExist(String, String),
    #[error("The given guard `{given}` should match `{expected}`.")]
    GuardDoesNotMatch { given: String, expected: String },
    #[error("Teams feature is disabled.")]
    TeamsNotEnabled,
    #[error("Wildcard permission `{0}` is not properly formatted.")]
    WildcardPermissionNotProperlyFormatted(String),
    #[error("Invalid input: {0}")]
    Invalid(String),
}
