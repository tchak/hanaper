use app::console::forget_what_was_left;
use app::mail::{Day, DraftExpiring};
use app::models::retention::{expiry_of, warn_of_expiring_drafts};
use app::models::{
    self, ApplicationChangeset, ApplicationOwnership, FieldKey, Repository, User, UserAgent, UserEmail, UserSession,
};
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;

use crate::support::{answer_name, labelled};

/// A draft of the user's, to a repository that asks for a name.
async fn draft_of(user: &User) -> laravel::Result<models::Application> {
    let repository = create!(Repository::factory().with_form().published() {
        name: "Research grant"
    })
    .await?;

    models::Application::start(&repository, user).await
}

async fn unconfirmed() -> laravel::Result<User> {
    User::factory().unverified().create().await
}

/// Whether the deletion of the day, then the warnings of the morning, leave the draft.
async fn is_kept(application: &models::Application) -> laravel::Result<bool> {
    forget_what_was_left().await?;
    warn_of_expiring_drafts().await?;

    Ok(application.fresh().await?.is_some())
}

#[laravel::test]
async fn a_draft_nobody_confirmed_is_deleted_a_week_after_its_last_change(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = unconfirmed().await?;
    let application = draft_of(&user).await?;

    app.travel(6.days());
    answer_name(&application, &user).await?;
    app.travel(6.days());
    assert!(is_kept(&application).await?);

    // Taking the answer back is a change too, though it leaves nothing.
    let name = FieldKey {
        node: labelled(&application.schema().await?, "Name"),
        row: None,
    };
    ApplicationChangeset::draft_of(&application)
        .await?
        .revert_answer(&name)
        .await?;
    app.travel(6.days());
    assert!(is_kept(&application).await?);

    // Its account has an application until then, and goes along with it.
    app.travel(1.day());
    assert!(!is_kept(&application).await?);
    app.assert_model_missing(&user).await;
    app.assert_database_count("application_ownerships", 0).await;

    // Nobody is written to at an address that may be somebody else's.
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn the_owners_of_a_draft_are_warned_a_week_before_it_is_deleted(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let owner = create!(User::factory() { email: "abigail@example.com" }).await?;
    let other = create!(User::factory() { email: "taylor@example.com" }).await?;
    let application = draft_of(&owner).await?;
    create!(ApplicationOwnership {
        application: &application,
        user: &other
    })
    .await?;
    let expires_at = laravel::now().plus(2.months());

    app.travel(50.days());
    assert!(is_kept(&application).await?);
    mail.assert_nothing_sent();

    // The two months are of 59 to 62 days.
    app.travel(5.days());
    assert!(is_kept(&application).await?);
    assert!(is_kept(&application).await?);
    mail.assert_queued_times::<DraftExpiring>(2);
    for owner in [&owner, &other] {
        mail.assert_queued_where::<DraftExpiring>(|queued| {
            queued.has_to(&owner.email)
                && queued.subject() == "Your application to Research grant is about to be deleted"
                && queued.mailable().expires_on.to_string()
                    == Day(expires_at.timestamp().max(laravel::now().plus(7.days()).timestamp())).to_string()
        });
    }

    // Written to again, it is kept as long as before, and its owners are told again.
    answer_name(&application, &owner).await?;
    app.travel(50.days());
    assert!(is_kept(&application).await?);
    mail.assert_queued_times::<DraftExpiring>(2);
    app.travel(5.days());
    assert!(is_kept(&application).await?);
    mail.assert_queued_times::<DraftExpiring>(4);

    app.travel(7.days());
    assert!(!is_kept(&application).await?);
    app.assert_model_exists(&owner).await;

    Ok(())
}

#[laravel::test]
async fn a_draft_whose_owners_cannot_be_told_leaves_the_others_to_be(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    // No email can be written to such an address.
    let unreachable = create!(User::factory() { email: "nobody" }).await?;
    let owner = User::factory().create().await?;
    let untold = draft_of(&unreachable).await?;
    let told = draft_of(&owner).await?;

    app.travel(55.days());
    assert!(warn_of_expiring_drafts().await.is_err());

    mail.assert_queued_times::<DraftExpiring>(1);
    mail.assert_queued_where::<DraftExpiring>(|queued| queued.has_to(&owner.email));
    assert!(told.fresh().await?.expect("the draft").expiry_warned_at.is_some());
    assert_eq!(untold.fresh().await?.expect("the draft").expiry_warned_at, None);

    Ok(())
}

/// Answers are saved several at once, each with a shared lock on the application: were they to write
/// to it, they could wait for each other for good.
#[laravel::test]
async fn an_answer_saved_after_a_warning_leaves_the_application_as_it_is(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let application = draft_of(&user).await?;

    app.travel(55.days());
    warn_of_expiring_drafts().await?;
    let warned = application.fresh().await?.expect("the draft is kept");
    assert!(warned.expiry_warned_at.is_some());

    app.travel(1.day());
    answer_name(&application, &user).await?;
    let answered = application.fresh().await?.expect("the draft is kept");
    assert_eq!(answered.expiry_warned_at, warned.expiry_warned_at);
    assert_eq!(answered.updated_at, warned.updated_at);

    // The warning no longer counts: it is kept for as long as any other from then on.
    let draft = ApplicationChangeset::draft_of(&answered).await?;
    assert_eq!(
        expiry_of(&answered, &draft).await?,
        draft
            .updated_at
            .to_zoned_datetime(TimeZone::UTC)
            .plus(2.months())
            .timestamp()
    );

    Ok(())
}

#[laravel::test]
async fn a_draft_is_not_deleted_before_its_owners_had_a_week_of_warning(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let application = draft_of(&user).await?;

    // The scheduler didn't run all that time.
    app.travel(100.days());
    assert!(is_kept(&application).await?);
    app.travel(6.days());
    assert!(is_kept(&application).await?);
    app.travel(1.day());
    assert!(!is_kept(&application).await?);

    Ok(())
}

#[laravel::test]
async fn an_application_that_was_submitted_is_kept(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mut application = draft_of(&user).await?;
    answer_name(&application, &user).await?;
    application.submit(&user, &UserAgent::new("Firefox")).await?;
    let mail = mail::fake();

    app.travel(400.days());
    assert!(is_kept(&application).await?);
    app.travel(8.days());
    assert!(is_kept(&application).await?);
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn an_owner_is_told_until_when_their_draft_is_kept(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let user = User::factory().create().await?;
    let newcomer = unconfirmed().await?;
    let now = laravel::now();

    for (owner, kept_until) in [(&user, now.plus(2.months())), (&newcomer, now.plus(7.days()))] {
        let application = draft_of(owner).await?;

        app.get(format!("/applications/{}", application.id))
            .acting_as(owner)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("application.expires_at", kept_until.timestamp());
    }

    Ok(())
}

#[laravel::test]
async fn addresses_nobody_confirmed_are_deleted_after_a_week(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let add = async |email: &str, verified_at: Option<Timestamp>| {
        create!(UserEmail {
            user: &user,
            email,
            verified_at
        })
        .await
    };
    let unconfirmed = add("taylor@example.com", None).await?;
    let confirmed = add("taylor@work.example", Some(laravel::now().timestamp())).await?;

    app.travel(6.days());
    let recent = add("taylor@club.example", None).await?;
    forget_what_was_left().await?;
    app.assert_model_exists(&unconfirmed).await;

    app.travel(1.day());
    forget_what_was_left().await?;
    app.assert_model_missing(&unconfirmed).await;
    app.assert_model_exists(&confirmed).await;
    app.assert_model_exists(&recent).await;
    app.assert_model_exists(&user).await;

    Ok(())
}

#[laravel::test]
async fn accounts_nobody_confirmed_are_deleted_after_a_week(app: Application) -> laravel::Result<()> {
    let abandoned = unconfirmed().await?;
    let confirmed = User::factory().create().await?;
    // Known by another address, which they confirmed.
    let known = unconfirmed().await?;
    create!(UserEmail {
        user: &known,
        email: "taylor@work.example",
        verified_at: laravel::now()
    })
    .await?;
    let applicant = unconfirmed().await?;
    for user in [&abandoned, &confirmed] {
        create!(UserSession {
            id: user.id.to_string(),
            user_id: user.id,
            payload: "",
            last_activity: laravel::now(),
        })
        .await?;
    }

    app.travel(6.days());
    let application = draft_of(&applicant).await?;
    let recent = unconfirmed().await?;
    forget_what_was_left().await?;
    app.assert_model_exists(&abandoned).await;

    app.travel(1.day());
    forget_what_was_left().await?;
    app.assert_model_missing(&abandoned).await;
    app.assert_database_missing("user_emails", json!({ "email": abandoned.email }))
        .await;
    app.assert_database_count("sessions", 1).await;
    for kept in [&confirmed, &known, &applicant, &recent] {
        app.assert_model_exists(kept).await;
    }
    app.assert_model_exists(&application).await;

    // Whoever confirms their address keeps the account and the draft.
    let mut applicant = applicant;
    update!(applicant {
        email_verified_at: laravel::now()
    })
    .await?;
    app.travel(7.days());
    assert!(is_kept(&application).await?);

    Ok(())
}
