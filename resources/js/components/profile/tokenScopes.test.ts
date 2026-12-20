import { describe, expect, test } from 'vite-plus/test';

import { type GrantedScope, noAccess, requestOf, summary, type TokenChoices } from './tokenScopes';

const none: GrantedScope = { permission: null, all: false, picked: [] };

describe('requestOf', () => {
  const choices: TokenChoices = {
    name: '  Back office export ',
    lifetime: 'month',
    currentPassword: 'secret',
    scopes: {
      organizations: { permission: 'read', all: false, ids: ['acme'] },
      teams: { permission: 'write', all: true, ids: ['reviewers'] },
      applications: { permission: null, all: false, ids: ['draft'] },
    },
  };

  test('sends the ids picked only for a kind given in part', () => {
    expect(requestOf(choices)).toEqual({
      name: 'Back office export',
      current_password: 'secret',
      lifetime: 'month',
      organizations: { permission: 'read', all: false, ids: ['acme'] },
      teams: { permission: 'write', all: true, ids: [] },
      applications: { permission: null, all: false, ids: [] },
    });
  });

  test('gives nothing of a kind left without access', () => {
    const { organizations } = requestOf({ ...choices, scopes: { ...choices.scopes, organizations: noAccess } });

    expect(organizations).toEqual({ permission: null, all: false, ids: [] });
  });
});

describe('summary', () => {
  test('leaves out the kinds a token gives nothing of', () => {
    expect(
      summary({
        organizations: { permission: 'write', all: true, picked: [] },
        teams: none,
        applications: { permission: 'read', all: false, picked: ['Grant'] },
      }),
    ).toEqual([
      { kind: 'organizations', permission: 'write', reach: { all: true } },
      { kind: 'applications', permission: 'read', reach: { all: false, names: ['Grant'], more: 0 } },
    ]);
  });

  test('names the first few picked and counts the others', () => {
    const [teams] = summary({
      organizations: none,
      teams: { permission: 'read', all: false, picked: ['A', 'B', 'C', 'D', 'E'] },
      applications: none,
    });

    expect(teams?.reach).toEqual({ all: false, names: ['A', 'B', 'C'], more: 2 });
  });
});
