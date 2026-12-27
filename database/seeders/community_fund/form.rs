//! The form of the fund, as each of its publications left it: a first one with the essentials, a
//! second that asks how the project is delivered and lets the reviewers score it, a third that
//! refines a few fields, and changes since that are not published yet.

use laravel::time::civil::date;
use serde_json::{Value, json};

use crate::models::schema::{
    Audience, Cells, ChoiceOption, ChoiceOptions, Condition, Fill, FillingOption, NodeAttributes, NodeId, NodeKind,
    NoticeLevel, OptionId, Position, SchemaError, Unit,
};
use crate::models::{Repository, Schema};

/// The towns and villages of the borough, with the ward each is in and its code at the council.
const TOWNS: [(&str, &str, &str); 24] = [
    ("Ashby", "Ashby and Fernlea", "NB-ASH"),
    ("Brookfield", "Brookfield", "NB-BRO"),
    ("Castleton", "Castle", "NB-CAS"),
    ("Dunmore", "Dunmore and Wyke", "NB-DUN"),
    ("Elmstead", "Elmstead", "NB-ELM"),
    ("Fernlea", "Ashby and Fernlea", "NB-FER"),
    ("Greyhaven", "Harbour", "NB-GRE"),
    ("Hollin", "Hollin and Moorside", "NB-HOL"),
    ("Kettlewell", "Kettlewell", "NB-KET"),
    ("Lowmoor", "Lowmoor", "NB-LOW"),
    ("Moorside", "Hollin and Moorside", "NB-MOO"),
    ("Northfield town centre", "Central", "NB-NTC"),
    ("Northfield East", "Eastgate", "NB-NTE"),
    ("Oakridge", "Oakridge", "NB-OAK"),
    ("Pinewood", "Pinewood", "NB-PIN"),
    ("Queensbury", "Queensbury", "NB-QUE"),
    ("Redmire", "Redmire", "NB-RED"),
    ("St Anne's", "St Anne's", "NB-STA"),
    ("Thornbury", "Thornbury", "NB-THO"),
    ("Upperby", "Upperby", "NB-UPP"),
    ("Westcliffe", "Westcliffe", "NB-WES"),
    ("Whitmoor", "Whitmoor", "NB-WHI"),
    ("Wyke", "Dunmore and Wyke", "NB-WYK"),
    ("Yarrow Bridge", "Yarrow", "NB-YAR"),
];

/// The wards of the borough, with the area committee that each one answers to.
const WARDS: [(&str, &str); 21] = [
    ("Ashby and Fernlea", COASTAL),
    ("Brookfield", NORTHERN),
    ("Castle", CENTRAL),
    ("Central", CENTRAL),
    ("Dunmore and Wyke", NORTHERN),
    ("Eastgate", CENTRAL),
    ("Elmstead", COASTAL),
    ("Harbour", COASTAL),
    ("Hollin and Moorside", NORTHERN),
    ("Kettlewell", NORTHERN),
    ("Lowmoor", NORTHERN),
    ("Oakridge", CENTRAL),
    ("Pinewood", CENTRAL),
    ("Queensbury", CENTRAL),
    ("Redmire", COASTAL),
    ("St Anne's", CENTRAL),
    ("Thornbury", COASTAL),
    ("Upperby", NORTHERN),
    ("Westcliffe", COASTAL),
    ("Whitmoor", NORTHERN),
    ("Yarrow", COASTAL),
];

const NORTHERN: &str = "Northern area committee";
const CENTRAL: &str = "Central area committee";
const COASTAL: &str = "Coastal area committee";

const SCORES: [(&str, &str); 5] = [
    ("1 – Poor", "1"),
    ("2 – Weak", "2"),
    ("3 – Adequate", "3"),
    ("4 – Good", "4"),
    ("5 – Excellent", "5"),
];

/// Four pages: the organisation, the project, its budget and the declaration.
pub async fn first_revision(repository: &Repository) -> laravel::Result<()> {
    repository.edit_schema(first_pages).await
}

