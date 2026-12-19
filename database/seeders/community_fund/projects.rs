//! What the applicant answers the fund's form with: one project for each application, from the
//! organisations of the borough.

pub struct Project {
    pub organisation: &'static str,
    pub legal_status: &'static str,
    pub charity_number: Option<&'static str>,
    pub founded: i64,
    /// What a new organisation did before, which the form asks of those founded since 2024.
    pub track_record: Option<&'static str>,
    pub website: Option<&'static str>,
    pub address: &'static str,
    pub town: &'static str,
    pub postcode: &'static str,
    pub contact: Contact,
    pub title: &'static str,
    pub summary: &'static str,
    pub art_forms: &'static [&'static str],
    pub starts: &'static str,
    pub ends: &'static str,
    pub participants: i64,
    pub audience: Option<i64>,
    pub groups: &'static [&'static str],
    pub outreach: Option<&'static str>,
    /// What the grant would pay for, which is what is requested.
    pub budget: &'static [Line],
    pub other_funding: Option<Funding>,
    pub volunteer_hours: Option<i64>,
    pub outdoors: Option<i64>,
    pub venues: &'static [Venue],
    pub workshops: Option<Workshops>,
    pub events: &'static [Event],
    pub shares_news: bool,
}

pub struct Contact {
    pub name: &'static str,
    pub role: &'static str,
    pub email: &'static str,
    pub phone: Option<&'static str>,
}

pub struct Line {
    pub item: &'static str,
    pub category: &'static str,
    pub cost: f64,
}

pub struct Funding {
    pub funder: &'static str,
    pub amount: f64,
    pub status: &'static str,
}

pub struct Venue {
    pub name: &'static str,
    pub kind: &'static str,
    pub capacity: Option<i64>,
    /// In kilometres.
    pub bus_stop: Option<f64>,
    pub step_free: bool,
    pub access: Option<&'static str>,
}

pub struct Workshops {
    pub sessions: i64,
    /// In minutes.
    pub length: i64,
    pub facilitators: i64,
    pub checked: bool,
    /// When the policy was last reviewed and who leads on it, for a project with children.
    pub safeguarding: Option<(&'static str, &'static str)>,
}

pub struct Event {
    pub name: &'static str,
    pub at: &'static str,
    pub ticketing: &'static str,
    pub price: Option<f64>,
}

impl Project {
    pub fn requested(&self) -> f64 {
        self.budget.iter().map(|line| line.cost).sum()
    }

    pub fn total_cost(&self) -> f64 {
        self.requested() + self.other_funding.as_ref().map_or(0.0, |funding| funding.amount)
    }
}

const fn line(item: &'static str, category: &'static str, cost: f64) -> Line {
    Line { item, category, cost }
}

const FEES: &str = "Artist and facilitator fees";
const MATERIALS: &str = "Materials and equipment";
const VENUE_HIRE: &str = "Venue hire";
const MARKETING: &str = "Marketing";
const ACCESS: &str = "Access costs";
const OTHER: &str = "Other";

pub const CHOIR: Project = Project {
    organisation: "Brookfield Community Choir",
    legal_status: "Registered charity",
    charity_number: Some("1187342"),
    founded: 2009,
    track_record: None,
    website: Some("https://brookfield-choir.example"),
    address: "Brookfield Methodist Hall, 14 Mill Road",
    town: "Brookfield",
    postcode: "NF4 2RT",
    contact: Contact {
        name: "Jean Whitfield",
        role: "Chair",
        email: "jean@brookfield-choir.example",
        phone: Some("01632 960 214"),
    },
    title: "Voices of Brookfield",
    summary: "A year of free open rehearsals for anyone who wants to sing, ending in a summer concert on the village green. We will reach people who have never sung in a choir, with no auditions and no need to read music.\n\nLast year 40 people came to our taster sessions; this grant would let us run them every week.",
    art_forms: &["Music"],
    starts: "2027-04-12",
    ends: "2027-07-17",
    participants: 60,
    audience: Some(400),
    groups: &["Older people", "People on low incomes"],
    outreach: Some(
        "Through the GP surgery's social prescribing team, the food bank and the parish newsletter. Sessions are free, and tea is on us.",
    ),
    budget: &[
        line("Musical director, 30 sessions", FEES, 2_400.0),
        line("Accompanist, 30 sessions", FEES, 1_200.0),
        line("Hall hire, 30 evenings", VENUE_HIRE, 1_350.0),
        line("Printed scores", MATERIALS, 380.0),
        line("Posters and flyers", MARKETING, 220.0),
    ],
    other_funding: Some(Funding {
        funder: "Brookfield Town Council",
        amount: 1_000.0,
        status: "Confirmed",
    }),
    volunteer_hours: None,
    outdoors: None,
    venues: &[],
    workshops: None,
    events: &[],
    shares_news: true,
};

