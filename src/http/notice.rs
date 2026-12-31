use laravel::{inertia, lang};
use serde::Serialize;

/// What the previous request did, or didn't do, told once on the next page. It is sent as what it
/// says, in the current language.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(into = "Shown")]
pub enum Notice {
    AccountCreated,
    VerificationLinkSent,
    VerificationLinkInvalid,
    EmailVerified,
    OrganizationUpdated,
    TeamUpdated,
    TeamDeleted,
    RepositoryUpdated,
    RepositoryDuplicated,
    RepositoryPublished,
    FormPublished,
    RepositoryReopened,
    RepositoryClosed,
    ClosingUpdated,
    SubmissionUpdated,
    RepositoryDeleted,
    ApplicationStarted,
    ApplicationDuplicated,
    /// The same, once the owners who were kept have been invited.
    ApplicationDuplicatedWithOwners,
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
    ApplicationMoved,
    /// A move wasn't undone: it was made too long ago, or the application was reviewed or moved since.
    MoveNoLongerUndone,
    MoveUndone,
    AutomaticRoutingRestored,
    TeamAssigned,
    TeamUnassigned,
    DefaultTeamChanged,
    RoutingRuleSaved,
    RoutingRuleMoved,
    RoutingRuleRemoved,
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
    /// A view wasn't exported: its applications make more lines than the format holds.
    ExportTooLarge,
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
    TwoFactorEnabled,
    TwoFactorDisabled,
    /// The authenticator of before no longer works, and the setup of the next one has started.
    TwoFactorReplaced,
    RecoveryCodesRegenerated,
    /// A user without two-factor authentication was held on their way to an organization or a team.
    TwoFactorRequired,
    /// The same, for an administrator of the platform.
    TwoFactorRequiredToAdminister,
    /// A password was given too long ago for its code to be taken.
    SignInExpired,
    AccessTokenCreated,
    AccessTokenRevoked,
    ResetLinkSent,
    ResetLinkInvalid,
    PasswordReset,
    /// A user whose account is locked was signed out, on their way to any page.
    AccountLocked,
    UserLocked,
    UserUnlocked,
    AdministratorAdded,
    AdministratorRemoved,
    CreatorRequestSent,
    CreatorRequestRefused,
    CreatorAdded,
    CreatorRemoved,
}

/// What the page is given of a notice.
#[derive(Serialize)]
struct Shown {
    message: String,
    is_refusal: bool,
}

impl Notice {
    pub fn flash(self) -> laravel::Result<()> {
        inertia::flash("notice", self)
    }

    /// Flashes the notice of a change to a form, which goes on to tell whether a choice lost a field
    /// it filled in, on top of whatever else it tells.
    pub fn flash_with_lost_fills(self, lost_fills: bool) -> laravel::Result<()> {
        self.flash_with_fills(lost_fills, None)
    }

    /// As `flash_with_lost_fills`, for a change to a choice that another fills in. `unnamed_by` is
    /// the label of that other choice, when options of it name options this one no longer has.
    pub fn flash_with_fills(self, lost_fills: bool, unnamed_by: Option<&str>) -> laravel::Result<()> {
        let mut shown = Shown::from(self);
        let lost = lost_fills.then(|| {
            lang::get!(
                "A choice no longer fills in a field that it filled in. Change its options to have it do so again."
            )
        });
        let unnamed = unnamed_by.map(|choice| {
            lang::get!(
                "Options of `:choice` no longer fill in this field: they name options that it no longer has. Change them to have them do so again.",
                choice = choice
            )
        });

        for more in lost.into_iter().chain(unnamed) {
            shown.message.push(' ');
            shown.message.push_str(&more);
        }

        inertia::flash("notice", shown)
    }

