import { ApplicationsCount } from './ApplicationsCount';
import { MembersCount } from './MembersCount';
import { RepositoriesCount } from './RepositoriesCount';

/** How many members, repositories and submitted applications a team has, under its name in a list of teams. */
export function TeamCounts({
  team,
}: {
  team: { members_count: number; repositories_count: number; applications_count: number };
}) {
  return (
    <span className="flex flex-wrap gap-x-3 gap-y-1">
      <MembersCount count={team.members_count} />
      <RepositoriesCount count={team.repositories_count} />
      <ApplicationsCount count={team.applications_count} />
    </span>
  );
}