pub const MAKERSPACE: Project = Project {
    organisation: "Castleton Makers CIC",
    legal_status: "Community interest company",
    charity_number: None,
    founded: 2019,
    track_record: None,
    website: None,
    address: "Unit 3, Foundry Yard",
    town: "Castleton",
    postcode: "NF2 8JD",
    contact: Contact {
        name: "Tom Ashworth",
        role: "Director",
        email: "tom@castleton-makers.example",
        phone: Some("01632 960 377"),
    },
    title: "Castleton Makerspace kit-out",
    summary: "We want to equip our workshop with a laser cutter and two 3D printers, so that local artists and makers can use them at low cost. Tutors would run induction sessions for new members.",
    art_forms: &["Visual arts", "Crafts"],
    starts: "2027-05-01",
    ends: "2028-03-31",
    participants: 35,
    audience: None,
    groups: &[],
    outreach: None,
    budget: &[
        line("Laser cutter", MATERIALS, 6_800.0),
        line("Two 3D printers", MATERIALS, 2_400.0),
        line("Induction tutor, 12 sessions", FEES, 900.0),
    ],
    other_funding: None,
    volunteer_hours: None,
    outdoors: None,
    venues: &[],
    workshops: None,
    events: &[],
    shares_news: false,
};

pub const SHAKESPEARE: Project = Project {
    organisation: "Harrowgate Players",
    legal_status: "Unincorporated association",
    charity_number: None,
    founded: 1988,
    track_record: None,
    website: None,
    address: "22 Cliff Terrace",
    town: "Westcliffe",
    postcode: "NF9 1QP",
    contact: Contact {
        name: "Margaret Pell",
        role: "Secretary",
        email: "secretary@harrowgate-players.example",
        phone: None,
    },
    title: "Shakespeare in Harrowgate Park",
    summary: "An open-air production of A Midsummer Night's Dream in Harrowgate Park, with a cast drawn from our members and two professional actors.",
    art_forms: &["Theatre"],
    starts: "2027-06-01",
    ends: "2027-08-14",
    participants: 25,
    audience: Some(900),
    groups: &[],
    outreach: None,
    budget: &[
        line("Two professional actors", FEES, 2_000.0),
        line("Costumes and set", MATERIALS, 800.0),
        line("Programmes", MARKETING, 400.0),
    ],
    other_funding: None,
    volunteer_hours: None,
    outdoors: None,
    venues: &[],
    workshops: None,
    events: &[],
    shares_news: true,
};

