//! The applicant's applications, two in each state, each taken there the way the app takes it:
//! answered in its draft, submitted, put under review and decided on. Their owners would be
//! emailed of each change, so the changes are made without the events that send them.

use laravel::model;
use laravel::str;
use serde_json::{Value, json};

use super::form::{TOWNS, labelled};
use super::projects::{
    CARNIVAL, CARNIVAL_AGAIN, CHOIR, CRAFTS, DANCE, FILMS, HARVEST_FAIR, MAKERSPACE, MURAL, POETRY, Project,
    SHAKESPEARE, SINGING,
};
use super::{Labels, People};
use crate::models::schema::{Node, NodeId, OptionId};
use crate::models::{
    Application, ApplicationChangeset, Decision, FieldKey, OptionSet, Repository, RepositoryLabel, RowId, RowRef,
    Schema, User,
};

/// One approved, one rejected and one dismissed while the first revision was published.
pub async fn decided_on_the_first_revision(
    repository: &Repository,
    people: &People,
    labels: &Labels,
) -> laravel::Result<()> {
    let choir = apply(repository, people, &CHOIR, Fate::Decided(Decision::Approved, None)).await?;
    label(&choir, &[&labels.shortlisted]).await?;

    let makerspace = apply(
        repository,
        people,
        &MAKERSPACE,
        Fate::Decided(
            Decision::Rejected,
            Some("Most of the budget is for equipment, which the fund doesn't pay for. You are welcome to apply again for the workshops alone."),
        ),
    )
    .await?;
    label(&makerspace, &[&labels.budget_check]).await?;

    apply(
        repository,
        people,
        &SHAKESPEARE,
        Fate::Decided(
            Decision::Dismissed,
            Some("Harrowgate Park is outside the borough of Northfield, where projects have to take place."),
        ),
    )
    .await?;

    Ok(())
}

/// One approved, one rejected and one dismissed on the second revision, and one submitted and one
/// put under review before the third was published, which they answer now.
pub async fn sent_on_the_second_revision(
    repository: &Repository,
    people: &People,
    labels: &Labels,
) -> laravel::Result<()> {
    let mural = apply(repository, people, &MURAL, Fate::Decided(Decision::Approved, None)).await?;
    label(&mural, &[&labels.shortlisted]).await?;

    apply(
        repository,
        people,
        &HARVEST_FAIR,
        Fate::Decided(
            Decision::Rejected,
            Some(
                "The panel felt the fair has too little arts activity compared with the other applications this round.",
            ),
        ),
    )
    .await?;

    let carnival = apply(repository, people, &CARNIVAL, Fate::UnderReview).await?;
    label(&carnival, &[&labels.panel, &labels.budget_check]).await?;

    apply(
        repository,
        people,
        &CARNIVAL_AGAIN,
        Fate::Decided(
            Decision::Dismissed,
            Some("This is an earlier copy of the carnival's application, which we are assessing instead."),
        ),
    )
    .await?;

    apply(repository, people, &POETRY, Fate::Submitted).await?;

    Ok(())
}

/// One under review, one submitted, and two drafts: one all but done, and one barely started.
pub async fn sent_on_the_third_revision(
    repository: &Repository,
    people: &People,
    labels: &Labels,
) -> laravel::Result<()> {
    let singing = apply(repository, people, &SINGING, Fate::UnderReview).await?;
    label(&singing, &[&labels.first_time]).await?;

    apply(repository, people, &FILMS, Fate::Submitted).await?;
    apply(repository, people, &DANCE, Fate::Drafted).await?;
    apply(repository, people, &CRAFTS, Fate::Started).await?;

    Ok(())
}