/// A page on how the project is delivered, a status the first revision missed, and the
/// reviewers' assessment, which the ward tells the area committee of.
pub async fn second_revision(repository: &Repository) -> laravel::Result<()> {
    repository
        .edit_schema_against_published(|schema, published| {
            let status = labelled(schema, "Legal status");
            let mut attributes = attributes_of(schema, &status);
            let cio = ChoiceOption {
                id: OptionId::default(),
                label: "Charitable incorporated organisation".to_owned(),
                value: None,
            };
            if let NodeKind::Choice {
                options: ChoiceOptions::Inline { items, .. },
                ..
            } = &mut attributes.kind
            {
                items.insert(1, cio.into());
            }
            schema.update_node(&status, attributes, published)?;

            let number = labelled(schema, "Registered charity number");
            let mut attributes = attributes_of(schema, &number);
            let charity = option(schema, &status, "Registered charity");
            let cio = option(schema, &status, "Charitable incorporated organisation");
            attributes.condition = Some(condition(json!(["in", source(&status), charity, cio])));
            schema.update_node(&number, attributes, published)?;

            delivery_page(schema)?;
            assessment(schema)?;

            // The town fills in the ward, which fills in the committee in turn.
            let ward = labelled(schema, "Ward");
            let committee = labelled(schema, "Area committee");
            let mut attributes = attributes_of(schema, &ward);
            if let NodeKind::Choice {
                options: ChoiceOptions::Inline { items, fills },
                ..
            } = &mut attributes.kind
            {
                for (item, (_, area)) in items.iter_mut().zip(WARDS) {
                    item.cells = Cells::from_iter([(committee.clone(), area.to_owned())]);
                }
                fills.push(Fill {
                    node: committee,
                    column: None,
                });
            }
            schema.update_node(&ward, attributes, published)?;

            Ok(())
        })
        .await
}

/// A website, more room for the summary, and a word on the larger grants.
pub async fn third_revision(repository: &Repository) -> laravel::Result<()> {
    repository
        .edit_schema_against_published(|schema, published| {
            let summary = labelled(schema, "Project summary");
            let mut attributes = attributes_of(schema, &summary);
            attributes.kind = NodeKind::TextLong {
                required: true,
                max_length: Some(2_000),
            };
            attributes.description = Some(
                "What you will do, who will take part, and what difference it will make. The panel reads this first."
                    .to_owned(),
            );
            schema.update_node(&summary, attributes, published)?;

            let website = field("Website or social media", TEXT).described("A link where we can see your past work.");
            let after_founded = Position {
                parent: Some(labelled(schema, "Organisation details")),
                after: Some(labelled(schema, "Year founded")),
            };
            schema.add_node(website, after_founded)?;

            let requested = labelled(schema, "Amount requested (£)");
            let larger_grants = notice(
                "Larger grants",
                NoticeLevel::Info,
                "Requests over £10,000 go to the Culture and Communities panel, which meets in February and June. A decision can take up to 12 weeks.",
            )
            .shown_when(json!([">", source(&requested), 10_000]));
            let after_requested = Position {
                parent: Some(labelled(schema, "Budget")),
                after: Some(requested),
            };
            schema.add_node(larger_grants, after_requested)?;

            Ok(())
        })
        .await
}

/// A question the grants team is adding, which they haven't published yet.
pub async fn changes_under_way(repository: &Repository) -> laravel::Result<()> {
    repository
        .edit_schema(|schema| {
            let heard = field(
                "How did you hear about the fund?",
                choice(&[
                    "Council website",
                    "Social media",
                    "Community newsletter",
                    "Another organisation",
                    "Word of mouth",
                ]),
            );
            let position = Position {
                parent: Some(labelled(schema, "Declaration")),
                after: Some(labelled(schema, "Check your answers")),
            };
            schema.add_node(heard, position)?;

            Ok(())
        })
        .await
}

fn first_pages(schema: &mut Schema) -> Result<(), SchemaError> {
    organisation_page(schema)?;
    project_page(schema)?;
    budget_page(schema)?;
    declaration_page(schema)
}

