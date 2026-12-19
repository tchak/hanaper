import { Plural } from '@lingui/react/macro';

/**
 * How many applications there are, shown next to a name in a list: those a repository holds for its reviewer, those
 * submitted to a team, or those marked with a label.
 */
export function ApplicationsCount({ count }: { count: number }) {
  return (
    <span className="text-sm text-fg-muted">
      <Plural
        value={count}
        _0="No applications"
        one="# application"
        other="# applications"
        comment="Next to a name in a list: how many applications, as for a job or a grant, a repository holds for its reviewer, were submitted to a team, or are marked with a label"
      />
    </span>
  );
}
