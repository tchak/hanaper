import { Plural, Trans, useLingui } from '@lingui/react/macro';

import { Breadcrumb, Breadcrumbs } from '../../components/Breadcrumbs';
import { Card } from '../../components/Card';
import { BarChart } from '../../components/charts/BarChart';
import { ShareBar } from '../../components/charts/ShareBar';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';

interface Decisions {
  /** The first days of the first and of the last month they were made in. */
  first_month: string;
  last_month: string;
  /** Within how many days half of the applications were decided on. */
  half_within: number;
  /** Within how many days 9 in 10 of them were. */
  most_within: number;
  /** The shares, in percent, of those that took from so many days to so many, the longest having no end. */
  times: { from: number; to: number | null; share: number }[];
  /** In percent, from `few`, which stands for that or less, to `most`, which stands for that or more. */
  approved: number;
  /** Null, as `dismissed`, when few were approved: the two would tell whether any was. */
  rejected: number | null;
  dismissed: number | null;
}

/** The bounds of the shares of `Decisions`, as the server has them. */
const few = 5;
const most = 95;

interface Props {
  title: string;
  start_url: string;
  repository: { name: string };
  statistics: {
    waiting: number;
    /** What was decided is null in every month while there is too little of it to tell. */
    months: { month: string; submitted: number; decided: number | null }[];
    /** Null while there are too few to tell of them without telling how one of them ended. */
    decisions: Decisions | null;
  };
}

export default function Statistics({ title, start_url, repository, statistics }: Props) {
  const { decisions, waiting, months } = statistics;
  const isDecidedTold = months.some(({ decided }) => decided !== null);

  return (
    <AppLayout
      breadcrumbs={
        <Breadcrumbs>
          <Breadcrumb href={start_url} isName>
            {repository.name}
          </Breadcrumb>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page with the statistics of a repository, for those who think of applying">
              Statistics
            </Trans>
          </Breadcrumb>
        </Breadcrumbs>
      }
    >
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-heading">{title}</h1>
        {decisions && <Period decisions={decisions} />}
      </div>

      {decisions ? (
        <>
          <Times decisions={decisions} />
          <Outcomes decisions={decisions} />
        </>
      ) : (
        <Card>
          <p className={muted}>
            <Trans comment="In the statistics of a repository, in place of the times its decisions took and of what they were">
              Too few applications were decided on so far to tell how long a decision takes and how applications end.
            </Trans>
          </p>
        </Card>
      )}

      <Card className="flex flex-col gap-4">
        <div className="flex flex-col gap-1">
          <h2 className="text-lg font-heading">
            <Plural
              value={waiting}
              _0="No application is waiting for a decision"
              one="# application is waiting for a decision"
              other="# applications are waiting for a decision"
              comment="Heading in the statistics of a repository: how many applications were submitted and not decided on yet"
            />
          </h2>
          {months.length > 0 && (
            <p className={muted}>
              {isDecidedTold ? (
                <Trans comment="In the statistics of a repository, above a chart with two bars for each month">
                  Applications submitted and decided on each month
                </Trans>
              ) : (
                <Trans comment="In the statistics of a repository, above a chart with a bar for each month">
                  Applications submitted each month
                </Trans>
              )}
            </p>
          )}
        </div>
        {months.length > 0 && <Flow months={months} isDecidedTold={isDecidedTold} />}
      </Card>
    </AppLayout>
  );
}

function Period({ decisions }: { decisions: Decisions }) {
  const { i18n } = useLingui();
  // A month is the same one wherever it is read.
  const inFull = new Intl.DateTimeFormat(i18n.locale, { month: 'long', year: 'numeric', timeZone: 'UTC' });
  const from = inFull.format(new Date(decisions.first_month));
  const to = inFull.format(new Date(decisions.last_month));

  return (
    <p className={muted}>
      {from === to ? (
        <Trans comment="Under the title of the statistics of a repository; {to} is a month, such as January 2026">
          Based on the decisions made in {to}.
        </Trans>
      ) : (
        <Trans comment="Under the title of the statistics of a repository; {from} and {to} are months, such as January 2026">
          Based on the decisions made from {from} to {to}.
        </Trans>
      )}
    </p>
  );
}

