use laravel::config::Section;

/// What the short ids of repositories and applications are made with.
#[derive(Clone, Section)]
pub struct ShortIds {
    /// A secret that keeps an id from telling how many there were before it. Each id is kept once it
    /// is made, so changing the key leaves those there are as they are.
    #[env("SHORT_ID_KEY", required)]
    pub key: String,
}