fn organisation_page(schema: &mut Schema) -> Result<(), SchemaError> {
    let page = append(schema, None, page("Your organisation"))?;
    let page = Some(&page);

    append(
        schema,
        page,
        notice(
            "Before you start",
            NoticeLevel::Info,
            "The fund supports arts projects that take place in the borough of Northfield between April 2027 and March 2028. Your answers are saved as you go, so you can come back to the application at any time.",
        ),
    )?;

    let details = append(schema, page, section("Organisation details"))?;
    let details = Some(&details);
    append(
        schema,
        details,
        field(
            "Organisation name",
            NodeKind::Text {
                required: true,
                max_length: Some(120),
            },
        ),
    )?;
    let status = append(
        schema,
        details,
        field(
            "Legal status",
            choice(&[
                "Registered charity",
                "Community interest company",
                "Unincorporated association",
                "Social enterprise",
                "Individual artist or collective",
            ]),
        )
        .required(),
    )?;
    let charity = option(schema, &status, "Registered charity");
    append(
        schema,
        details,
        field(
            "Registered charity number",
            NodeKind::Text {
                required: true,
                max_length: Some(8),
            },
        )
        .shown_when(json!(["=", source(&status), charity])),
    )?;
    let founded = append(
        schema,
        details,
        field(
            "Year founded",
            NodeKind::Integer {
                required: true,
                positive: true,
                min: Some(1850),
                max: Some(2026),
                unit: None,
            },
        ),
    )?;
    append(
        schema,
        details,
        field("Tell us about the work you have done so far", LONG_TEXT)
            .required()
            .described("As your organisation is new, tell us about the projects its members ran before.")
            .shown_when(json!([">=", source(&founded), 2024])),
    )?;

    let address = append(schema, details, field_set("Registered address"))?;
    let address = Some(&address);
    append(schema, address, field("Address line 1", TEXT).required())?;
    let line = append(schema, address, field("Address line 2", TEXT))?;
    let ward = append(
        schema,
        address,
        field("Ward", wards()).described("Filled in from the town or village, which you can correct."),
    )?;
    // The town goes ahead of the ward, which is there before it to be filled in.
    schema.add_node(
        field("Town or village", towns(&ward)).required(),
        Position {
            parent: address.cloned(),
            after: Some(line),
        },
    )?;
    append(
        schema,
        address,
        field(
            "Postcode",
            NodeKind::Text {
                required: true,
                max_length: Some(8),
            },
        ),
    )?;

    let contact = append(schema, page, section("Main contact"))?;
    let contact = Some(&contact);
    append(schema, contact, field("Contact name", TEXT).required())?;
    append(schema, contact, field("Role in the organisation", TEXT))?;
    append(schema, contact, field("Email address", TEXT).required())?;
    append(schema, contact, field("Phone number", TEXT))?;
    append(
        schema,
        contact,
        field("I am authorised to apply on behalf of the organisation", BOOLEAN).required(),
    )?;

    Ok(())
}

fn project_page(schema: &mut Schema) -> Result<(), SchemaError> {
    let page = append(schema, None, page("Your project"))?;
    let page = Some(&page);
    let in_the_fund = |required| NodeKind::Date {
        required,
        past: false,
        min: Some(date(2027, 4, 1)),
        max: Some(date(2028, 3, 31)),
    };

    append(
        schema,
        page,
        field(
            "Project title",
            NodeKind::Text {
                required: true,
                max_length: Some(80),
            },
        ),
    )?;
    append(
        schema,
        page,
        field(
            "Project summary",
            NodeKind::TextLong {
                required: true,
                max_length: Some(1_500),
            },
        ),
    )?;
    append(
        schema,
        page,
        field(
            "Art forms",
            choices(&[
                "Music",
                "Theatre",
                "Dance",
                "Visual arts",
                "Literature and spoken word",
                "Film and digital",
                "Crafts",
                "Carnival and festivals",
            ]),
        )
        .required(),
    )?;
    let start = append(schema, page, field("Start date", in_the_fund(true)))?;
    append(schema, page, field("End date", in_the_fund(true)))?;
    append(
        schema,
        page,
        notice(
            "Starting early",
            NoticeLevel::Warning,
            "The first decisions are made in May 2027. Money for a project that starts before June may come after it has started.",
        )
        .shown_when(json!(["<", source(&start), "2027-06-01"])),
    )?;

    let audiences = append(schema, page, section("Who the project is for"))?;
    let audiences = Some(&audiences);
    append(
        schema,
        audiences,
        field("Expected participants", INTEGER.positive())
            .required()
            .described("The people who will take an active part, such as performers or workshop members."),
    )?;
    append(
        schema,
        audiences,
        field("Expected audience", INTEGER.positive()).described("The people who will come to see the result."),
    )?;
    let groups = append(
        schema,
        audiences,
        field(
            "Groups the project reaches",
            choices(&[
                "Children and young people",
                "Older people",
                "Disabled people",
                "People on low incomes",
                "Refugees and asylum seekers",
                "Ethnically diverse communities",
            ]),
        ),
    )?;
    append(
        schema,
        audiences,
        field("How will you reach these groups?", LONG_TEXT)
            .required()
            .shown_when(json!(["present?", source(&groups)])),
    )?;

    Ok(())
}

