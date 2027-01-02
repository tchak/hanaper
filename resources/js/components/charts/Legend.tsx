import { type ChartTone, toneClasses } from './tones';

interface Props {
  items: { name: string; tone: ChartTone; value?: string }[];
}

/** What the colours of a chart stand for, with their values when there is one for each. */
export function Legend({ items }: Props) {
  return (
    <ul className="flex flex-wrap gap-x-5 gap-y-1 text-sm">
      {items.map(({ name, tone, value }) => (
        <li key={name} className="flex items-center gap-2">
          <span aria-hidden className={`size-3 shrink-0 ${toneClasses[tone]}`} />
          <span>
            {name}
            {value !== undefined && <strong className="ms-1.5 font-heading">{value}</strong>}
          </span>
        </li>
      ))}
    </ul>
  );
}