/// Where the application is left.
enum Fate {
    /// Only the organisation is answered.
    Started,
    /// Answered but for the declaration.
    Drafted,
    Submitted,
    UnderReview,
    Decided(Decision, Option<&'static str>),
}

async fn apply(
    repository: &Repository,
    people: &People,
    project: &Project,
    fate: Fate,
) -> laravel::Result<Application> {
    model::without_events(async {
        let mut application = Application::start(repository, &people.applicant).await?;
        let draft = Draft::of(&application, &people.applicant).await?;

        organisation(&draft, project).await?;

        if matches!(fate, Fate::Started) {
            return Ok(application);
        }

        contact(&draft, project).await?;
        about(&draft, project).await?;
        delivery(&draft, project).await?;
        budget(&draft, project).await?;

        if matches!(fate, Fate::Drafted) {
            return Ok(application);
        }

        declaration(&draft, project).await?;
        application.submit(&people.applicant, &people.agent).await?;

        if matches!(fate, Fate::Submitted) {
            return Ok(application);
        }

        application.start_review(&people.reviewer, &people.agent).await?;

        if let Fate::Decided(decision, reason) = fate {
            application
                .decide(decision, reason, &people.reviewer, &people.agent)
                .await?;
        }

        Ok(application)
    })
    .await
}

async fn label(application: &Application, labels: &[&RepositoryLabel]) -> laravel::Result<()> {
    application
        .labels()
        .attach_missing(labels.iter().map(|label| label.id).collect::<Vec<_>>())
        .await?;

    Ok(())
}

async fn organisation(draft: &Draft<'_>, project: &Project) -> laravel::Result<()> {
    draft.answer("Organisation name", json!(project.organisation)).await?;
    draft.choose("Legal status", project.legal_status).await?;
    draft
        .answer_if("Registered charity number", project.charity_number)
        .await?;
    draft.answer("Year founded", json!(project.founded)).await?;
    draft
        .answer_if("Tell us about the work you have done so far", project.track_record)
        .await?;

    if draft.has("Website or social media") {
        draft.answer_if("Website or social media", project.website).await?;
    }

    let (_, ward, _) = TOWNS
        .iter()
        .find(|(town, ..)| *town == project.town)
        .expect("the project is in one of the towns");

    draft.answer("Address line 1", json!(project.address)).await?;
    draft.choose("Town or village", project.town).await?;
    draft.answer("Ward", json!(ward)).await?;
    draft.answer("Postcode", json!(project.postcode)).await
}

async fn contact(draft: &Draft<'_>, project: &Project) -> laravel::Result<()> {
    let contact = &project.contact;

    draft.answer("Contact name", json!(contact.name)).await?;
    draft.answer("Role in the organisation", json!(contact.role)).await?;
    draft.answer("Email address", json!(contact.email)).await?;
    draft.answer_if("Phone number", contact.phone).await?;
    draft
        .answer("I am authorised to apply on behalf of the organisation", json!(true))
        .await
}

async fn about(draft: &Draft<'_>, project: &Project) -> laravel::Result<()> {
    draft.answer("Project title", json!(project.title)).await?;
    draft.answer("Project summary", json!(project.summary)).await?;
    draft.choose_many("Art forms", project.art_forms).await?;
    draft.answer("Start date", json!(project.starts)).await?;
    draft.answer("End date", json!(project.ends)).await?;
    draft
        .answer("Expected participants", json!(project.participants))
        .await?;

    if let Some(audience) = project.audience {
        draft.answer("Expected audience", json!(audience)).await?;
    }

    draft.choose_many("Groups the project reaches", project.groups).await?;
    draft
        .answer_if("How will you reach these groups?", project.outreach)
        .await
}

/// The page the second revision added, which an application to the first doesn't have.
async fn delivery(draft: &Draft<'_>, project: &Project) -> laravel::Result<()> {
    if !draft.has("Delivery") {
        return Ok(());
    }

    if let Some(hours) = project.volunteer_hours {
        draft.answer("Volunteer time", json!(hours)).await?;
    }
    if let Some(outdoors) = project.outdoors {
        draft.answer("Share of the activity outdoors", json!(outdoors)).await?;
    }

    for (index, venue) in project.venues.iter().enumerate() {
        let row = draft.add_row("Venues", index).await?;
        let row = Some(&row);

        draft.answer_in(row, "Venue name", json!(venue.name)).await?;
        draft.choose_in(row, "Kind of venue", venue.kind).await?;

        if let Some(capacity) = venue.capacity {
            draft.answer_in(row, "Capacity", json!(capacity)).await?;
        }
        if let Some(distance) = venue.bus_stop {
            draft
                .answer_in(row, "Distance from the nearest bus stop", json!(distance))
                .await?;
        }

        draft.answer_in(row, "Step-free access", json!(venue.step_free)).await?;

        if let Some(access) = venue.access {
            draft
                .answer_in(row, "How will you make the venue accessible?", json!(access))
                .await?;
        }
    }

    if let Some(workshops) = &project.workshops {
        draft.answer("The project includes workshops", json!(true)).await?;
        draft.answer("Number of sessions", json!(workshops.sessions)).await?;
        draft.answer("Length of a session", json!(workshops.length)).await?;
        draft
            .answer("Number of facilitators", json!(workshops.facilitators))
            .await?;
        draft
            .answer("Facilitators hold an enhanced DBS check", json!(workshops.checked))
            .await?;

        if let Some((reviewed, lead)) = workshops.safeguarding {
            draft.answer("We have a safeguarding policy", json!(true)).await?;
            draft.answer("Policy last reviewed", json!(reviewed)).await?;
            draft.answer("Designated safeguarding lead", json!(lead)).await?;
        }
    }

    for (index, event) in project.events.iter().enumerate() {
        let row = draft.add_row("Public events", index).await?;
        let row = Some(&row);

        draft.answer_in(row, "Event name", json!(event.name)).await?;
        draft.answer_in(row, "Date and time", json!(event.at)).await?;
        draft.choose_in(row, "Ticketing", event.ticketing).await?;

        if let Some(price) = event.price {
            draft.answer_in(row, "Ticket price (£)", json!(price)).await?;
        }
    }

    Ok(())
}

async fn budget(draft: &Draft<'_>, project: &Project) -> laravel::Result<()> {
    draft
        .answer("Total project cost (£)", json!(project.total_cost()))
        .await?;
    draft.answer("Amount requested (£)", json!(project.requested())).await?;

    for (index, line) in project.budget.iter().enumerate() {
        let row = draft.add_row("Budget breakdown", index).await?;
        let row = Some(&row);

        draft.answer_in(row, "Item", json!(line.item)).await?;
        draft.choose_in(row, "Category", line.category).await?;
        draft.answer_in(row, "Cost (£)", json!(line.cost)).await?;
    }

    if let Some(funding) = &project.other_funding {
        draft
            .answer("Other funding is part of the project", json!(true))
            .await?;
        draft.answer("Funder", json!(funding.funder)).await?;
        draft.answer("Amount (£)", json!(funding.amount)).await?;
        draft.choose("Status of the funding", funding.status).await?;
    }

    Ok(())
}

async fn declaration(draft: &Draft<'_>, project: &Project) -> laravel::Result<()> {
    draft
        .answer("The information in this application is correct", json!(true))
        .await?;
    draft
        .answer("I agree to the terms and conditions of the fund", json!(true))
        .await?;
    draft
        .answer("The council may share news of the project", json!(project.shares_news))
        .await
}

/// The draft of an application, answered by its owner field by field, by the labels of the
/// form of the revision it answers.
struct Draft<'a> {
    owner: &'a User,
    changeset: ApplicationChangeset,
    schema: Schema,
}

