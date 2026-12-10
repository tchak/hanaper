import { Plural } from '@lingui/react/macro';

/** How many applications a repository holds for its reviewer, shown next to its name in a list of repositories. */
export function ApplicationsCount({ count }: { count: number }) {
  return (
    <span className="text-sm text-zinc-600 dark:text-zinc-400">
      <Plural
        value={count}
        _0="No applications"
        one="# application"
        other="# applications"
        comment="Next to a repository's name in the list of repositories a user reviews: how many applications, as for a job or a grant, were submitted to the user's teams"
      />
    </span>
  );
}
