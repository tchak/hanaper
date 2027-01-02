//! What applicants can expect of a repository, from what became of the applications it had. Anyone
//! reads it, and may compare it with what it was before, so it never tells how a particular one
//! ended: what was decided is only told of `MIN_DECISIONS` decisions at a time, and never changes
//! once it was told.

use std::collections::BTreeSet;

use laravel::str::Uuid;
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};
use laravel::{cache, db};
use serde::{Deserialize, Serialize};

use crate::config::documents::Documents;
use crate::models::{Application, ApplicationState, Repository};

#[derive(Debug, Serialize, Deserialize)]
pub struct RepositoryStatistics {
    /// How many applications wait for a decision now.
    pub waiting: u64,
    /// The last complete months, from the first that had something in it.
    pub months: Vec<Month>,
    /// None until there are `MIN_DECISIONS` of them.
    pub decisions: Option<Decisions>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Month {
    /// Its first day.
    pub month: Date,
    pub submitted: i64,
    /// None in every month when there are fewer than `MIN_DECISIONS` in all: they would tell when a
    /// particular application was decided on.
    pub decided: Option<i64>,
}

/// How long the decisions of some months took, and what they were. The shares are in percent.
#[derive(Debug, Serialize, Deserialize)]
pub struct Decisions {
    /// The first and the last of the months, each told by its first day.
    pub first_month: Date,
    pub last_month: Date,
    /// Within how many days half of the applications were decided on.
    pub half_within: i32,
    /// Within how many days 9 in 10 of them were.
    pub most_within: i32,
    pub times: Vec<TimeShare>,
    /// From `Decisions::FEW`, which stands for that or less, to `Decisions::MOST`, which stands for
    /// that or more: that all ended the same way, or none did in one, would tell of each of them.
    pub approved: u8,
    /// As `approved`. None, as `dismissed`, when few were approved: what the two add up to would
    /// tell whether any was.
    pub rejected: Option<u8>,
    pub dismissed: Option<u8>,
}

impl Decisions {
    const FEW: u8 = 5;
    const MOST: u8 = 95;
}

/// The share of the decisions that took from so many days to so many, both included.
#[derive(Debug, Serialize, Deserialize)]
pub struct TimeShare {
    pub from: i32,
    /// None for the longest.
    pub to: Option<i32>,
    pub share: u8,
}

/// How many applications were decided on in the same way, within as many days and in the same month.
struct Decided {
    month: Date,
    /// The month the decisions were taken back in, if they were.
    taken_back: Option<Date>,
    state: ApplicationState,
    days: i32,
    count: i64,
}

impl Decided {
    /// Whether the decisions were made by the end of the month, and not taken back by then.
    fn stands_at_end_of(&self, month: Date) -> bool {
        self.month <= month && self.taken_back.is_none_or(|taken_back| taken_back > month)
    }
}

impl RepositoryStatistics {
    const MONTHS: i64 = 12;

    /// With fewer decisions, who knows of some of them could tell the others.
    const MIN_DECISIONS: i64 = 20;

    /// The statistics as they were within the day: many may read them, and they take reading every
    /// application of the repository.
    pub async fn of(repository: &Repository) -> laravel::Result<Self> {
        let id = repository.id;
        let month = this_month()?;

        cache::flexible(
            &format!("repository-statistics:{id}:{month}"),
            1.hour(),
            1.day(),
            async move || Self::compute(id).await,
        )
        .await
    }

