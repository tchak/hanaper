use laravel::db;
use laravel::model::update;

use crate::models::{Application, ApplicationOwnership, Invites, User};

impl Application {
    /// Starts another application to the same repository in the name of the user, who owns this one,
    /// whatever state it is in. It is a draft, on the form as it is published by now, with a copy of
    /// the answers or without any: see `ApplicationChangeset::copy_from`. The owners who are kept, whose users
    /// are loaded, are invited to it, as nobody owns an application they didn't agree to.
    pub async fn duplicate(
        &self,
        user: &User,
        copies_answers: bool,
        kept: &[ApplicationOwnership],
    ) -> laravel::Result<Application> {
        db::transaction(async |_| {
            let repository = self.repository().first_or_fail().await?;
            let (mut duplicate, draft) = Application::open(&repository, user).await?;

            if copies_answers {
                // Nothing is written to it meanwhile: its rows are all counted by its next id. It is
                // locked after its repository, as a publication does.
                let source = self.locked().await?;

                update!(duplicate {
                    next_id: source.next_id
                })
                .await?;
                draft.copy_from(&source, user, &duplicate.schema().await?).await?;
            }

            for ownership in kept {
                if let Err(refusal) = duplicate.invite(&ownership.user.email, user).await? {
                    return Err(laravel::abort_with(409, refusal.message::<Application>()));
                }
            }

            Ok(duplicate)
        })
        .await
    }

    /// The people who own the application with the user.
    pub async fn co_owners(&self, user: &User) -> laravel::Result<Vec<ApplicationOwnership>> {
        self.ownerships()
            .filter(ApplicationOwnership::user_id.ne(user.id))
            .with(ApplicationOwnership::user)
            .order_by(ApplicationOwnership::created_at)
            .order_by(ApplicationOwnership::id)
            .get()
            .await
    }
}