fn budget_page(schema: &mut Schema) -> Result<(), SchemaError> {
    let page = append(schema, None, page("Budget"))?;
    let page = Some(&page);

    append(
        schema,
        page,
        field("Total project cost (£)", FLOAT.positive()).required(),
    )?;
    append(
        schema,
        page,
        field(
            "Amount requested (£)",
            NodeKind::Float {
                required: true,
                positive: true,
                min: Some(500.0),
                max: Some(15_000.0),
                unit: None,
            },
        ),
    )?;

    let lines = append(
        schema,
        page,
        repetition("Budget breakdown").described("One line for each cost the grant would pay for."),
    )?;
    let lines = Some(&lines);
    append(schema, lines, field("Item", TEXT).required())?;
    append(
        schema,
        lines,
        field(
            "Category",
            choice(&[
                "Artist and facilitator fees",
                "Materials and equipment",
                "Venue hire",
                "Marketing",
                "Access costs",
                "Other",
            ]),
        )
        .required(),
    )?;
    append(schema, lines, field("Cost (£)", FLOAT.positive()).required())?;

    let other = append(schema, page, field("Other funding is part of the project", BOOLEAN))?;
    let funding = append(
        schema,
        page,
        section("Other funding").shown_when(json!(["=", source(&other), true])),
    )?;
    let funding = Some(&funding);
    append(schema, funding, field("Funder", TEXT).required())?;
    append(schema, funding, field("Amount (£)", FLOAT.positive()).required())?;
    append(
        schema,
        funding,
        field(
            "Status of the funding",
            choice(&["Confirmed", "Applied for", "Not applied for yet"]),
        )
        .required(),
    )?;

    Ok(())
}

fn declaration_page(schema: &mut Schema) -> Result<(), SchemaError> {
    let page = append(schema, None, page("Declaration"))?;
    let page = Some(&page);

    append(
        schema,
        page,
        notice(
            "Check your answers",
            NoticeLevel::Warning,
            "Once the application is submitted, only the grants team can ask you to correct it.",
        ),
    )?;
    append(
        schema,
        page,
        field("The information in this application is correct", BOOLEAN).required(),
    )?;
    append(
        schema,
        page,
        field("I agree to the terms and conditions of the fund", BOOLEAN).required(),
    )?;
    append(
        schema,
        page,
        field("The council may share news of the project", BOOLEAN)
            .described("In its newsletter and on social media, with credit to your organisation."),
    )?;

    Ok(())
}

/// Venues, workshops and public events, after the project.
fn delivery_page(schema: &mut Schema) -> Result<(), SchemaError> {
    let after_project = Position {
        parent: None,
        after: Some(labelled(schema, "Your project")),
    };
    let page = schema.add_node(page("Delivery"), after_project)?;
    let page = Some(&page);

    append(
        schema,
        page,
        field(
            "Volunteer time",
            NodeKind::Integer {
                required: false,
                positive: true,
                min: None,
                max: None,
                unit: Some(Unit::Hour),
            },
        )
        .described("How long volunteers will give to the project, all of them together."),
    )?;
    append(
        schema,
        page,
        field(
            "Share of the activity outdoors",
            NodeKind::Integer {
                required: false,
                positive: true,
                min: Some(0),
                max: Some(100),
                unit: Some(Unit::Percent),
            },
        ),
    )?;

    venues(schema, page)?;
    workshops(schema, page)?;
    events(schema, page)
}

