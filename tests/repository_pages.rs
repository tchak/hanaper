use app::http::Notice;
use app::models::schema::{Node, NodeId};
use app::models::{Organization, Repository, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value as Json, json};

struct Fixture {
    manager: User,
    repository: Repository,
}

/// A draft repository of an organization that `manager` belongs to.
async fn fixture() -> laravel::Result<Fixture> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let repository = create!(Repository::factory() { organization: &organization }).await?;

    Ok(Fixture { manager, repository })
}

impl Fixture {
    fn nodes(&self) -> String {
        format!("/repositories/{}/nodes", self.repository.id)
    }

    async fn pages(&self) -> laravel::Result<Vec<Node>> {
        let draft = self.repository.draft_revision().first_or_fail().await?;

        Ok(draft.schema.nodes().to_vec())
    }

    /// Adds a node through the application, where the query says, and gives its id: its label is
    /// its own.
    async fn add(&self, app: &Application, place: &str, node: Json) -> laravel::Result<NodeId> {
        let label = node["label"].as_str().expect("the node has a label").to_owned();

        app.post(format!("{}?{place}", self.nodes()))
            .acting_as(&self.manager)
            .json(node)
            .await
            .assert_redirect();

        let pages = self.pages().await?;
        let mut nodes = pages.iter().flat_map(|page| [page].into_iter().chain(&page.children));
        let added = nodes.find(|node| node.attributes.label == label);

        Ok(added.expect("the node was added").id.clone())
    }

    /// Adds the pages `Household[Age]` and `Work`, the second of which is only shown from an age of 18.
    async fn add_pages(&self, app: &Application) -> laravel::Result<[NodeId; 2]> {
        let household = self
            .add(app, "", json!({ "kind": "page", "label": "Household" }))
            .await?;
        let age = self
            .add(
                app,
                &format!("parent={household}"),
                json!({ "kind": "integer", "label": "Age" }),
            )
            .await?;
        let condition = json!([">=", format!("node:{age}"), 18]);
        let work = self
            .add(
                app,
                &format!("after={household}"),
                json!({ "kind": "page", "label": "Work", "condition": condition }),
            )
            .await?;

        Ok([household, work])
    }
}

#[laravel::test]
async fn a_form_is_given_pages(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;

    app.post(fixture.nodes())
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "page", "label": "Household" }))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .flash("notice", Notice::PageAdded)
        .has_count("nodes", 1)
        .equals("nodes.0.type", "page")
        .equals("nodes.0.label", "Household");

    Ok(())
}

#[laravel::test]
async fn a_page_is_for_everyone(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;

    app.post(fixture.nodes())
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "page", "label": "Review", "audience": "reviewers" }))
        .await
        .assert_invalid(&["audience"]);

    assert_eq!(fixture.pages().await?, []);

    Ok(())
}

#[laravel::test]
async fn a_page_that_becomes_the_first_is_told_to_have_lost_its_condition(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let [household, work] = fixture.add_pages(&app).await?;
    let position = |page: &NodeId| format!("{}/{page}/position", fixture.nodes());

    assert!(fixture.pages().await?[1].attributes.condition.is_some());

    app.put(position(&work))
        .acting_as(&fixture.manager)
        .json(json!({}))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .flash("notice", Notice::PageMovedFirstPageOpened);

    assert_eq!(fixture.pages().await?[0].attributes.condition, None);

    app.put(position(&household))
        .acting_as(&fixture.manager)
        .json(json!({}))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .flash("notice", Notice::PageMoved);

    Ok(())
}

#[laravel::test]
async fn a_page_is_removed_with_or_without_what_it_holds(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let [household, work] = fixture.add_pages(&app).await?;

    app.delete(format!("{}/{household}?children=lift", fixture.nodes()))
        .acting_as(&fixture.manager)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .flash("notice", Notice::PageRemovedFirstPageOpened)
        .has_count("nodes", 1)
        .equals("nodes.0.id", work.as_str())
        .equals("nodes.0.children.0.label", "Age");

    app.delete(format!("{}/{work}?children=remove&held=1", fixture.nodes()))
        .acting_as(&fixture.manager)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .flash("notice", Notice::PageRemoved)
        .has_count("nodes", 0);

    Ok(())
}
