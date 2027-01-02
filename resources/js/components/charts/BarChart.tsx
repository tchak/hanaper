import { Trans } from '@lingui/react/macro';
import { barY, defineChart } from '@tanstack/charts';
import { group } from '@tanstack/charts/group';
import { Chart } from '@tanstack/charts/react';
import { scaleBand } from '@tanstack/charts/scales/band';
import { scaleLinear } from '@tanstack/charts/scales/linear';
import { tooltip } from '@tanstack/charts/tooltip';

import { Disclosure } from '../Disclosure';
import { Legend } from './Legend';
import { type ChartTone, tonePaints } from './tones';

interface Category {
  key: string;
  /** What it is called under its bars, where there is little room. */
  label: string;
  /** What it is called in full, where its values are told. */
  name: string;
}

interface Series {
  name: string;
  tone: ChartTone;
  /** One for each category, in their order. */
  values: number[];
}

interface Props {
  /** What the chart shows, for those who can't see it. */
  label: string;
  /** What the categories are, which heads their column in the table. */
  categoriesName: string;
  categories: Category[];
  /** With several, each category has a bar for each, side by side, and a legend tells them apart. */
  series: Series[];
  /** How to write a value. */
  format: (value: number) => string;
  /** What the axis of the categories measures, when their labels don't tell. */
  axisLabel?: string;
}

const line = { stroke: 'var(--color-line)', strokeOpacity: 1 };
const tickLabels = { opacity: 1 };

/** The room a category needs for its label to be level, in pixels. */
const levelLabelWidth = 45;

/** The tooltip as the other boxes that float over a page, which it only takes through these. */
const tooltipClassName = [
  '[--ts-chart-tooltip-font:400_0.75rem/1.5_var(--font-sans)]',
  '[--ts-chart-tooltip-color:var(--color-fg)]',
  '[--ts-chart-tooltip-background:var(--color-surface)]',
  '[--ts-chart-tooltip-border:1px_solid_var(--color-line-strong)]',
  '[--ts-chart-tooltip-border-radius:var(--radius-control)]',
].join(' ');

/** Bars for each category. The arrow keys go through them, and a table under them has the same values. */
export function BarChart({ label, categoriesName, categories, series, format, axisLabel }: Props) {
  const byKey = new Map(categories.map((category, index) => [category.key, { ...category, index }]));
  const bars = series.flatMap(({ name, values }) =>
    categories.map(({ key }, index) => ({ key, series: name, value: values[index] ?? 0 })),
  );

  // What is counted one by one has no value between two whole numbers to mark on the axis.
  const isCounted = bars.every(({ value }) => Number.isInteger(value));
  const highest = Math.max(1, ...bars.map(({ value }) => value));
  const tickCount = isCounted ? Math.min(4, highest) : 4;

  const definition = defineChart(
    ({ width }) => ({
      marks: [barY(bars, { x: 'key', y: 'value', color: 'series', layout: group({ padding: 0.1 }) })],
      color: { domain: series.map(({ name }) => name), range: series.map(({ tone }) => tonePaints[tone]) },
      scales: {
        x: {
          scale: () => scaleBand().padding(0.25),
          axis: {
            line,
            ticks: { size: 0, format: (key: string) => byKey.get(key)?.label ?? key },
            // Each label stays, whatever the room: the next ones don't always tell what it was.
            tickLabels: {
              ...tickLabels,
              thin: false,
              ...(width < categories.length * levelLabelWidth && { rotate: -45 }),
            },
            ...(axisLabel && { label: { text: axisLabel, fontSize: 12, fontWeight: 400, opacity: 1 } }),
          },
        },
        y: {
          scale: scaleLinear,
          nice: true,
          grid: line,
          axis: { line: false, ticks: { size: 0, count: tickCount, format }, tickLabels },
        },
      },
      theme: { foreground: 'var(--color-fg)', muted: 'var(--color-fg-muted)', grid: 'var(--color-line)' },
    }),
    {
      focus: 'group-x',
      tooltip: {
        use: tooltip,
        className: tooltipClassName,
        // The library would go by the language of the browser, and name what is on each axis `x` and `y`.
        formatGroup: ([point]) => {
          const category = byKey.get(String(point?.xValue));
          if (!category) return '';

          return [
            category.name,
            ...series.map(({ name, values }) => `${name}: ${format(values[category.index] ?? 0)}`),
          ].join('\n');
        },
      },
    },
  );

  return (
    <div className="flex min-w-0 flex-col gap-4">
      {series.length > 1 && <Legend items={series} />}

      <Chart definition={definition} ariaLabel={label} height={240} initialWidth={800} />

      <Disclosure
        title={
          <Trans comment="Under a chart, pressed to show the values it is drawn from in a table">Show as a table</Trans>
        }
      >
        <table className="w-full text-left text-sm">
          <caption className="sr-only">{label}</caption>
          <thead>
            <tr className="border-b border-line text-fg-muted">
              <th scope="col" className="py-2 pe-4 font-medium">
                {categoriesName}
              </th>
              {series.map(({ name }) => (
                <th key={name} scope="col" className="py-2 ps-4 text-right font-medium">
                  {name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {categories.map(({ key, name }, index) => (
              <tr key={key} className="border-b border-line last:border-0">
                <th scope="row" className="py-2 pe-4 font-normal">
                  {name}
                </th>
                {series.map(({ name, values }) => (
                  <td key={name} className="py-2 ps-4 text-right tabular-nums">
                    {format(values[index] ?? 0)}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </Disclosure>
    </div>
  );
}
