use app::http::handlers::repositories;
use app::models::{
    self, ApplicationChangeset, ApplicationDocument, ApplicationHandover, ApplicationState, ChangesetKind, Decision,
    FieldKey, HandoverCause, HistoryEvent, Reader, Routed, Team, TeamMembership, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::repository_routing::{Fixture, browser, member_of, published, team, team_of};

/// A repository that sends whoever is under 30 to the juniors, with an application there, its owner
/// and the junior who reviews it.
async fn with_the_juniors() -> laravel::Result<(Fixture, models::Application, User, User)> {
    let fixture = published().await?;
    fixture.send(&fixture.juniors, fixture.on_age("<", 30)).await?;
    let (application, owner) = fixture.submitted(Some(10)).await?;
    let junior = member_of(&fixture.juniors).await?;

    Ok((fixture, application, owner, junior))
}

fn path(fixture: &Fixture, application: &models::Application) -> String {
    format!(
        "/repositories/{}/applications/{}",
        fixture.repository.id, application.id
    )
}

async fn fresh(application: &models::Application) -> laravel::Result<models::Application> {
    Ok(application.fresh().await?.expect("the application exists"))
}

async fn last_handover(application: &models::Application) -> laravel::Result<ApplicationHandover> {
    application
        .handovers()
        .order_by(ApplicationHandover::created_at.desc())
        .first_or_fail()
        .await
}

#[laravel::test]
async fn a_reviewer_moves_an_application_to_a_team_they_are_not_in(app: Application) -> laravel::Result<()> {
    let (fixture, application, _, junior) = with_the_juniors().await?;
    let senior = member_of(&fixture.seniors).await?;
    let both = User::factory().create().await?;
    for team in [&fixture.juniors, &fixture.seniors] {
        create!(TeamMembership { team, user: &both }).await?;
    }
    for reviewer in [&junior, &both] {
        ApplicationChangeset::open(&application, ChangesetKind::Review, reviewer).await?;
    }
    let path = path(&fixture, &application);

    app.get(&path)
        .acting_as(&junior)
        .await
        .assert_inertia()
        .has_count("handover.teams", 2)
        .equals("handover.teams.0.name", "Generalists")
        .equals("handover.teams.1.name", "Seniors")
        .equals("handover.is_manual", false)
        .equals("handover.automatic_team", Option::<String>::None);

    app.post(format!("{path}/handover"))
        .acting_as(&junior)
        .form([("team_id", fixture.seniors.id)])
        .await
        .assert_redirect_to_route(repositories::applications::index, &fixture.repository);

    let moved = fresh(&application).await?;
    assert_eq!(team_of(&moved).await?, "Seniors");
    assert_eq!(moved.routed, Routed::Manually);
    assert_eq!(moved.state, ApplicationState::Submitted);

    let handover = last_handover(&moved).await?;
    assert_eq!(handover.cause, HandoverCause::Move);
    assert_eq!(handover.from_team_id, Some(fixture.juniors.id));
    assert_eq!(handover.to_team_id, Some(fixture.seniors.id));
    assert_eq!(handover.user_id, junior.id);

    // What was open goes with the access to the application.
    let open = async |user: &User| ApplicationChangeset::open_of(&moved, ChangesetKind::Review, user).await;
    assert!(open(&junior).await?.is_none());
    assert!(open(&both).await?.is_some());

    app.get(&path).acting_as(&junior).await.assert_not_found();
    app.get(&path)
        .acting_as(&senior)
        .await
        .assert_inertia()
        .has_count("history", 2)
        .equals("history.0.team", "Juniors")
        .equals("history.1.type", "handover")
        .equals("history.1.cause", "move")
        .equals("history.1.from_team", "Juniors")
        .equals("history.1.to_team", "Seniors")
        .equals("history.1.user", junior.email.as_str())
        .equals("handover.is_manual", true)
        .equals("handover.automatic_team", "Juniors");

    let told = moved.history(Reader::Applicant).await?;
    assert!(
        told.iter()
            .all(|entry| !matches!(entry.event, HistoryEvent::Handover { .. }))
    );

    Ok(())
}

#[laravel::test]
async fn what_an_owner_corrects_leaves_a_moved_application_where_it_is(_app: Application) -> laravel::Result<()> {
    let (fixture, mut application, owner, junior) = with_the_juniors().await?;
    application.move_to(&fixture.seniors, &junior, &browser()).await?;

    fixture
        .correct(&application, ChangesetKind::OwnerCorrection, &owner, 40)
        .await?;

    assert_eq!(team_of(&application).await?, "Seniors");

    Ok(())
}

#[laravel::test]
async fn an_application_is_moved_until_it_is_decided_on(app: Application) -> laravel::Result<()> {
    let (fixture, mut application, _, junior) = with_the_juniors().await?;
    let senior = member_of(&fixture.seniors).await?;
    let path = path(&fixture, &application);

    application.start_review(&junior, &browser()).await?;
    app.post(format!("{path}/handover"))
        .acting_as(&junior)
        .form([("team_id", fixture.seniors.id)])
        .await;

    let mut application = fresh(&application).await?;
    assert_eq!(team_of(&application).await?, "Seniors");
    assert_eq!(application.state, ApplicationState::UnderReview);

    application
        .decide(Decision::Approved, None, &senior, &browser())
        .await?;
    app.get(&path)
        .acting_as(&senior)
        .await
        .assert_inertia()
        .has_count("handover.teams", 0);
    app.post(format!("{path}/handover"))
        .acting_as(&senior)
        .form([("team_id", fixture.juniors.id)])
        .await
        .assert_redirect();

    assert_eq!(team_of(&application).await?, "Seniors");
    assert!(
        application
            .move_to(&fixture.juniors, &senior, &browser())
            .await
            .is_err()
    );

    Ok(())
}

#[laravel::test]
async fn an_application_only_goes_to_another_team_that_can_review_it(app: Application) -> laravel::Result<()> {
    let (fixture, application, _, junior) = with_the_juniors().await?;
    let empty = create!(Team::factory() {
        organization: &fixture.organization,
        name: "Empty"
    })
    .await?;
    fixture.repository.assign(&empty).await?;
    let unassigned = team(&fixture.organization, "Unassigned").await?;

    for refused in [&fixture.juniors, &empty, &unassigned] {
        app.post(format!("{}/handover", path(&fixture, &application)))
            .acting_as(&junior)
            .form([("team_id", refused.id)])
            .await
            .assert_invalid(&["team_id"]);
    }

    assert_eq!(team_of(&application).await?, "Juniors");

    Ok(())
}

#[laravel::test]
async fn only_its_reviewers_move_an_application(app: Application) -> laravel::Result<()> {
    let (fixture, application, owner, _) = with_the_juniors().await?;
    let senior = member_of(&fixture.seniors).await?;
    let path = path(&fixture, &application);

    app.post(format!("{path}/handover"))
        .form([("team_id", fixture.seniors.id)])
        .await
        .assert_redirect();
    for other in [&owner, &senior, &fixture.manager] {
        app.post(format!("{path}/handover"))
            .acting_as(other)
            .form([("team_id", fixture.seniors.id)])
            .await
            .assert_not_found();
        app.post(format!("{path}/automatic-routing"))
            .acting_as(other)
            .await
            .assert_not_found();
    }

    assert_eq!(team_of(&application).await?, "Juniors");
    assert_eq!(application.handovers().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_moved_application_goes_back_where_its_answers_send_it(app: Application) -> laravel::Result<()> {
    let (fixture, mut application, owner, junior) = with_the_juniors().await?;
    let senior = member_of(&fixture.seniors).await?;
    application.move_to(&fixture.seniors, &junior, &browser()).await?;
    let path = path(&fixture, &application);

    app.post(format!("{path}/automatic-routing"))
        .acting_as(&senior)
        .await
        .assert_redirect_to_route(repositories::applications::index, &fixture.repository);

    let application = fresh(&application).await?;
    assert_eq!(team_of(&application).await?, "Juniors");
    assert_eq!(application.routed, Routed::Automatically);
    assert_eq!(
        last_handover(&application).await?.cause,
        HandoverCause::AutomaticRouting
    );

    fixture
        .correct(&application, ChangesetKind::OwnerCorrection, &owner, 40)
        .await?;
    assert_eq!(team_of(&application).await?, "Generalists");

    Ok(())
}

#[laravel::test]
async fn without_conditions_automatic_routing_leaves_the_application_with_its_team(
    app: Application,
) -> laravel::Result<()> {
    let (fixture, mut application, _, junior) = with_the_juniors().await?;
    let senior = member_of(&fixture.seniors).await?;
    application.move_to(&fixture.seniors, &junior, &browser()).await?;
    fixture.repository.remove_routing_rule(&fixture.juniors).await?;

    app.post(format!("{}/automatic-routing", path(&fixture, &application)))
        .acting_as(&senior)
        .await
        .assert_redirect_to_route(repositories::applications::show, (&fixture.repository, &application));

    let application = fresh(&application).await?;
    assert_eq!(team_of(&application).await?, "Seniors");
    assert_eq!(application.routed, Routed::Automatically);

    Ok(())
}

#[laravel::test]
async fn the_pdf_for_the_reviewers_tells_of_the_moves(_app: Application) -> laravel::Result<()> {
    let (fixture, mut application, _, junior) = with_the_juniors().await?;
    let senior = member_of(&fixture.seniors).await?;
    application.move_to(&fixture.seniors, &junior, &browser()).await?;
    application.route_automatically(&senior, &browser()).await?;

    let document = ApplicationDocument::of(&application, Reader::Reviewer).await?;

    assert_eq!(
        serde_json::to_value(&document)?["history"].as_array().map(Vec::len),
        Some(3)
    );
    assert!(document.render().await?.starts_with(b"%PDF-"));

    Ok(())
}

#[laravel::test]
async fn a_team_with_an_application_to_review_keeps_a_member(_app: Application) -> laravel::Result<()> {
    let (fixture, mut application, _, junior) = with_the_juniors().await?;
    let senior = member_of(&fixture.seniors).await?;
    assert!(!fixture.seniors.is_relied_on().await?);

    application.move_to(&fixture.seniors, &junior, &browser()).await?;
    assert!(fixture.seniors.is_relied_on().await?);

    application.start_review(&senior, &browser()).await?;
    application
        .decide(Decision::Approved, None, &senior, &browser())
        .await?;
    assert!(!fixture.seniors.is_relied_on().await?);

    Ok(())
}

/// Whether the list of the applications of the repository has the reviewer undo a move.
async fn can_undo(app: &Application, fixture: &Fixture, reviewer: &User) -> laravel::Result<bool> {
    let moved = fixture.repository.applications_to_take_back(reviewer).await?;
    let count = moved.count().await? as usize;

    app.get(format!("/repositories/{}/applications", fixture.repository.id))
        .acting_as(reviewer)
        .await
        .assert_inertia()
        .has_count("moved", count);

    Ok(count > 0)
}

#[laravel::test]
async fn a_reviewer_undoes_a_move_to_a_team_they_are_not_in(app: Application) -> laravel::Result<()> {
    let (fixture, application, owner, junior) = with_the_juniors().await?;
    let handover = format!("{}/handover", path(&fixture, &application));

    app.post(&handover)
        .acting_as(&junior)
        .form([("team_id", fixture.seniors.id)])
        .await;
    app.get(format!("/repositories/{}/applications", fixture.repository.id))
        .acting_as(&junior)
        .await
        .assert_inertia()
        .has_count("moved", 1)
        .equals("moved.0.id", application.id)
        .equals("moved.0.submitted_by", owner.email.as_str())
        .equals("moved.0.team", "Seniors");

    app.travel(29.minutes());
    app.delete(&handover)
        .acting_as(&junior)
        .await
        .assert_redirect_to_route(repositories::applications::show, (&fixture.repository, &application));

    let application = fresh(&application).await?;
    assert_eq!(team_of(&application).await?, "Juniors");
    assert_eq!(application.routed, Routed::Automatically);
    assert_eq!(last_handover(&application).await?.cause, HandoverCause::Undo);

    // What was undone isn't undone again.
    assert!(!can_undo(&app, &fixture, &junior).await?);
    app.delete(&handover).acting_as(&junior).await.assert_redirect();
    assert_eq!(application.handovers().count().await?, 3);

    Ok(())
}

#[laravel::test]
async fn undoing_a_move_leaves_the_one_before(app: Application) -> laravel::Result<()> {
    let (fixture, mut application, _, junior) = with_the_juniors().await?;
    create!(TeamMembership {
        team: &fixture.seniors,
        user: &junior
    })
    .await?;
    let generalists = Team::query()
        .filter(Team::name.eq("Generalists"))
        .first_or_fail()
        .await?;

    application.move_to(&fixture.seniors, &junior, &browser()).await?;
    app.travel(1.minutes());
    application.move_to(&generalists, &junior, &browser()).await?;
    app.travel(1.minutes());
    application.undo_move(&junior, &browser()).await?;

    assert_eq!(team_of(&application).await?, "Seniors");
    assert_eq!(application.routed, Routed::Manually);

    Ok(())
}

#[laravel::test]
async fn a_move_is_undone_within_half_an_hour(app: Application) -> laravel::Result<()> {
    let (fixture, mut application, _, junior) = with_the_juniors().await?;
    application.move_to(&fixture.seniors, &junior, &browser()).await?;
    assert!(can_undo(&app, &fixture, &junior).await?);

    app.travel(31.minutes());

    assert!(!can_undo(&app, &fixture, &junior).await?);
    app.delete(format!("{}/handover", path(&fixture, &application)))
        .acting_as(&junior)
        .await
        .assert_redirect_to_route(repositories::applications::index, &fixture.repository);
    assert!(application.undo_move(&junior, &browser()).await.is_err());
    assert_eq!(team_of(&application).await?, "Seniors");

    Ok(())
}

#[laravel::test]
async fn a_move_is_no_longer_undone_once_the_other_team_reviews(app: Application) -> laravel::Result<()> {
    let (fixture, mut started, _, junior) = with_the_juniors().await?;
    let senior = member_of(&fixture.seniors).await?;
    let generalists = Team::query()
        .filter(Team::name.eq("Generalists"))
        .first_or_fail()
        .await?;
    let (mut answered, owner) = fixture.submitted(Some(10)).await?;
    let (mut moved_on, _) = fixture.submitted(Some(10)).await?;
    for application in [&mut started, &mut answered, &mut moved_on] {
        application.move_to(&fixture.seniors, &junior, &browser()).await?;
    }
    app.travel(1.minutes());
    let left = async || {
        let left = fixture.repository.applications_to_take_back(&junior).await?;

        left.count().await
    };
    assert_eq!(left().await?, 3);

    // What its owners do doesn't count, nor what a reviewer hasn't submitted.
    fixture
        .correct(&answered, ChangesetKind::OwnerCorrection, &owner, 11)
        .await?;
    let score = FieldKey {
        node: fixture.score.clone(),
        row: None,
    };
    ApplicationChangeset::open(&answered, ChangesetKind::Review, &senior)
        .await?
        .write_answer(&senior, &score, Some(json!(5)), 2)
        .await?;
    assert_eq!(left().await?, 3);

    ApplicationChangeset::merge(&answered, ChangesetKind::Review, &senior, &browser()).await?;
    assert_eq!(left().await?, 2);
    started.start_review(&senior, &browser()).await?;
    assert_eq!(left().await?, 1);
    moved_on.move_to(&generalists, &senior, &browser()).await?;
    assert_eq!(left().await?, 0);

    Ok(())
}

#[laravel::test]
async fn only_who_moved_it_and_could_review_it_again_undoes_a_move(app: Application) -> laravel::Result<()> {
    let (fixture, mut application, owner, junior) = with_the_juniors().await?;
    let senior = member_of(&fixture.seniors).await?;
    let other = User::factory().create().await?;
    create!(TeamMembership {
        team: &fixture.juniors,
        user: &other
    })
    .await?;
    application.move_to(&fixture.seniors, &junior, &browser()).await?;

    for user in [&owner, &senior, &other, &fixture.manager] {
        app.delete(format!("{}/handover", path(&fixture, &application)))
            .acting_as(user)
            .await
            .assert_not_found();
    }

    let membership = fixture
        .juniors
        .memberships()
        .filter(TeamMembership::user_id.eq(junior.id))
        .first_or_fail()
        .await?;
    fixture.juniors.remove_member(membership).await?;
    assert!(application.undo_move(&junior, &browser()).await.is_err());
    assert_eq!(team_of(&application).await?, "Seniors");

    Ok(())
}

#[laravel::test]
async fn an_application_does_not_go_back_to_a_team_that_was_unassigned(_app: Application) -> laravel::Result<()> {
    let (fixture, mut application, _, junior) = with_the_juniors().await?;
    application.move_to(&fixture.seniors, &junior, &browser()).await?;
    fixture.repository.unassign(&fixture.juniors).await?;

    assert!(application.undo_move(&junior, &browser()).await.is_err());

    Ok(())
}
