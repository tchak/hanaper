import { describe, expect, test } from 'vite-plus/test';

import {
  allowsLifetime,
  type GrantedScope,
  noAccess,
  requestOf,
  summary,
  type TokenChoices,
  withinLimits,
} from './tokenScopes';

const none: GrantedScope = { permission: null, reach: 'picked', picked: [] };

describe('requestOf', () => {
  const choices: TokenChoices = {
    name: '  Back office export ',
    lifetime: 'month',
    currentPassword: 'secret',
    scopes: {
      organizations: { permission: 'read', reach: 'picked', ids: ['acme'], repositoryIds: ['housing'] },
      teams: { permission: 'write', reach: 'all', ids: ['reviewers'], repositoryIds: ['housing'] },
      applications: { permission: 'write', reach: 'repositories', ids: ['draft'], repositoryIds: ['grants'] },
    },
  };

  test('sends only the ids of what a kind reaches', () => {
    expect(requestOf(choices)).toEqual({
      name: 'Back office export',
      current_password: 'secret',
      lifetime: 'month',
      organizations: { permission: 'read', reach: 'picked', ids: ['acme'], repository_ids: [] },
      teams: { permission: 'write', reach: 'all', ids: [], repository_ids: [] },
      applications: { permission: 'write', reach: 'repositories', ids: [], repository_ids: ['grants'] },
    });
  });

  test('gives nothing of a kind left without access', () => {
    const { applications } = requestOf({
      ...choices,
      scopes: { ...choices.scopes, applications: { ...choices.scopes.applications, permission: null } },
    });

    expect(applications).toEqual({ permission: null, reach: 'repositories', ids: [], repository_ids: [] });
    expect(requestOf({ ...choices, scopes: { ...choices.scopes, organizations: noAccess } }).organizations).toEqual({
      permission: null,
      reach: 'picked',
      ids: [],
      repository_ids: [],
    });
  });
});

describe('summary', () => {
  test('leaves out the kinds a token gives nothing of', () => {
    expect(
      summary({
        organizations: { permission: 'write', reach: 'all', picked: [] },
        teams: none,
        applications: { permission: 'read', reach: 'picked', picked: ['Grant'] },
      }),
    ).toEqual([
      { kind: 'organizations', permission: 'write', reached: { of: 'all' } },
      { kind: 'applications', permission: 'read', reached: { of: 'picked', names: ['Grant'], more: 0 } },
    ]);
  });

  test('names the first few picked and counts the others', () => {
    const [teams] = summary({
      organizations: none,
      teams: { permission: 'read', reach: 'picked', picked: ['A', 'B', 'C', 'D', 'E'] },
      applications: none,
    });

    expect(teams?.reached).toEqual({ of: 'picked', names: ['A', 'B', 'C'], more: 2 });
  });

  test('tells repositories picked from resources picked', () => {
    const [organizations] = summary({
      organizations: { permission: 'write', reach: 'repositories', picked: ['Housing', 'Parking'] },
      teams: none,
      applications: none,
    });

    expect(organizations?.reached).toEqual({ of: 'repositories', names: ['Housing', 'Parking'], more: 0 });
  });
});

describe('withinLimits', () => {
  const picking: TokenChoices = {
    name: 'Export',
    lifetime: 'year',
    currentPassword: '',
    scopes: {
      organizations: { permission: 'read', reach: 'picked', ids: ['acme'], repositoryIds: [] },
      teams: { ...noAccess, reach: 'all' },
      applications: noAccess,
    },
  };
  const reachingAll = { ...picking.scopes, organizations: { ...picking.scopes.organizations, reach: 'all' as const } };

  test('leaves any lifetime to a token that only reaches what it picks', () => {
    expect(withinLimits(picking).lifetime).toBe('year');
    expect(allowsLifetime(picking.scopes, 'year')).toBe(true);
  });

  test('cuts a token that reaches all of a kind down to 30 days', () => {
    expect(withinLimits({ ...picking, scopes: reachingAll }).lifetime).toBe('month');
    expect(withinLimits({ ...picking, lifetime: 'week', scopes: reachingAll }).lifetime).toBe('week');
    expect(allowsLifetime(reachingAll, 'quarter')).toBe(false);
  });
});
