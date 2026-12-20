/** What a token can be given access to, as the server names them. */
export const kinds = ['organizations', 'teams', 'applications'] as const;
export type Kind = (typeof kinds)[number];

export type Permission = 'read' | 'write';
export type Lifetime = 'week' | 'month' | 'quarter' | 'year';

/** What the form holds of one kind: the access it gives, and to which of the user's. */
export interface ScopeChoice {
  permission: Permission | null;
  /** All of the user's, those that come later included, rather than those in `ids`. */
  all: boolean;
  ids: string[];
}

export interface TokenChoices {
  name: string;
  lifetime: Lifetime;
  currentPassword: string;
  scopes: Record<Kind, ScopeChoice>;
}

export const noAccess: ScopeChoice = { permission: null, all: false, ids: [] };

/** What the form sends: the ids picked go only when the token is given some of the kind, not all of it. */
export function requestOf({ name, lifetime, currentPassword, scopes }: TokenChoices) {
  const scope = ({ permission, all, ids }: ScopeChoice) => ({
    permission,
    all: permission !== null && all,
    ids: permission !== null && !all ? ids : [],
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

/** What a token gives of one kind, as the server lists it: the names of those it picked, unless it has them all. */
export interface GrantedScope {
  permission: Permission | null;
  all: boolean;
  picked: string[];
}

/** What a token reaches of a kind: all of them, or the first few names it picked and how many more there are. */
export type Reach = { all: true } | { all: false; names: string[]; more: number };

export interface Summary {
  kind: Kind;
  permission: Permission;
  reach: Reach;
}

/** The names a summary lists before it only counts the others. */
const SHOWN = 3;

/** What a token gives, kind by kind, leaving out the kinds it gives nothing of. */
export function summary(scopes: Record<Kind, GrantedScope>): Summary[] {
  return kinds.flatMap((kind) => {
    const { permission, all, picked } = scopes[kind];

    if (permission === null) return [];

    const reach: Reach = all
      ? { all: true }
      : { all: false, names: picked.slice(0, SHOWN), more: Math.max(0, picked.length - SHOWN) };

    return [{ kind, permission, reach }];
  });
}