function Times({ decisions }: { decisions: Decisions }) {
  const { t, i18n } = useLingui();
  const days = new Intl.NumberFormat(i18n.locale, { style: 'unit', unit: 'day', unitDisplay: 'long' });
  const percent = new Intl.NumberFormat(i18n.locale, { style: 'percent' });
  const half = days.format(decisions.half_within);
  const most = days.format(decisions.most_within);

  return (
    <Card className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <h2 className="text-lg font-heading">
          {half === most ? (
            <Trans comment="Heading in the statistics of a repository; {most} is a duration, such as 21 days">
              9 in 10 applications were decided on within {most}
            </Trans>
          ) : (
            <Trans comment="Heading in the statistics of a repository; {half} and {most} are durations, such as 21 days">
              Half of the applications were decided on within {half}, and 9 in 10 within {most}
            </Trans>
          )}
        </h2>
        <p className={muted}>
          <Trans comment="In the statistics of a repository, under how long its decisions take">
            From the submission of an application to its decision. Those still waiting aren’t counted.
          </Trans>
        </p>
      </div>

      <BarChart
        label={t({
          comment: 'Accessible name of a chart in the statistics of a repository',
          message: 'Share of the applications by time until their decision',
        })}
        categoriesName={t({
          comment: 'Heading of a column of durations, in the table of a chart of the statistics of a repository',
          message: 'Time until the decision',
        })}
        axisLabel={t({
          comment: 'Under the axis of a chart whose labels are numbers of days, such as 2–3',
          message: 'Days until the decision',
        })}
        categories={decisions.times.map(({ from, to }) => {
          const over = days.format(from - 1);

          return {
            key: String(from),
            label: to === null ? `> ${from - 1}` : from === to ? String(from) : `${from}–${to}`,
            name:
              to === null
                ? t({ comment: '{over} is a duration, such as 90 days', message: `Over ${over}` })
                : from === to
                  ? days.format(from)
                  : days.formatRange(from, to),
          };
        })}
        series={[
          {
            name: t({
              comment: 'What a chart of the statistics of a repository measures: a part of all its applications',
              message: 'Share of the applications',
            }),
            tone: 'primary',
            values: decisions.times.map(({ share }) => share / 100),
          },
        ]}
        format={(share) => percent.format(share)}
      />
    </Card>
  );
}

function Outcomes({ decisions }: { decisions: Decisions }) {
  const { t, i18n } = useLingui();
  const percent = new Intl.NumberFormat(i18n.locale, { style: 'percent' });
  const write = (share: number) => {
    const bound = percent.format(share / 100);

    if (share <= few) return t({ comment: '{bound} is a percentage, such as 5%', message: `${bound} or less` });
    if (share >= most) return t({ comment: '{bound} is a percentage, such as 95%', message: `${bound} or more` });

    return bound;
  };
  const approved = write(decisions.approved);
  const others =
    decisions.rejected === null || decisions.dismissed === null
      ? [
          {
            name: t({
              comment: 'Applications that were rejected or dismissed, before their share',
              message: 'Not approved',
            }),
            tone: 'neutral' as const,
            share: most,
          },
        ]
      : [
          {
            name: t({
              context: 'several applications',
              comment: 'Applications that were closed without being approved or rejected, before their share',
              message: 'Dismissed',
            }),
            tone: 'neutral' as const,
            share: decisions.dismissed,
          },
          {
            name: t({
              context: 'several applications',
              comment: 'Applications that were examined and refused, before their share',
              message: 'Rejected',
            }),
            tone: 'danger' as const,
            share: decisions.rejected,
          },
        ];
  const parts = [
    {
      name: t({
        context: 'several applications',
        comment: 'Applications that were examined and accepted, before their share',
        message: 'Approved',
      }),
      tone: 'success' as const,
      share: decisions.approved,
    },
    ...others,
  ];

  return (
    <Card className="flex flex-col gap-4">
      <h2 className="text-lg font-heading">
        <Trans comment="Heading in the statistics of a repository; {approved} is a percentage, or a bound such as 95% or more">
          {approved} of the applications decided on were approved
        </Trans>
      </h2>

      <ShareBar parts={parts.map((part) => ({ ...part, value: write(part.share) }))} />
    </Card>
  );
}

function Flow({ months, isDecidedTold }: { months: Props['statistics']['months']; isDecidedTold: boolean }) {
  const { t, i18n } = useLingui();
  const short = new Intl.DateTimeFormat(i18n.locale, { month: 'short', timeZone: 'UTC' });
  const inFull = new Intl.DateTimeFormat(i18n.locale, { month: 'long', year: 'numeric', timeZone: 'UTC' });
  const number = new Intl.NumberFormat(i18n.locale);

  return (
    <BarChart
      label={
        isDecidedTold
          ? t({
              comment: 'Accessible name of a chart in the statistics of a repository',
              message: 'Applications submitted and decided on each month',
            })
          : t({
              comment: 'Accessible name of a chart in the statistics of a repository',
              message: 'Applications submitted each month',
            })
      }
      categoriesName={t({
        comment: 'Heading of a column of months, in the table of a chart of the statistics of a repository',
        message: 'Month',
      })}
      categories={months.map(({ month }) => ({
        key: month,
        label: short.format(new Date(month)),
        name: inFull.format(new Date(month)),
      }))}
      series={[
        {
          name: t({
            context: 'several applications',
            comment: 'In a chart of the statistics of a repository: how many applications were sent in a month',
            message: 'Submitted',
          }),
          tone: 'neutral',
          values: months.map(({ submitted }) => submitted),
        },
        ...(isDecidedTold
          ? [
              {
                name: t({
                  comment:
                    'In a chart of the statistics of a repository: how many applications were decided on in a month',
                  message: 'Decided on',
                }),
                tone: 'primary' as const,
                values: months.map(({ decided }) => decided ?? 0),
              },
            ]
          : []),
      ]}
      format={(count) => number.format(count)}
    />
  );
}