    fn message(self) -> String {
        match self {
            Self::AccountCreated => {
                lang::get!("Your account has been created. We've sent you a link to confirm your email address.")
            }
            Self::VerificationLinkSent => lang::get!("We've sent you a new confirmation link."),
            Self::VerificationLinkInvalid => {
                lang::get!("That confirmation link is invalid or has expired. Ask for a new one below.")
            }
            Self::EmailVerified => lang::get!("Your email address is confirmed."),
            Self::OrganizationUpdated => lang::get!("The organisation has been updated."),
            Self::TeamUpdated => lang::get!("The team has been updated."),
            Self::TeamDeleted => lang::get!("The team has been deleted."),
            Self::RepositoryUpdated => lang::get!("The repository has been updated."),
            Self::RepositoryDuplicated => {
                lang::get!("The repository has been duplicated. This is its copy, which is a draft.")
            }
            Self::RepositoryPublished => lang::get!("The repository has been published."),
            Self::FormPublished => lang::get!("The changes to the form have been published."),
            Self::RepositoryReopened => lang::get!("The repository has been reopened."),
            Self::RepositoryClosed => lang::get!("The repository has been closed."),
            Self::ClosingUpdated => lang::get!("The closing of the repository has been updated."),
            Self::SubmissionUpdated => {
                lang::get!("What becomes of the applications submitted from now on has been updated.")
            }
            Self::RepositoryDeleted => lang::get!("The repository has been deleted."),
            Self::ApplicationStarted => lang::get!("Your application has been started."),
            Self::ApplicationDuplicated => {
                lang::get!("The application has been duplicated. This is your new one, which is a draft.")
            }
            Self::ApplicationDuplicatedWithOwners => lang::get!(
                "The application has been duplicated. This is your new one, which is a draft. The owners you kept will own it with you once they accept their invitation."
            ),
            Self::SubmittedMeanwhile => {
                lang::get!("This application was submitted meanwhile, so your last changes weren't saved.")
            }
            Self::FormChangedMeanwhile => lang::get!(
                "The form was changed meanwhile. Your last answer was to something it no longer asks for, so it wasn't saved."
            ),
            Self::CorrectionSent => lang::get!("Your corrections have been sent."),
            Self::CorrectionUnchanged => lang::get!("Your corrections changed nothing, so there was nothing to send."),
            Self::CorrectionDiscarded => lang::get!("Your corrections have been discarded."),
            Self::CorrectionInConflict => lang::get!(
                "Your corrections weren't sent: some of what you changed was changed meanwhile. Choose what to keep, then send them again."
            ),
            Self::CorrectionClosedMeanwhile => lang::get!(
                "Your last corrections weren't saved: they were sent or discarded from elsewhere, or the review of the application has started."
            ),
            Self::ReviewStartedMeanwhile => {
                lang::get!("The review of this application has started, so it can no longer be corrected.")
            }
            Self::CorrectionOpenAsOwner => lang::get!(
                "You are already correcting this application as one of its owners. Send or discard those corrections first."
            ),
            Self::CorrectionOpenAsReviewer => lang::get!(
                "You are already correcting this application as one of its reviewers. Send or discard those corrections first."
            ),
            Self::AssessmentSubmitted => {
                lang::get!("Your answers have been submitted. The other reviewers can now see them.")
            }
            Self::AssessmentUnchanged => lang::get!("Your answers changed nothing, so there was nothing to submit."),
            Self::AssessmentDiscarded => lang::get!("Your changes have been discarded."),
            Self::AssessmentInConflict => lang::get!(
                "Your answers weren't submitted: some of what you changed was changed meanwhile. Choose what to keep, then submit them again."
            ),
            Self::AssessmentClosedMeanwhile => {
                lang::get!("Your last answers weren't saved: they were submitted or discarded from elsewhere.")
            }
            Self::DecisionLacksAnswers => {
                lang::get!("No decision was made: some fields for reviewers only have to be answered first.")
            }
            Self::ReviewStarted => lang::get!("The application is now under review."),
            Self::ReviewCancelled => lang::get!("The review has been cancelled. The application is submitted again."),
            Self::ApplicationDecided => lang::get!("Your decision has been recorded."),
            Self::ReviewReopened => {
                lang::get!("The decision has been taken back. The application is under review again.")
            }
            Self::ApplicationChangedMeanwhile => lang::get!(
                "Another reviewer changed this application meanwhile, so nothing was done. Check its state before trying again."
            ),
            Self::ApplicationMoved => lang::get!("The application has been moved to the other team."),
            Self::MoveNoLongerUndone => lang::get!(
                "This move can no longer be undone. Ask the team that has the application now to move it back."
            ),
            Self::MoveUndone => {
                lang::get!("The move has been undone. The application is with the team it was with before.")
            }
            Self::AutomaticRoutingRestored => {
                lang::get!("The answers of the application tell its team again.")
            }
            Self::TeamAssigned => lang::get!("The team has been assigned to the repository."),
            Self::TeamUnassigned => lang::get!("The team is no longer assigned to the repository."),
            Self::DefaultTeamChanged => lang::get!("Submitted applications will go to the new default team."),
            Self::RoutingRuleSaved => {
                lang::get!("The applications that meet the condition will go to the team once they are submitted.")
            }
            Self::RoutingRuleMoved => lang::get!("The order of the conditions has been changed."),
            Self::RoutingRuleRemoved => lang::get!("The condition has been removed."),
            Self::PathAdded => lang::get!("The path has been added to the repository."),
            Self::PathPromoted => lang::get!("The repository has a new canonical path."),
            Self::PathReleased => lang::get!("The path has been released."),
            Self::NodeAdded => lang::get!("The element has been added to the form."),
            Self::NodeUpdated => lang::get!("The element has been updated."),
            Self::NodeMoved => lang::get!("The element has been moved."),
            Self::NodeRemoved => lang::get!("The element has been removed from the form."),
            Self::PageAdded => lang::get!("The page has been added to the form."),
            Self::PageUpdated => lang::get!("The page has been updated."),
            Self::PageMoved => lang::get!("The page has been moved."),
            Self::PageRemoved => lang::get!("The page has been removed from the form."),
            Self::PageMovedFirstPageOpened => lang::get!(
                "The page has been moved. The first page of a form is always shown, so the one that is now first has lost its condition."
            ),
            Self::PageRemovedFirstPageOpened => lang::get!(
                "The page has been removed from the form. The first page of a form is always shown, so the one that is now first has lost its condition."
            ),
            Self::NodeUpdatedConditionsIncomplete => lang::get!(
                "The element has been updated. Conditions that depended on it are no longer complete: check the elements they belong to."
            ),
            Self::NodeMovedConditionsIncomplete => lang::get!(
                "The element has been moved. Conditions that depended on where it was are no longer complete: check the elements they belong to."
            ),
            Self::NodeRemovedConditionsIncomplete => lang::get!(
                "The element has been removed from the form. Conditions that depended on it are no longer complete: check the elements they belong to."
            ),
            Self::LabelAdded => lang::get!("The label has been added."),
            Self::LabelUpdated => lang::get!("The label has been updated."),
            Self::LabelDeleted => lang::get!("The label has been deleted."),
            Self::ViewAdded => lang::get!("The view has been added."),
            Self::ViewRenamed => lang::get!("The view has been renamed."),
            Self::ViewDeleted => lang::get!("The view has been deleted."),
            Self::ExportTooLarge => lang::get!(
                "This view wasn't exported: it has more lines than such a spreadsheet holds. Export it as a CSV instead."
            ),
            Self::MemberInvited => lang::get!("An invitation has been sent. They will join once they accept it."),
            Self::MemberRemoved => lang::get!("The member has been removed."),
            Self::OwnerRemoved => lang::get!("The owner has been removed."),
            Self::OrganizationLeft => lang::get!("You have left the organisation."),
            Self::TeamLeft => lang::get!("You have left the team."),
            Self::ApplicationLeft => lang::get!("You no longer own the application."),
            Self::InvitationCancelled => lang::get!("The invitation has been cancelled."),
            Self::InvitationAccepted => lang::get!("You have accepted the invitation."),
            Self::InvitationDeclined => lang::get!("You have declined the invitation."),
            Self::LanguageChanged => lang::get!("Your language has been changed."),
            Self::PasswordChanged => lang::get!(
                "Your password has been changed. We've confirmed it by email and signed you out of your other sessions."
            ),
            Self::SessionEnded => lang::get!("That session has been signed out."),
            Self::OtherSessionsEnded => lang::get!("Your other sessions have been signed out."),
            Self::EmailAdded => lang::get!("The address has been added. We've sent it a link for you to confirm it."),
            Self::EmailRemoved => lang::get!("The address has been removed."),
            Self::PrimaryEmailChanged => {
                lang::get!("Your primary email address has been changed. We've told the previous one by email.")
            }
            Self::PasskeyAdded => lang::get!("The passkey has been added. We've confirmed it by email."),
            Self::PasskeyRemoved => lang::get!("The passkey has been removed. It no longer signs in to your account."),
            Self::TwoFactorEnabled => lang::get!(
                "Two-factor authentication is on. We've confirmed it by email and signed you out of your other sessions."
            ),
            Self::TwoFactorDisabled => lang::get!(
                "Two-factor authentication is off. We've confirmed it by email and signed you out of your other sessions."
            ),
            Self::TwoFactorReplaced => lang::get!(
                "Your previous authenticator no longer works. Set the new one up below to turn two-factor authentication back on."
            ),
            Self::RecoveryCodesRegenerated => {
                lang::get!("Your recovery codes have been replaced. The previous ones no longer work.")
            }
            Self::TwoFactorRequired => {
                lang::get!("Set up two-factor authentication to join or manage organisations and teams.")
            }
            Self::TwoFactorRequiredToAdminister => {
                lang::get!("Set up two-factor authentication to administer the platform.")
            }
            Self::SignInExpired => lang::get!("You took too long to enter your code. Sign in again."),
            Self::AccessTokenCreated => lang::get!("The access token has been created. We've confirmed it by email."),
            Self::AccessTokenRevoked => lang::get!("The access token has been revoked. It no longer works."),
            Self::ResetLinkSent => {
                lang::get!("If an account signs in with that address, we've sent it a link to choose a new password.")
            }
            Self::ResetLinkInvalid => lang::get!("That reset link is invalid or has expired. Ask for a new one below."),
            Self::PasswordReset => lang::get!(
                "Your password has been reset. We've confirmed it by email and signed you out everywhere else."
            ),
            Self::AccountLocked => lang::get!("This account is locked, so you have been signed out."),
            Self::UserLocked => {
                lang::get!("The account has been locked. Its sessions have ended and its access tokens are revoked.")
            }
            Self::UserUnlocked => lang::get!("The account has been unlocked. Its user can sign in again."),
            Self::AdministratorAdded => lang::get!("This account now administers the platform."),
            Self::AdministratorRemoved => lang::get!("This account no longer administers the platform."),
            Self::CreatorRequestSent => {
                lang::get!("Your request has been sent. You will get an email once it is answered.")
            }
            Self::CreatorRequestRefused => lang::get!("The request has been refused, and its user told why."),
            Self::CreatorAdded => lang::get!("This account can now create organisations, and its user has been told."),
            Self::CreatorRemoved => lang::get!("This account can no longer create organisations."),
        }
    }

    /// Whether it tells of something that wasn't done.
    fn is_refusal(self) -> bool {
        matches!(
            self,
            Self::SubmittedMeanwhile
                | Self::FormChangedMeanwhile
                | Self::CorrectionInConflict
                | Self::CorrectionClosedMeanwhile
                | Self::ReviewStartedMeanwhile
                | Self::AssessmentInConflict
                | Self::AssessmentClosedMeanwhile
                | Self::DecisionLacksAnswers
                | Self::CorrectionOpenAsOwner
                | Self::CorrectionOpenAsReviewer
                | Self::ApplicationChangedMeanwhile
                | Self::MoveNoLongerUndone
                | Self::ExportTooLarge
                | Self::VerificationLinkInvalid
                | Self::TwoFactorRequired
                | Self::TwoFactorRequiredToAdminister
                | Self::SignInExpired
                | Self::ResetLinkInvalid
                | Self::AccountLocked
        )
    }
}

impl From<Notice> for Shown {
    fn from(notice: Notice) -> Self {
        Self {
            message: notice.message(),
            is_refusal: notice.is_refusal(),
        }
    }
}