impl<'a> Draft<'a> {
    async fn of(application: &Application, owner: &'a User) -> laravel::Result<Draft<'a>> {
        Ok(Draft {
            owner,
            changeset: ApplicationChangeset::draft_of(application).await?,
            schema: application.schema().await?,
        })
    }

    fn has(&self, label: &str) -> bool {
        self.schema
            .placed()
            .iter()
            .any(|place| place.node.attributes.label == label)
    }

    async fn answer(&self, label: &str, value: Value) -> laravel::Result<()> {
        self.answer_in(None, label, value).await
    }

    async fn answer_if(&self, label: &str, text: Option<&str>) -> laravel::Result<()> {
        match text {
            Some(text) => self.answer(label, json!(text)).await,
            None => Ok(()),
        }
    }

    async fn answer_in(&self, row: Option<&RowId>, label: &str, value: Value) -> laravel::Result<()> {
        let key = FieldKey {
            node: labelled(&self.schema, label),
            row: row.cloned().map(RowRef::Id),
        };

        // Nothing is merged yet, so the draft is written from main at sequence 0.
        self.changeset.write_answer(self.owner, &key, Some(value), 0).await?;

        Ok(())
    }

    async fn choose(&self, label: &str, option: &str) -> laravel::Result<()> {
        self.choose_in(None, label, option).await
    }

    async fn choose_in(&self, row: Option<&RowId>, label: &str, option: &str) -> laravel::Result<()> {
        let option = self.option(label, option).await?;

        self.answer_in(row, label, json!(option)).await
    }

    async fn choose_many(&self, label: &str, options: &[&str]) -> laravel::Result<()> {
        let mut chosen = Vec::with_capacity(options.len());

        for option in options {
            chosen.push(self.option(label, option).await?);
        }

        if chosen.is_empty() {
            return Ok(());
        }

        self.answer(label, json!(chosen)).await
    }

    /// Adds a row at the end of the repetition, which has as many before it as `index`.
    async fn add_row(&self, repetition: &str, index: usize) -> laravel::Result<RowId> {
        let repetition = labelled(&self.schema, repetition);
        let position = format!("a{index}");

        self.changeset
            .add_row(self.owner, &repetition, str::uuid(), position, 0)
            .await
    }

    /// The id of the option of the choice with the label, wherever its options are kept.
    async fn option(&self, choice: &str, label: &str) -> laravel::Result<OptionId> {
        let node = self.node(choice);
        let options = node
            .attributes
            .kind
            .options()
            .unwrap_or_else(|| panic!("`{choice}` is a choice"));

        let option = OptionSet::options_of(options)
            .await?
            .into_iter()
            .find(|option| option.label == label)
            .unwrap_or_else(|| panic!("`{choice}` has the option `{label}`"));

        Ok(option.id)
    }

    fn node(&self, label: &str) -> &Node {
        let id: NodeId = labelled(&self.schema, label);

        self.schema.node(&id).expect("the node is in the form")
    }
}