pub const MURAL: Project = Project {
    organisation: "Ashby Mural Project CIC",
    legal_status: "Community interest company",
    charity_number: None,
    founded: 2021,
    track_record: None,
    website: Some("https://ashby-murals.example"),
    address: "Ashby Youth Centre, Fernlea Road",
    town: "Ashby",
    postcode: "NF6 3HW",
    contact: Contact {
        name: "Kezia Mensah",
        role: "Lead artist",
        email: "kezia@ashby-murals.example",
        phone: Some("07700 900 418"),
    },
    title: "Ashby Underpass Mural",
    summary: "Young people from Ashby will design and paint a 40-metre mural in the underpass that links the estate to the high street. It is a place people avoid after dark; we want it to become one they are proud of.\n\nTwelve workshops will take the group from first sketches to the final wall, alongside two professional muralists.",
    art_forms: &["Visual arts"],
    starts: "2027-05-04",
    ends: "2027-09-30",
    participants: 24,
    audience: Some(3_000),
    groups: &["Children and young people", "People on low incomes"],
    outreach: Some(
        "Through the youth centre, which the young people already use, and the two secondary schools nearby.",
    ),
    budget: &[
        line("Lead artist, 30 days", FEES, 4_200.0),
        line("Assistant artist, 18 days", FEES, 1_800.0),
        line("Paint, primer and anti-graffiti coating", MATERIALS, 2_100.0),
        line("Scaffold tower hire", OTHER, 1_450.0),
        line("Unveiling event and leaflets", MARKETING, 350.0),
    ],
    other_funding: Some(Funding {
        funder: "Ashby Housing Association",
        amount: 2_000.0,
        status: "Confirmed",
    }),
    volunteer_hours: Some(120),
    outdoors: Some(60),
    venues: &[
        Venue {
            name: "Ashby Youth Centre",
            kind: "Community centre",
            capacity: Some(60),
            bus_stop: Some(0.2),
            step_free: true,
            access: None,
        },
        Venue {
            name: "Station Road underpass",
            kind: "Park or open space",
            capacity: None,
            bus_stop: Some(0.1),
            step_free: true,
            access: None,
        },
    ],
    workshops: Some(Workshops {
        sessions: 12,
        length: 120,
        facilitators: 2,
        checked: true,
        safeguarding: Some(("2026-09-14", "Dan Okafor")),
    }),
    events: &[Event {
        name: "Mural unveiling",
        at: "2027-09-18T14:00",
        ticketing: "Free",
        price: None,
    }],
    shares_news: true,
};

pub const HARVEST_FAIR: Project = Project {
    organisation: "Hollin Lane Allotment Society",
    legal_status: "Unincorporated association",
    charity_number: None,
    founded: 1974,
    track_record: None,
    website: None,
    address: "Hollin Lane Allotments, Hollin Lane",
    town: "Hollin",
    postcode: "NF7 5BE",
    contact: Contact {
        name: "Derek Hollis",
        role: "Treasurer",
        email: "derek.hollis@hollin-allotments.example",
        phone: Some("01632 960 902"),
    },
    title: "Hollin Harvest Fair",
    summary: "A harvest fair on the allotments with a brass band, produce stalls and a scarecrow competition.",
    art_forms: &["Carnival and festivals", "Music"],
    starts: "2027-09-01",
    ends: "2027-09-30",
    participants: 15,
    audience: Some(500),
    groups: &[],
    outreach: None,
    budget: &[
        line("Marquee hire", VENUE_HIRE, 1_600.0),
        line("Hollin Brass Band", FEES, 450.0),
        line("Bunting and signs", MARKETING, 180.0),
        line("Accessible portable toilets", ACCESS, 520.0),
    ],
    other_funding: None,
    volunteer_hours: Some(80),
    outdoors: Some(100),
    venues: &[Venue {
        name: "Hollin Lane Allotments",
        kind: "Park or open space",
        capacity: Some(300),
        bus_stop: Some(0.6),
        step_free: false,
        access: Some(
            "Temporary matting on the main paths, a drop-off point at the gate, and an accessible toilet for the day.",
        ),
    }],
    workshops: None,
    events: &[Event {
        name: "Harvest Fair",
        at: "2027-09-25T11:00",
        ticketing: "Free",
        price: None,
    }],
    shares_news: true,
};

