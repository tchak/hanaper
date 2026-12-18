import { Plural } from '@lingui/react/macro';

/** How many repositories a team is assigned to, shown next to its name in a list of teams. */
export function RepositoriesCount({ count }: { count: number }) {
  return (
    <span className="text-sm text-fg-muted">
      <Plural
        value={count}
        _0="No repositories"
        one="# repository"
        other="# repositories"
        comment="Next to a team's name in a list of teams: how many repositories the team reviews the applications of"
      />
    </span>
  );
}
