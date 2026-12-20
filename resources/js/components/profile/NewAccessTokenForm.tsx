import { useHttp } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';
import { useState } from 'react';
import { Form as AriaForm } from 'react-aria-components';

import { Button } from '../Button';
import { Card } from '../Card';
import { Checkbox, CheckboxGroup } from '../CheckboxGroup';
import { Link } from '../Link';
import { Radio, RadioGroup } from '../RadioGroup';
import { muted } from '../styles';
import { TextField } from '../TextField';
import {
  allowsLifetime,
  type Kind,
  type Lifetime,
  noAccess,
  type Permission,
  type Reach,
  reachesAll,
  requestOf,
  type TokenChoices,
  withinLimits,
} from './tokenScopes';

/** Something of the user's a token can be given access to. */
export interface Choice {
  id: string;
  /** What it is listed as. */
  label: string;
}

/** What the user can give a token access to of one kind: the resources themselves, or only some of their repositories. */
export interface KindChoices {
  picked: Choice[];
  repositories: Choice[];
}

interface Props {
  /** What the user can give access to, by kind. */
  choices: Record<Kind, KindChoices>;
}

const initialChoices: TokenChoices = {
  name: '',
  lifetime: 'month',
  currentPassword: '',
  scopes: { organizations: noAccess, teams: noAccess, applications: noAccess },
};

/**
 * Creates an access token, then shows it in place of the form: the server answers with it this once, and never again.
 */