pub const CARNIVAL: Project = Project {
    organisation: "Northfield Caribbean Carnival Association",
    legal_status: "Charitable incorporated organisation",
    charity_number: Some("1201458"),
    founded: 2003,
    track_record: None,
    website: Some("https://northfield-carnival.example"),
    address: "Eastgate Community Centre, 2 Eastgate",
    town: "Northfield East",
    postcode: "NF1 6EG",
    contact: Contact {
        name: "Marcia Campbell",
        role: "Carnival director",
        email: "marcia@northfield-carnival.example",
        phone: Some("07700 900 153"),
    },
    title: "Northfield Carnival 2027: costume workshops and parade",
    summary: "Twenty weeks of costume-making and steel pan workshops, open to every family in Northfield, leading to the carnival parade through the town centre in July.\n\nThis year we want to double the number of children who make their own costume, and to bring the workshops to the estates rather than ask families to come to us.",
    art_forms: &["Carnival and festivals", "Music", "Dance", "Crafts"],
    starts: "2027-04-05",
    ends: "2027-08-01",
    participants: 180,
    audience: Some(12_000),
    groups: &[
        "Children and young people",
        "Ethnically diverse communities",
        "People on low incomes",
    ],
    outreach: Some(
        "Workshops will move between Eastgate, Lowmoor and Pinewood community centres. Materials are free, and we will run a session for parents in the evening.",
    ),
    budget: &[
        line("Costume designers, 20 weeks", FEES, 5_600.0),
        line("Steel pan tutors, 20 weeks", FEES, 2_800.0),
        line("Fabric, feathers and wire", MATERIALS, 3_200.0),
        line("Road closure and stewarding", OTHER, 1_500.0),
        line("Posters, programmes and social media", MARKETING, 600.0),
        line("BSL interpreters for the parade", ACCESS, 400.0),
    ],
    other_funding: Some(Funding {
        funder: "Arts Council England",
        amount: 8_000.0,
        status: "Applied for",
    }),
    volunteer_hours: Some(600),
    outdoors: Some(40),
    venues: &[
        Venue {
            name: "Eastgate Community Centre",
            kind: "Community centre",
            capacity: Some(120),
            bus_stop: Some(0.1),
            step_free: true,
            access: None,
        },
        Venue {
            name: "Lowmoor Community Centre",
            kind: "Community centre",
            capacity: Some(80),
            bus_stop: Some(0.4),
            step_free: false,
            access: Some(
                "The hall is up six steps: we will use the side entrance, which has a ramp, and hold the workshops in the ground-floor room.",
            ),
        },
        Venue {
            name: "Northfield Market Square",
            kind: "Park or open space",
            capacity: Some(2_000),
            bus_stop: Some(0.3),
            step_free: true,
            access: None,
        },
    ],
    workshops: Some(Workshops {
        sessions: 20,
        length: 150,
        facilitators: 4,
        checked: true,
        safeguarding: Some(("2026-06-30", "Marcia Campbell")),
    }),
    events: &[
        Event {
            name: "Steel pan showcase",
            at: "2027-07-24T19:00",
            ticketing: "Pay what you can",
            price: None,
        },
        Event {
            name: "Carnival parade",
            at: "2027-07-31T12:00",
            ticketing: "Free",
            price: None,
        },
    ],
    shares_news: true,
};

/// An earlier version of the carnival's application, sent by mistake.
pub const CARNIVAL_AGAIN: Project = Project {
    title: "Northfield Carnival 2027",
    summary: "Costume workshops and the carnival parade. Full details to follow.",
    budget: &[
        line("Costume designers", FEES, 5_000.0),
        line("Materials", MATERIALS, 3_000.0),
    ],
    other_funding: None,
    events: &[],
    ..CARNIVAL
};