    async fn compute(repository_id: Uuid) -> laravel::Result<Self> {
        let end = this_month()?;
        let decided = decided(repository_id, end).await?;
        let waiting = Application::query()
            .filter(Application::repository_id.eq(repository_id))
            .filter(Application::state.is_in([ApplicationState::Submitted, ApplicationState::UnderReview]))
            .count()
            .await?;

        Ok(Self {
            waiting,
            months: months(repository_id, end, &decided).await?,
            decisions: decisions(&decided)?,
        })
    }
}

/// The first day of the current month, in the time zone of `Documents`: every visitor is shown the
/// same months.
fn this_month() -> laravel::Result<Date> {
    let zone = laravel::config().section::<Documents>().time_zone.0.clone();

    Ok(laravel::now().with_time_zone(zone).date().first_of_month())
}

/// When the day starts, in the time zone of `Documents`.
fn start_of(day: Date) -> laravel::Result<Timestamp> {
    let zone = laravel::config().section::<Documents>().time_zone.0.clone();

    Ok(day.to_zoned_datetime(zone)?.timestamp())
}

/// The time zone of `Documents`, as the database names it.
fn zone() -> String {
    laravel::config()
        .section::<Documents>()
        .time_zone
        .0
        .iana_name()
        .unwrap_or("UTC")
        .to_owned()
}

/// Every decision made before the month, from the quickest. They come from the log of the
/// applications, which is only ever added to: what it says of a month that is over never changes,
/// though a decision is taken back later.
async fn decided(repository_id: Uuid, end: Date) -> laravel::Result<Vec<Decided>> {
    #[derive(db::FromRow)]
    struct Row {
        month: String,
        taken_back: Option<String>,
        state: ApplicationState,
        days: i32,
        count: i64,
    }

    let (zone, until) = (zone(), start_of(end)?);
    // A day that was started counts, so that a decision always came within the days that are told.
    let rows: Vec<Row> = db::query!(
        "SELECT to_char(decided_at AT TIME ZONE 'UTC' AT TIME ZONE {zone}, 'YYYY-MM-01') AS month, \
                to_char(taken_back_at AT TIME ZONE 'UTC' AT TIME ZONE {zone}, 'YYYY-MM-01') AS taken_back, \
                state, \
                greatest(ceil(extract(epoch FROM decided_at - submitted_at) / 86400), 1)::int AS days, \
                count(*) AS count \
         FROM ( \
             SELECT applications.submitted_at, transitions.to_state AS state, transitions.created_at AS decided_at, \
                    lead(transitions.created_at) OVER ( \
                        PARTITION BY applications.id ORDER BY transitions.created_at, transitions.id \
                    ) AS taken_back_at \
             FROM applications \
             JOIN application_transitions AS transitions ON transitions.application_id = applications.id \
             WHERE applications.repository_id = {repository_id} \
               AND (transitions.to_state IN ('approved', 'rejected', 'dismissed') \
                    OR transitions.from_state IN ('approved', 'rejected', 'dismissed')) \
         ) AS decisions \
         WHERE state IN ('approved', 'rejected', 'dismissed') AND decided_at < {until} \
         GROUP BY month, taken_back, state, days ORDER BY days"
    )
    .select_as()
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(Decided {
                month: row.month.parse()?,
                taken_back: row.taken_back.map(|month| month.parse()).transpose()?,
                state: row.state,
                days: row.days,
                count: row.count,
            })
        })
        .collect()
}

async fn months(repository_id: Uuid, end: Date, decided: &[Decided]) -> laravel::Result<Vec<Month>> {
    #[derive(db::FromRow)]
    struct Row {
        month: String,
        count: i64,
    }

    let zone = zone();
    let start = end.checked_sub(RepositoryStatistics::MONTHS.months())?;
    let (from, until) = (start_of(start)?, start_of(end)?);
    let submitted: Vec<Row> = db::query!(
        "SELECT to_char(submitted_at AT TIME ZONE 'UTC' AT TIME ZONE {zone}, 'YYYY-MM-01') AS month, \
                count(*) AS count \
         FROM applications \
         WHERE repository_id = {repository_id} AND submitted_at >= {from} AND submitted_at < {until} \
         GROUP BY month"
    )
    .select_as()
    .await?;

    let mut months = Vec::new();
    let mut month = start;

    while month < end {
        let name = month.to_string();

        months.push(Month {
            month,
            submitted: submitted
                .iter()
                .find(|row| row.month == name)
                .map_or(0, |row| row.count),
            decided: Some(count(decided, |decided| {
                decided.month == month && decided.stands_at_end_of(month)
            })),
        });
        month = month.checked_add(1.month())?;
    }

    if months.iter().filter_map(|month| month.decided).sum::<i64>() < RepositoryStatistics::MIN_DECISIONS {
        for month in &mut months {
            month.decided = None;
        }
    }

    let first = months
        .iter()
        .position(|month| month.submitted > 0 || month.decided.is_some_and(|decided| decided > 0))
        .unwrap_or(months.len());

    Ok(months.split_off(first))
}

