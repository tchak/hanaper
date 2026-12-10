import { Plural } from '@lingui/react/macro';

/** How many members a team has, shown next to its name in a list of teams. */
export function MembersCount({ count }: { count: number }) {
  return (
    <span className="text-sm text-zinc-600 dark:text-zinc-400">
      <Plural
        value={count}
        _0="No members"
        one="# member"
        other="# members"
        comment="Next to a team's name in a list of teams: how many people belong to the team"
      />
    </span>
  );
}