fn venues(schema: &mut Schema, page: Option<&NodeId>) -> Result<(), SchemaError> {
    let venues = append(schema, page, repetition("Venues"))?;
    let venues = Some(&venues);

    append(schema, venues, field("Venue name", TEXT).required())?;
    let kind = append(
        schema,
        venues,
        field(
            "Kind of venue",
            choice(&[
                "Community centre",
                "School",
                "Library",
                "Park or open space",
                "Theatre or arts centre",
                "Place of worship",
                "Online",
            ]),
        )
        .required(),
    )?;
    let online = option(schema, &kind, "Online");
    let in_person = json!(["!=", source(&kind), online]);
    append(
        schema,
        venues,
        field("Capacity", INTEGER.positive()).shown_when(in_person.clone()),
    )?;
    append(
        schema,
        venues,
        field(
            "Distance from the nearest bus stop",
            NodeKind::Float {
                required: false,
                positive: true,
                min: None,
                max: None,
                unit: Some(Unit::Kilometre),
            },
        )
        .shown_when(in_person),
    )?;
    let step_free = append(schema, venues, field("Step-free access", BOOLEAN))?;
    let access = append(
        schema,
        venues,
        section("Access arrangements").shown_when(json!(["=", source(&step_free), false])),
    )?;
    append(
        schema,
        Some(&access),
        field("How will you make the venue accessible?", LONG_TEXT).required(),
    )?;

    Ok(())
}

/// Sections three deep: the workshops, who runs them and, for children, how they are kept safe.
fn workshops(schema: &mut Schema, page: Option<&NodeId>) -> Result<(), SchemaError> {
    let workshops = append(schema, page, field("The project includes workshops", BOOLEAN))?;
    let section_of_workshops = append(
        schema,
        page,
        section("Workshops").shown_when(json!(["=", source(&workshops), true])),
    )?;
    let in_workshops = Some(&section_of_workshops);

    append(
        schema,
        in_workshops,
        field(
            "Number of sessions",
            NodeKind::Integer {
                required: true,
                positive: true,
                min: Some(1),
                max: None,
                unit: None,
            },
        ),
    )?;
    append(
        schema,
        in_workshops,
        field(
            "Length of a session",
            NodeKind::Integer {
                required: false,
                positive: true,
                min: None,
                max: None,
                unit: Some(Unit::Minute),
            },
        ),
    )?;

    let facilitators = append(schema, in_workshops, section("Facilitators"))?;
    let facilitators = Some(&facilitators);
    append(
        schema,
        facilitators,
        field("Number of facilitators", INTEGER.positive()).required(),
    )?;
    append(
        schema,
        facilitators,
        field("Facilitators hold an enhanced DBS check", BOOLEAN),
    )?;

    let groups = labelled(schema, "Groups the project reaches");
    let children = option(schema, &groups, "Children and young people");
    let safeguarding = append(
        schema,
        facilitators,
        section("Safeguarding").shown_when(json!(["includes", source(&groups), children])),
    )?;
    let safeguarding = Some(&safeguarding);
    let policy = append(schema, safeguarding, field("We have a safeguarding policy", BOOLEAN))?;
    append(
        schema,
        safeguarding,
        notice(
            "A policy is needed",
            NoticeLevel::Warning,
            "Projects with children need a safeguarding policy before they start. The grants team can share a template with you.",
        )
        .shown_when(json!(["=", source(&policy), false])),
    )?;
    append(
        schema,
        safeguarding,
        field(
            "Policy last reviewed",
            NodeKind::Date {
                required: true,
                past: true,
                min: None,
                max: None,
            },
        )
        .shown_when(json!(["=", source(&policy), true])),
    )?;
    append(
        schema,
        safeguarding,
        field("Designated safeguarding lead", TEXT)
            .required()
            .shown_when(json!(["=", source(&policy), true])),
    )?;

    Ok(())
}

