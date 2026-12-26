import type { Contradiction, DescribedCondition } from '../schema/types';

export interface NamedTeam {
  id: string;
  name: string;
}

/** What keeps the condition of a team from sending it the applications that it should. */
export type RouteIssue =
  /** It lacks something, or looks at what the form no longer has: no application meets it. */
  | { issue: 'broken' }
  /** No answers meet it. */
  | { issue: 'never_met'; contradictions: Contradiction[] }
  /** Answers meet it, but none meet the rules at these places, any of which it holds by. */
  | { issue: 'rules_never_met'; rules: { place: number[]; contradictions: Contradiction[] }[] };

/** What sends applications to a team of a repository. */
export interface RoutingRule {
  team: NamedTeam;
  condition: DescribedCondition;
  issue: RouteIssue | null;
  /** The names of the teams ahead of it whose conditions some of the applications it asks for may meet as well. */
  overlapped_by: string[];
}
