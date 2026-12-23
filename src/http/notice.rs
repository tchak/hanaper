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
    /// A write to a draft that was submitted meanwhile, from another tab or by another owner, was refused.
    SubmittedMeanwhile,
    /// A write to an application was refused: a publication took the field, or the repetition, off its form.
    FormChangedMeanwhile,
    CorrectionSent,
    /// A correction that changed nothing was discarded rather than sent.
    CorrectionUnchanged,
    CorrectionDiscarded,
    /// A correction wasn't sent: the application was changed meanwhile where it changes it too.
    CorrectionInConflict,
    /// A write to a correction was refused: it was sent or discarded from another tab, or a review started.
    CorrectionClosedMeanwhile,
    /// A correction can't be opened: the review of the application started since the page was shown.
    ReviewStartedMeanwhile,
    /// A correction can't be opened: the user, who is both, has one open as an owner, or as a reviewer.
    CorrectionOpenAsOwner,
    CorrectionOpenAsReviewer,
    /// What a reviewer answered in the fields for the reviewers only was put on the application.
    AssessmentSubmitted,
    AssessmentUnchanged,
    AssessmentDiscarded,
    AssessmentInConflict,
    AssessmentClosedMeanwhile,
    /// A decision was refused: a field for the reviewers only that has to be answered isn't.
    DecisionLacksAnswers,
    ReviewStarted,
    ReviewCancelled,
    ApplicationDecided,
    ReviewReopened,
    /// A change to the state of an application was refused: another reviewer changed it meanwhile.
    ApplicationChangedMeanwhile,
    TeamAssigned,
    TeamUnassigned,
    DefaultTeamChanged,
    PathAdded,
    PathPromoted,
    PathReleased,
    NodeAdded,
    NodeUpdated,
    NodeMoved,
    NodeRemoved,
    PageAdded,
    PageUpdated,
    PageMoved,
    PageRemoved,
    /// The change made another page the first, which lost its condition, like the one that follows.
    PageMovedFirstPageOpened,
    PageRemovedFirstPageOpened,
    /// The change left conditions that depended on the node to complete, like the two that follow.
    NodeUpdatedConditionsIncomplete,
    NodeMovedConditionsIncomplete,
    NodeRemovedConditionsIncomplete,
    LabelAdded,
    LabelUpdated,
    LabelDeleted,
    ViewAdded,
    ViewRenamed,
    ViewDeleted,
    MemberInvited,
    MemberRemoved,
    OwnerRemoved,
    OrganizationLeft,
    TeamLeft,
    ApplicationLeft,
    InvitationCancelled,
    InvitationAccepted,
    InvitationDeclined,
    LanguageChanged,
    PasswordChanged,
    SessionEnded,
    OtherSessionsEnded,
    EmailAdded,
    EmailRemoved,
    PrimaryEmailChanged,
    PasskeyAdded,
    PasskeyRemoved,
    AccessTokenCreated,
    AccessTokenRevoked,
    ResetLinkSent,
    ResetLinkInvalid,
    PasswordReset,
}

impl Notice {
    pub fn flash(self) -> laravel::Result<()> {
        inertia::flash("notice", self)
    }
}

/// Has the notice of a change to a form go on to tell that a choice lost a field it filled in, on
/// top of whatever else it tells.
pub fn flash_lost_fills() -> laravel::Result<()> {
    inertia::flash("lost_fills", true)
}