pub const POETRY: Project = Project {
    organisation: "Friends of Kettlewell Library",
    legal_status: "Registered charity",
    charity_number: Some("1093321"),
    founded: 2001,
    track_record: None,
    website: None,
    address: "Kettlewell Library, Church Street",
    town: "Kettlewell",
    postcode: "NF5 9AL",
    contact: Contact {
        name: "Anne Probert",
        role: "Volunteer coordinator",
        email: "friends@kettlewell-library.example",
        phone: Some("01632 960 655"),
    },
    title: "Kettlewell Words",
    summary: "Monthly spoken-word nights at the library and a poetry trail through the village, with poems written by residents in six workshops led by a local poet.",
    art_forms: &["Literature and spoken word"],
    starts: "2027-04-17",
    ends: "2027-10-30",
    participants: 30,
    audience: Some(600),
    groups: &["Older people", "Disabled people"],
    outreach: Some(
        "The library's home delivery service will take invitations to its 70 readers, and we will offer lifts to the workshops.",
    ),
    budget: &[
        line("Poet, six workshops and four evenings", FEES, 2_400.0),
        line("Trail plaques", MATERIALS, 900.0),
        line("Large-print and audio programmes", ACCESS, 150.0),
        line("Posters", MARKETING, 250.0),
    ],
    other_funding: None,
    volunteer_hours: Some(150),
    outdoors: Some(30),
    venues: &[Venue {
        name: "Kettlewell Library",
        kind: "Library",
        capacity: Some(80),
        bus_stop: Some(0.05),
        step_free: true,
        access: None,
    }],
    workshops: Some(Workshops {
        sessions: 6,
        length: 90,
        facilitators: 1,
        checked: false,
        safeguarding: None,
    }),
    events: &[
        Event {
            name: "Poetry trail launch",
            at: "2027-05-15T10:30",
            ticketing: "Free",
            price: None,
        },
        Event {
            name: "Open mic night",
            at: "2027-06-11T19:00",
            ticketing: "Ticketed",
            price: Some(4.0),
        },
    ],
    shares_news: true,
};

pub const SINGING: Project = Project {
    organisation: "Sound Minds Collective",
    legal_status: "Social enterprise",
    charity_number: None,
    founded: 2024,
    track_record: Some(
        "Our three founders ran the dementia singing group at Oakridge care home for four years as volunteers, before setting up the collective to reach people still living at home.",
    ),
    website: Some("https://soundminds.example"),
    address: "9 Orchard Close",
    town: "Oakridge",
    postcode: "NF8 4TS",
    contact: Contact {
        name: "Ruth Calloway",
        role: "Co-founder",
        email: "ruth@soundminds.example",
        phone: Some("07700 900 734"),
    },
    title: "Singing for the memory",
    summary: "Weekly singing sessions for people living with dementia and the people who care for them, led by a music therapist. Singing familiar songs eases anxiety and gives carers an hour to share with the person they look after, rather than care for them.",
    art_forms: &["Music"],
    starts: "2027-06-07",
    ends: "2027-12-13",
    participants: 40,
    audience: Some(150),
    groups: &["Older people", "Disabled people"],
    outreach: Some("Referrals from the memory clinic and the Northfield carers' centre, which both know our work."),
    budget: &[
        line("Music therapist, 24 sessions", FEES, 4_800.0),
        line("Keyboard and percussion", MATERIALS, 650.0),
        line("Hall hire, 24 mornings", VENUE_HIRE, 1_440.0),
        line("Community transport", ACCESS, 1_100.0),
    ],
    other_funding: None,
    volunteer_hours: Some(200),
    outdoors: Some(0),
    venues: &[Venue {
        name: "Oakridge Methodist Church Hall",
        kind: "Place of worship",
        capacity: Some(50),
        bus_stop: Some(0.3),
        step_free: false,
        access: Some(
            "There is a single step at the entrance; we will hire a ramp and keep the accessible toilet free.",
        ),
    }],
    workshops: Some(Workshops {
        sessions: 24,
        length: 60,
        facilitators: 2,
        checked: true,
        safeguarding: None,
    }),
    events: &[Event {
        name: "Winter sharing concert",
        at: "2027-12-11T15:00",
        ticketing: "Free",
        price: None,
    }],
    shares_news: false,
};

