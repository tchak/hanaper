use laravel::inertia;
use serde::Serialize;

/// A confirmation shown once on the next page. The frontend owns the wording, so it can be localized.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Notice {
    AccountCreated,
    VerificationLinkSent,
    VerificationLinkInvalid,
    EmailVerified,
    OrganizationUpdated,
    TeamUpdated,
    TeamDeleted,
    RepositoryUpdated,
    RepositoryPublished,
    FormPublished,
    RepositoryReopened,
    RepositoryClosed,
    RepositoryDeleted,
    ApplicationStarted,
    ApplicationSubmitted,
    TeamAssigned,
    TeamUnassigned,
    PathAdded,
    PathPromoted,
    PathReleased,
    NodeAdded,
    NodeUpdated,
    NodeMoved,
    NodeRemoved,
    /// The change left conditions that depended on the node to complete, like the two that follow.
    NodeUpdatedConditionsIncomplete,
    NodeMovedConditionsIncomplete,
    NodeRemovedConditionsIncomplete,
    ViewAdded,
    ViewRenamed,
    ViewDeleted,
    MemberAdded,
    MemberInvited,
    MemberRemoved,
    OrganizationLeft,
    InvitationCancelled,
    PasswordChanged,
    SessionEnded,
    OtherSessionsEnded,
    EmailAdded,
    EmailRemoved,
    PrimaryEmailChanged,
    PasskeyAdded,
    PasskeyRemoved,
    ResetLinkSent,
    ResetLinkInvalid,
    PasswordReset,
}

impl Notice {
    pub fn flash(self) -> laravel::Result<()> {
        inertia::flash("notice", self)
    }
}
