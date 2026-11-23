pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("There is no permission named `{0}` for guard `{1}`.")]
    PermissionDoesNotExist(String, String),
    #[error("There is no role named `{0}` for guard `{1}`.")]
    RoleDoesNotExist(String, String),
    #[error("A permission `{0}` already exists for guard `{1}`.")]
    PermissionAlreadyExists(String, String),
    #[error("A role `{0}` already exists for guard `{1}`.")]
    RoleAlreadyExists(String, String),
    #[error("The given guard `{given}` should match `{expected}`.")]
    GuardDoesNotMatch { given: String, expected: String },
    #[error("Teams feature is disabled.")]
    TeamsNotEnabled,
    #[error("User is not logged in.")]
    NotLoggedIn,
    #[error("User does not have the right roles or permissions.")]
    Unauthorized,
    #[error("Wildcard permission `{0}` is not properly formatted.")]
    WildcardPermissionNotProperlyFormatted(String),
    #[error("Invalid input: {0}")]
    Invalid(String),
    #[error(transparent)]
    Framework(#[from] spatie_laravel_contracts::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl Error {
    pub fn status(&self) -> u16 {
        match self {
            Self::NotLoggedIn | Self::Unauthorized => 403,
            _ => 500,
        }
    }
}