/// The decisions are told of in periods of whole months, each with `MIN_DECISIONS` or more. A period
/// is over with the month that gives it enough of them, as they stand at the end of that month, and
/// the decisions made since wait for the next one to be: comparing what is told before and after
/// never singles one out.
fn decisions(decided: &[Decided]) -> laravel::Result<Option<Decisions>> {
    let mut periods: Vec<(Date, Date)> = Vec::new();
    let mut first = None;

    for month in decided.iter().map(|decided| decided.month).collect::<BTreeSet<_>>() {
        let start = *first.get_or_insert(month);
        let standing = count(decided, |decided| {
            decided.month >= start && decided.stands_at_end_of(month)
        });

        if standing >= RepositoryStatistics::MIN_DECISIONS {
            periods.push((start, month));
            first = None;
        }
    }

    let Some(&(_, last_month)) = periods.last() else {
        return Ok(None);
    };
    // The periods within a year of the last one, which may be longer than that itself.
    let since = last_month.checked_sub((RepositoryStatistics::MONTHS - 1).months())?;
    periods.retain(|&(first, last)| first >= since || last == last_month);

    let in_periods: Vec<&Decided> = decided
        .iter()
        .filter(|decided| {
            periods
                .iter()
                .any(|&(first, last)| decided.month >= first && decided.stands_at_end_of(last))
        })
        .collect();
    let told = |is_counted: &dyn Fn(&Decided) -> bool| count(in_periods.iter().copied(), is_counted);
    let total = told(&|_| true);

    // The fewest days so many tenths of the applications were decided on within.
    let within = |tenths: i64| {
        in_periods
            .iter()
            .map(|decided| decided.days)
            .find(|days| told(&|decided| decided.days <= *days) * 10 >= total * tenths)
            .unwrap_or_default()
    };
    let times = [
        (1, Some(1)),
        (2, Some(3)),
        (4, Some(7)),
        (8, Some(14)),
        (15, Some(30)),
        (31, Some(60)),
        (61, Some(90)),
        (91, None),
    ]
    .map(|(from, to)| TimeShare {
        from,
        to,
        share: share(
            told(&|decided| decided.days >= from && to.is_none_or(|to| decided.days <= to)),
            total,
        ),
    });
    let ended = |state: ApplicationState| {
        share(told(&|decided| decided.state == state), total).clamp(Decisions::FEW, Decisions::MOST)
    };
    let approved = ended(ApplicationState::Approved);
    let ended_otherwise = |state| (approved > Decisions::FEW).then(|| ended(state));

    Ok(Some(Decisions {
        first_month: periods[0].0,
        last_month,
        half_within: within(5),
        most_within: within(9),
        times: times.into(),
        approved,
        rejected: ended_otherwise(ApplicationState::Rejected),
        dismissed: ended_otherwise(ApplicationState::Dismissed),
    }))
}

fn count<'a>(decided: impl IntoIterator<Item = &'a Decided>, is_counted: impl Fn(&Decided) -> bool) -> i64 {
    decided
        .into_iter()
        .filter(|decided| is_counted(decided))
        .map(|decided| decided.count)
        .sum()
}

/// How much of the total it is, in percent: 0 only for none of it, and 100 only for all of it.
fn share(count: i64, total: i64) -> u8 {
    match count {
        0 => 0,
        count if count == total => 100,
        count => ((count * 100 + total / 2) / total).clamp(1, 99) as u8,
    }
}
