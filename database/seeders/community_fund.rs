//! A council's arts fund, whose form was published three times and has changes under way, with
//! two applications in each state.

use laravel::db::seeder;
use laravel::model::create;

use crate::models::{
    LabelColor, Organization, OrganizationMembership, Repository, RepositoryLabel, Team, TeamMembership, User,
    UserAgent,
};

mod applications;
mod form;
mod projects;

use super::users::{self, APPLICANT, MANAGER, REVIEWER};

/// The three sides of an application.
pub struct People {
    pub manager: User,
    pub reviewer: User,
    pub applicant: User,
    /// What the seeded changes were made from.
    pub agent: UserAgent,
}

#[seeder]
pub async fn community_fund() -> laravel::Result<()> {
    super::users().await?;

    let people = People {
        manager: users::named(MANAGER).await?,
        reviewer: users::named(REVIEWER).await?,
        applicant: users::named(APPLICANT).await?,
        agent: UserAgent::new("hanaper (seeder)"),
    };

    let mut repository = repository(&people).await?;
    let labels = labels(&repository).await?;

    form::first_revision(&repository).await?;
    repository.publish(&people.manager, &people.agent).await?;
    applications::decided_on_the_first_revision(&repository, &people, &labels).await?;

    form::second_revision(&repository).await?;
    repository.publish(&people.manager, &people.agent).await?;
    applications::sent_on_the_second_revision(&repository, &people, &labels).await?;

    form::third_revision(&repository).await?;
    repository.publish(&people.manager, &people.agent).await?;
    applications::sent_on_the_third_revision(&repository, &people, &labels).await?;

    form::changes_under_way(&repository).await
}

/// The repository of the council's organisation, which its grants team reviews.
async fn repository(people: &People) -> laravel::Result<Repository> {
    let organization = create!(Organization {
        name: "Northfield Borough Council",
        description: "Culture, leisure and community services for the borough of Northfield.",
        created_by_id: people.manager.id,
        memberships: [OrganizationMembership { user: &people.manager }],
    })
    .await?;

    let team = create!(Team {
        organization: &organization,
        name: "Culture and Communities Grants",
        description: "Assesses the applications to the council's arts and community funds.",
    })
    .await?;
    create!(TeamMembership {
        team: &team,
        user: &people.reviewer,
    })
    .await?;

    let repository = create!(Repository {
        organization: &organization,
        name: "Community Arts Fund 2027–28",
        description: "Grants of £500 to £15,000 for arts projects that bring the people of Northfield together.",
    })
    .await?;
    repository.change_draft_path("community-arts-fund").await?;
    repository.assign(&team).await?;

    Ok(repository)
}

/// What the reviewers mark the applications with.
pub struct Labels {
    pub shortlisted: RepositoryLabel,
    pub budget_check: RepositoryLabel,
    pub panel: RepositoryLabel,
    pub first_time: RepositoryLabel,
}

async fn labels(repository: &Repository) -> laravel::Result<Labels> {
    let label = async |name: &str, color: LabelColor| {
        create!(RepositoryLabel {
            repository,
            name,
            color
        })
        .await
    };

    Ok(Labels {
        shortlisted: label("Shortlisted", LabelColor::Green).await?,
        budget_check: label("Budget to check", LabelColor::Orange).await?,
        panel: label("Goes to the panel", LabelColor::Purple).await?,
        first_time: label("First-time applicant", LabelColor::Blue).await?,
    })
}
