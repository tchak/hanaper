/** What a token can be given access to, as the server names them. */
export const kinds = ['organizations', 'teams', 'applications'] as const;
export type Kind = (typeof kinds)[number];

export type Permission = 'read' | 'write';
export type Lifetime = 'week' | 'month' | 'quarter' | 'year';

/**
 * Which of the user's a token reaches of a kind: all of them, those come later included, those picked, or only what is
 * on the repositories picked.
 */
export type Reach = 'all' | 'picked' | 'repositories';

/** What the form holds of one kind: the access it gives, and to which of the user's. */
export interface ScopeChoice {
  permission: Permission | null;
  reach: Reach;
  ids: string[];
  repositoryIds: string[];
}

export interface TokenChoices {
  name: string;
  lifetime: Lifetime;
  currentPassword: string;
  scopes: Record<Kind, ScopeChoice>;
}

export const noAccess: ScopeChoice = { permission: null, reach: 'picked', ids: [], repositoryIds: [] };

/** The lifetimes a token can have, from the shortest. */
const lifetimes: Lifetime[] = ['week', 'month', 'quarter', 'year'];

/** The longest a token can last that reaches all of a kind, those the user gets later included. */
const longestReachingAll: Lifetime = 'month';

/** Whether the token is given all of some kind, rather than what is picked of it. */
export function reachesAll(scopes: Record<Kind, ScopeChoice>): boolean {
  return kinds.some((kind) => scopes[kind].permission !== null && scopes[kind].reach === 'all');
}

/** Whether the choices let the token last that long: one that reaches all of a kind lasts 30 days at most. */
export function allowsLifetime(scopes: Record<Kind, ScopeChoice>, lifetime: Lifetime): boolean {
  return !reachesAll(scopes) || lifetimes.indexOf(lifetime) <= lifetimes.indexOf(longestReachingAll);
}

/** The choices, with a lifetime they no longer allow cut down to the longest they do. */
export function withinLimits(choices: TokenChoices): TokenChoices {
  return allowsLifetime(choices.scopes, choices.lifetime) ? choices : { ...choices, lifetime: longestReachingAll };
}

/** What the form sends: of the ids picked, only those of what the token reaches, when it is given the kind at all. */
export function requestOf({ name, lifetime, currentPassword, scopes }: TokenChoices) {
  const scope = ({ permission, reach, ids, repositoryIds }: ScopeChoice) => ({
    permission,
    reach,
    ids: permission !== null && reach === 'picked' ? ids : [],
    repository_ids: permission !== null && reach === 'repositories' ? repositoryIds : [],
  });

  return {
    name: name.trim(),
    current_password: currentPassword,
    lifetime,
    organizations: scope(scopes.organizations),
    teams: scope(scopes.teams),
    applications: scope(scopes.applications),
  };
}

/**
 * What a token gives of one kind, as the server lists it: the names of the resources or the repositories it picked,
 * depending on what it reaches.
 */
export interface GrantedScope {
  permission: Permission | null;
  reach: Reach;
  picked: string[];
}

/** What a token reaches of a kind: all of them, or the first few names it picked and how many more there are. */
export type Reached = { of: 'all' } | { of: 'picked' | 'repositories'; names: string[]; more: number };

export interface Summary {
  kind: Kind;
  permission: Permission;
  reached: Reached;
}

/** The names a summary lists before it only counts the others. */
const SHOWN = 3;

/** What a token gives, kind by kind, leaving out the kinds it gives nothing of. */
export function summary(scopes: Record<Kind, GrantedScope>): Summary[] {
  return kinds.flatMap((kind) => {
    const { permission, reach, picked } = scopes[kind];

    if (permission === null) return [];

    const reached: Reached =
      reach === 'all'
        ? { of: 'all' }
        : { of: reach, names: picked.slice(0, SHOWN), more: Math.max(0, picked.length - SHOWN) };

    return [{ kind, permission, reached }];
  });
}
