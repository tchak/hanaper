use laravel::config::Section;

/// The proxies in front of the application, such as the one that terminates TLS. What they say of a
/// request is believed: the address it came from, which guests are told apart by, and that it was
/// made over HTTPS.
#[derive(Debug, Clone, Section)]
pub struct Proxies {
    /// Their addresses or networks, such as `10.0.0.0/8`, or `*` for whichever one calls.
    #[env("TRUSTED_PROXIES", separator = ",")]
    pub trusted: Vec<String>,
}