export function NewAccessTokenForm({ choices }: Props) {
  const { t } = useLingui();
  const [state, setState] = useState(initialChoices);
  const [token, setToken] = useState<string | null>(null);
  const [hasFailed, setFailed] = useState(false);
  const http = useHttp<Record<string, never>, { token: string }>();
  const errors = http.errors as Record<string, string>;

  const scope = (kind: Kind) => state.scopes[kind];
  const setScope = (kind: Kind, change: Partial<TokenChoices['scopes'][Kind]>) =>
    setState((state) =>
      withinLimits({ ...state, scopes: { ...state.scopes, [kind]: { ...state.scopes[kind], ...change } } }),
    );

  async function submit() {
    setFailed(false);
    http.transform(() => requestOf(state));

    try {
      const answer = await http.post('/profile/tokens');

      if (answer?.token) setToken(answer.token);
    } catch {
      setFailed(true);
    } finally {
      setState((state) => ({ ...state, currentPassword: '' }));
    }
  }

  if (token) return <NewToken token={token} />;

  const kinds: {
    kind: Kind;
    legend: string;
    access: string;
    which: string;
    pick: string;
    all: string;
    onRepositories: string;
    pickRepositories: string;
    none: string;
  }[] = [
    {
      kind: 'organizations',
      legend: t({ comment: 'Heading of the part of the new token form about organisations', message: 'Organisations' }),
      access: t`Access to organisations`,
      which: t`Which organisations`,
      pick: t`Organisations it reaches`,
      all: t`All my organisations, including those I join later`,
      onRepositories: t`Only some of their repositories`,
      pickRepositories: t`Repositories it manages`,
      none: t`You don't belong to any organisation yet. The access you give here reaches the organisations you join later.`,
    },
    {
      kind: 'teams',
      legend: t({ comment: 'Heading of the part of the new token form about teams', message: 'Teams' }),
      access: t`Access to teams`,
      which: t`Which teams`,
      pick: t`Teams it reaches`,
      all: t`All my teams, including those I join later`,
      onRepositories: t`Only the repositories I pick to review`,
      pickRepositories: t`Repositories it reviews`,
      none: t`You don't belong to any team yet. The access you give here reaches the teams you join later.`,
    },
    {
      kind: 'applications',
      legend: t({ comment: 'Heading of the part of the new token form about applications', message: 'Applications' }),
      access: t`Access to applications`,
      which: t`Which applications`,
      pick: t`Applications it reaches`,
      all: t`All my applications, including those I start later`,
      onRepositories: t`Only my applications on the repositories I pick, including those I start later`,
      pickRepositories: t`Repositories it applies to`,
      none: t`You don't own any application yet. The access you give here reaches the applications you start later.`,
    },
  ];

  return (
    <Card className="max-w-2xl">
      <AriaForm
        validationErrors={errors}
        validationBehavior="aria"
        onSubmit={(event) => {
          event.preventDefault();
          if (!http.processing) void submit();
        }}
        className="flex flex-col gap-6"
      >
        <TextField
          name="name"
          label={t({
            comment: 'Label of the field where users name an access token, to tell it from their others',
            message: 'Token name',
          })}
          description={t`Something that tells you what uses it, like "Back office export".`}
          value={state.name}
          onChange={(name) => setState((state) => ({ ...state, name }))}
          maxLength={100}
          autoComplete="off"
          isRequired
        />

        {kinds.map(({ kind, legend, access, which, pick, all, onRepositories, pickRepositories, none }) => {
          // With nothing to pick yet, a token can only be given all of the kind: those that come later.
          const hasNone = choices[kind].picked.length === 0;

          return (
            <fieldset key={kind} className="flex flex-col gap-4 border-t border-line pt-4">
              <legend className="float-left mb-3 w-full font-heading">{legend}</legend>

              {hasNone && <p className={muted}>{none}</p>}

              <RadioGroup
                name={`${kind}.permission`}
                label={access}
                value={scope(kind).permission ?? 'none'}
                onChange={(value) =>
                  setScope(kind, {
                    permission: value === 'none' ? null : (value as Permission),
                    ...(hasNone && { reach: 'all' }),
                  })
                }
              >
                <Radio value="none">
                  <Trans comment="What a new access token may do with organisations, teams or applications">
                    No access
                  </Trans>
                </Radio>
                <Radio value="read">
                  <Trans comment="What a new access token may do with organisations, teams or applications">Read</Trans>
                </Radio>
                <Radio value="write">
                  <Trans comment="What a new access token may do with organisations, teams or applications">
                    Read and write
                  </Trans>
                </Radio>
              </RadioGroup>

              {scope(kind).permission !== null && !hasNone && (
                <RadioGroup
                  label={which}
                  value={scope(kind).reach}
                  onChange={(reach) => setScope(kind, { reach: reach as Reach })}
                >
                  <Radio value="all">{all}</Radio>
                  <Radio value="picked">
                    <Trans comment="Gives a new access token only the organisations, teams or applications picked below">
                      Only those I pick
                    </Trans>
                  </Radio>
                  {choices[kind].repositories.length > 0 && <Radio value="repositories">{onRepositories}</Radio>}
                </RadioGroup>
              )}

              {scope(kind).permission !== null && scope(kind).reach === 'picked' && (
                <CheckboxGroup
                  name={`${kind}.ids`}
                  label={pick}
                  value={scope(kind).ids}
                  onChange={(ids) => setScope(kind, { ids })}
                >
                  {choices[kind].picked.map(({ id, label }) => (
                    <Checkbox key={id} value={id}>
                      {label}
                    </Checkbox>
                  ))}
                </CheckboxGroup>
              )}

              {scope(kind).permission !== null && scope(kind).reach === 'repositories' && (
                <CheckboxGroup
                  name={`${kind}.repository_ids`}
                  label={pickRepositories}
                  value={scope(kind).repositoryIds}
                  onChange={(repositoryIds) => setScope(kind, { repositoryIds })}
                >
                  {choices[kind].repositories.map(({ id, label }) => (
                    <Checkbox key={id} value={id}>
                      {label}
                    </Checkbox>
                  ))}
                </CheckboxGroup>
              )}
            </fieldset>
          );
        })}

        <div className="border-t border-line pt-4">
          <RadioGroup
            name="lifetime"
            label={t({ comment: 'Label of the choice of how long a new access token works', message: 'Expires after' })}
            description={
              reachesAll(state.scopes)
                ? t`A token that reaches all of your organisations, teams or applications lasts 30 days at most.`
                : undefined
            }
            value={state.lifetime}
            onChange={(lifetime) => setState((state) => ({ ...state, lifetime: lifetime as Lifetime }))}
          >
            <Radio value="week">
              <Trans comment="How long a new access token works">7 days</Trans>
            </Radio>
            <Radio value="month">
              <Trans comment="How long a new access token works">30 days</Trans>
            </Radio>
            <Radio value="quarter" isDisabled={!allowsLifetime(state.scopes, 'quarter')}>
              <Trans comment="How long a new access token works">90 days</Trans>
            </Radio>
            <Radio value="year" isDisabled={!allowsLifetime(state.scopes, 'year')}>
              <Trans comment="How long a new access token works">1 year</Trans>
            </Radio>
          </RadioGroup>
        </div>

        <TextField
          name="current_password"
          label={t({
            comment: 'Label of the field for the password the user has now, on the form that creates an access token',
            message: 'Current password',
          })}
          description={t`A token acts as you, so we check it is you creating it.`}
          value={state.currentPassword}
          onChange={(currentPassword) => setState((state) => ({ ...state, currentPassword }))}
          type="password"
          autoComplete="current-password"
          isRequired
        />

        {hasFailed && (
          <p role="alert" className="text-sm text-error">
            <Trans>The token couldn't be created. Try again.</Trans>
          </p>
        )}

        <div className="flex items-center gap-3">
          <Button type="submit" isPending={http.processing}>
            <Trans comment="Button that creates an access token">Create token</Trans>
          </Button>
          <Link href="/profile/tokens" variant="secondary">
            <Trans comment="Link that leaves the new access token form without creating one">Cancel</Trans>
          </Link>
        </div>
      </AriaForm>
    </Card>
  );
}

/** The token just created, to be copied before it is gone. */
function NewToken({ token }: { token: string }) {
  const [isCopied, setCopied] = useState(false);

  async function copy() {
    await navigator.clipboard.writeText(token);
    setCopied(true);
  }

  return (
    <Card className="flex max-w-2xl flex-col gap-4">
      <p className="text-sm text-fg">
        <Trans>Copy your token now: you won't be able to see it again.</Trans>
      </p>
      <div className="flex items-center gap-3">
        <code className="min-w-0 flex-1 rounded-field border border-line bg-subtle px-3 py-2 font-mono text-sm break-all">
          {token}
        </code>
        <Button variant="secondary" onPress={() => void copy()}>
          {isCopied ? (
            <Trans comment="Button that copied the new access token, once it has">Copied</Trans>
          ) : (
            <Trans comment="Button that copies the new access token">Copy</Trans>
          )}
        </Button>
      </div>
      <Link href="/profile/tokens" variant="primary" className="self-start">
        <Trans comment="Link back to the list of access tokens, once a new one has been copied">Done</Trans>
      </Link>
    </Card>
  );
}