fn events(schema: &mut Schema, page: Option<&NodeId>) -> Result<(), SchemaError> {
    let events = append(
        schema,
        page,
        repetition("Public events").described("Performances, exhibitions or sharings the public can come to."),
    )?;
    let events = Some(&events);

    append(schema, events, field("Event name", TEXT).required())?;
    append(
        schema,
        events,
        field(
            "Date and time",
            NodeKind::DateTime {
                required: true,
                past: false,
                min: Some(date(2027, 4, 1).at(0, 0, 0, 0)),
                max: Some(date(2028, 3, 31).at(23, 59, 0, 0)),
            },
        ),
    )?;
    let ticketing = append(
        schema,
        events,
        field("Ticketing", choice(&["Free", "Pay what you can", "Ticketed"])).required(),
    )?;
    let ticketed = option(schema, &ticketing, "Ticketed");
    append(
        schema,
        events,
        field("Ticket price (£)", FLOAT.positive())
            .required()
            .shown_when(json!(["=", source(&ticketing), ticketed])),
    )?;

    Ok(())
}

/// What the reviewers fill in on the last page, which the applicants never see.
fn assessment(schema: &mut Schema) -> Result<(), SchemaError> {
    let declaration = labelled(schema, "Declaration");
    let assessment = append(
        schema,
        Some(&declaration),
        section("Assessment")
            .described("For the grants team only.")
            .for_reviewers(),
    )?;
    let assessment = Some(&assessment);

    append(
        schema,
        assessment,
        field("Area committee", TEXT)
            .described("Filled in from the ward. The committee is told of the awards made in its area.")
            .for_reviewers(),
    )?;

    for criterion in ["Artistic quality", "Community benefit", "Value for money"] {
        append(schema, assessment, field(criterion, scores()).for_reviewers())?;
    }
    append(
        schema,
        assessment,
        field("Recommended award (£)", FLOAT.positive()).for_reviewers(),
    )?;
    append(schema, assessment, field("Assessor's notes", LONG_TEXT).for_reviewers())?;

    Ok(())
}

const TEXT: NodeKind = NodeKind::Text {
    required: false,
    max_length: None,
};
const LONG_TEXT: NodeKind = NodeKind::TextLong {
    required: false,
    max_length: None,
};
const INTEGER: NodeKind = NodeKind::Integer {
    required: false,
    positive: false,
    min: None,
    max: None,
    unit: None,
};
const FLOAT: NodeKind = NodeKind::Float {
    required: false,
    positive: false,
    min: None,
    max: None,
    unit: None,
};
const BOOLEAN: NodeKind = NodeKind::Boolean { required: false };

fn choice(labels: &[&str]) -> NodeKind {
    NodeKind::Choice {
        required: false,
        options: listed(labels.iter().map(|label| (*label, None))),
    }
}

fn choices(labels: &[&str]) -> NodeKind {
    NodeKind::ChoiceList {
        required: false,
        options: listed(labels.iter().map(|label| (*label, None))),
    }
}

fn scores() -> NodeKind {
    NodeKind::Choice {
        required: false,
        options: listed(SCORES.iter().map(|(label, value)| (*label, Some(*value)))),
    }
}

/// A choice of the wards, in the order of `WARDS`.
fn wards() -> NodeKind {
    NodeKind::Choice {
        required: false,
        options: listed(WARDS.iter().map(|(ward, _)| (*ward, None))),
    }
}

/// A choice of the towns, each of which fills in the ward it is in: another choice, which its
/// option names by its label.
fn towns(ward: &NodeId) -> NodeKind {
    let items = TOWNS.iter().map(|(town, ward_name, code)| {
        assert!(
            WARDS.iter().any(|(ward, _)| ward == ward_name),
            "`{ward_name}` is a ward"
        );

        FillingOption {
            option: ChoiceOption {
                id: OptionId::default(),
                label: (*town).to_owned(),
                value: Some((*code).to_owned()),
            },
            cells: Cells::from_iter([(ward.clone(), (*ward_name).to_owned())]),
        }
    });

    NodeKind::Choice {
        required: false,
        options: ChoiceOptions::Inline {
            items: items.collect(),
            fills: vec![Fill {
                node: ward.clone(),
                column: None,
            }],
        },
    }
}

