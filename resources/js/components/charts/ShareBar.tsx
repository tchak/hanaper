import { Legend } from './Legend';
import { type ChartTone, toneClasses } from './tones';

interface Props {
  /** The parts of the whole: how large each is beside the others, and how its share is written. */
  parts: { name: string; tone: ChartTone; share: number; value: string }[];
}

/** How a whole is divided, as a bar cut into its parts, whose shares the legend tells. */
export function ShareBar({ parts }: Props) {
  return (
    <div className="flex flex-col gap-3">
      <div aria-hidden className="flex h-7 gap-0.5">
        {parts.map(({ name, tone, share }) => (
          <div key={name} className={toneClasses[tone]} style={{ flexGrow: share }} />
        ))}
      </div>
      <Legend items={parts} />
    </div>
  );
}
