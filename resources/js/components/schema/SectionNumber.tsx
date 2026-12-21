/** The number of a section ahead of its label, if it has one. */
export function SectionNumber({ number }: { number: string | undefined }) {
  return number && <span className="text-fg-muted tabular-nums">{number} </span>;
}