pub const FILMS: Project = Project {
    organisation: "Pinewood Film Club",
    legal_status: "Unincorporated association",
    charity_number: None,
    founded: 2015,
    track_record: None,
    website: Some("https://pinewood-film-club.example"),
    address: "Pinewood Library, Larch Avenue",
    town: "Pinewood",
    postcode: "NF3 7PL",
    contact: Contact {
        name: "Amira Haddad",
        role: "Projects lead",
        email: "amira@pinewood-film-club.example",
        phone: None,
    },
    title: "New Neighbours on Screen",
    summary: "Families who have come to Northfield as refugees will make short films about their first year here, with two film-makers and interpreters, and show them at a premiere for the whole neighbourhood.",
    art_forms: &["Film and digital"],
    starts: "2027-09-06",
    ends: "2028-02-26",
    participants: 18,
    audience: Some(250),
    groups: &["Refugees and asylum seekers", "Children and young people"],
    outreach: Some("Through the refugee welcome group at St Anne's and the English classes at Pinewood Library."),
    budget: &[
        line("Two film-makers, 10 sessions", FEES, 3_000.0),
        line("Three camera kits", MATERIALS, 1_200.0),
        line("Arabic and Dari interpreters", ACCESS, 900.0),
        line("Premiere venue hire", VENUE_HIRE, 300.0),
    ],
    other_funding: Some(Funding {
        funder: "Pinewood Rotary Club",
        amount: 500.0,
        status: "Confirmed",
    }),
    volunteer_hours: Some(60),
    outdoors: Some(10),
    venues: &[
        Venue {
            name: "Pinewood Library",
            kind: "Library",
            capacity: Some(40),
            bus_stop: Some(0.2),
            step_free: true,
            access: None,
        },
        Venue {
            name: "Editing sessions online",
            kind: "Online",
            capacity: None,
            bus_stop: None,
            step_free: true,
            access: None,
        },
    ],
    workshops: Some(Workshops {
        sessions: 10,
        length: 120,
        facilitators: 2,
        checked: true,
        safeguarding: Some(("2025-11-03", "Amira Haddad")),
    }),
    events: &[Event {
        name: "Premiere screening",
        at: "2028-02-19T18:30",
        ticketing: "Pay what you can",
        price: None,
    }],
    shares_news: true,
};

/// Still being written: its safeguarding policy is yet to come, and it has no events.
pub const DANCE: Project = Project {
    organisation: "Danceworks Northfield",
    legal_status: "Community interest company",
    charity_number: None,
    founded: 2012,
    track_record: None,
    website: None,
    address: "The Old Drill Hall, Queen Street",
    town: "Northfield town centre",
    postcode: "NF1 1DW",
    contact: Contact {
        name: "Leon Barrett",
        role: "Artistic director",
        email: "leon@danceworks-northfield.example",
        phone: Some("01632 960 481"),
    },
    title: "Dance in the Playground",
    summary: "Dance sessions at lunchtime in two primary schools, for children who don't take part in sport.",
    art_forms: &["Dance"],
    starts: "2027-09-13",
    ends: "2028-03-24",
    participants: 90,
    audience: None,
    groups: &["Children and young people"],
    outreach: Some("The schools will invite the children, with their parents' agreement."),
    budget: &[
        line("Two dancers, 30 sessions", FEES, 6_000.0),
        line("Music licences", OTHER, 200.0),
    ],
    other_funding: None,
    volunteer_hours: None,
    outdoors: Some(50),
    venues: &[
        Venue {
            name: "St Anne's Primary School",
            kind: "School",
            capacity: Some(200),
            bus_stop: Some(0.3),
            step_free: true,
            access: None,
        },
        Venue {
            name: "Upperby Primary School",
            kind: "School",
            capacity: Some(150),
            bus_stop: Some(0.5),
            step_free: true,
            access: None,
        },
    ],
    workshops: Some(Workshops {
        sessions: 30,
        length: 45,
        facilitators: 2,
        checked: true,
        safeguarding: None,
    }),
    events: &[],
    shares_news: false,
};

/// Barely started: only who the organisation is.
pub const CRAFTS: Project = Project {
    organisation: "Moorside Crafts Circle",
    legal_status: "Individual artist or collective",
    charity_number: None,
    founded: 2018,
    track_record: None,
    website: None,
    address: "4 Heather Bank",
    town: "Moorside",
    postcode: "NF7 2MS",
    contact: Contact {
        name: "Gwen Pritchard",
        role: "Organiser",
        email: "gwen@moorside-crafts.example",
        phone: None,
    },
    title: "",
    summary: "",
    art_forms: &[],
    starts: "",
    ends: "",
    participants: 0,
    audience: None,
    groups: &[],
    outreach: None,
    budget: &[],
    other_funding: None,
    volunteer_hours: None,
    outdoors: None,
    venues: &[],
    workshops: None,
    events: &[],
    shares_news: false,
};