fn listed<'a>(options: impl Iterator<Item = (&'a str, Option<&'a str>)>) -> ChoiceOptions {
    ChoiceOptions::inline(options.map(|(label, value)| ChoiceOption {
        id: OptionId::default(),
        label: label.to_owned(),
        value: value.map(str::to_owned),
    }))
}

trait Positive {
    fn positive(self) -> Self;
}

impl Positive for NodeKind {
    fn positive(mut self) -> Self {
        if let NodeKind::Integer { positive, .. } | NodeKind::Float { positive, .. } = &mut self {
            *positive = true;
        }

        self
    }
}

fn page(label: &str) -> NodeAttributes {
    field(label, NodeKind::Page)
}

fn section(label: &str) -> NodeAttributes {
    field(label, NodeKind::Section)
}

fn field_set(label: &str) -> NodeAttributes {
    field(label, NodeKind::FieldSet)
}

fn repetition(label: &str) -> NodeAttributes {
    field(label, NodeKind::Repetition)
}

fn notice(label: &str, level: NoticeLevel, text: &str) -> NodeAttributes {
    field(label, NodeKind::Notice { level }).described(text)
}

fn field(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience: Audience::Everyone,
        read_only: false,
        condition: None,
        kind,
    }
}

trait Shaped {
    fn required(self) -> Self;
    fn described(self, description: &str) -> Self;
    fn shown_when(self, condition: Value) -> Self;
    fn for_reviewers(self) -> Self;
}

impl Shaped for NodeAttributes {
    fn required(mut self) -> Self {
        match &mut self.kind {
            NodeKind::Text { required, .. }
            | NodeKind::TextLong { required, .. }
            | NodeKind::Integer { required, .. }
            | NodeKind::Float { required, .. }
            | NodeKind::Date { required, .. }
            | NodeKind::DateTime { required, .. }
            | NodeKind::Boolean { required }
            | NodeKind::Choice { required, .. }
            | NodeKind::ChoiceList { required, .. } => *required = true,
            NodeKind::Page
            | NodeKind::Section
            | NodeKind::Repetition
            | NodeKind::FieldSet
            | NodeKind::Notice { .. } => {}
        }

        self
    }

    fn described(mut self, description: &str) -> Self {
        self.description = Some(description.to_owned());
        self
    }

    fn shown_when(mut self, written: Value) -> Self {
        self.condition = Some(condition(written));
        self
    }

    fn for_reviewers(mut self) -> Self {
        self.audience = Audience::Reviewers;
        self
    }
}

/// Adds the node at the end of the parent, or of the pages.
fn append(schema: &mut Schema, parent: Option<&NodeId>, attributes: NodeAttributes) -> Result<NodeId, SchemaError> {
    let siblings = match parent {
        Some(parent) => schema
            .node(parent)
            .map(|node| node.children.as_slice())
            .unwrap_or_default(),
        None => schema.nodes(),
    };
    let position = Position {
        parent: parent.cloned(),
        after: siblings.last().map(|last| last.id.clone()),
    };

    schema.add_node(attributes, position)
}

/// The node of the form with the label, which no other node of the fund's form has.
pub fn labelled(schema: &Schema, label: &str) -> NodeId {
    schema
        .placed()
        .into_iter()
        .find(|place| place.node.attributes.label == label)
        .map(|place| place.node.id.clone())
        .unwrap_or_else(|| panic!("the form has a node labelled `{label}`"))
}

fn attributes_of(schema: &Schema, node: &NodeId) -> NodeAttributes {
    schema.node(node).expect("the node is in the form").attributes.clone()
}

/// The id of one of the options a choice lists itself.
fn option(schema: &Schema, choice: &NodeId, label: &str) -> OptionId {
    let options = schema
        .node(choice)
        .and_then(|node| node.attributes.kind.inline_options())
        .unwrap_or_default();

    options
        .iter()
        .map(|item| &item.option)
        .find(|option| option.label == label)
        .map(|option| option.id.clone())
        .unwrap_or_else(|| panic!("the choice has the option `{label}`"))
}

fn source(node: &NodeId) -> String {
    format!("node:{node}")
}

fn condition(written: Value) -> Condition {
    Condition::parse(&written).expect("the condition is well written")
}
