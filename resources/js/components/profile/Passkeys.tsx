import { Trans, useLingui } from '@lingui/react/macro';

import { AddPasskeyForm } from '../AddPasskeyForm';
import { Button } from '../Button';
import { Form } from '../Form';
import { List, ListItem } from '../List';
import { Section } from '../Section';
import { muted } from '../styles';
import { useDates } from '../../useDates';

export interface Passkey {
  id: string;
  /** What the user called it when they added it. */
  name: string;
  created_at: string;
  last_used_at: string | null;
}

interface Props {
  passkeys: Passkey[];
  /** Whether the user can add one, which takes a primary address that is confirmed. */
  canAdd: boolean;
}

/** The passkeys of the user, and the form that adds one. */
export function Passkeys({ passkeys, canAdd }: Props) {
  const { t } = useLingui();
  const days = useDates({ dateStyle: 'long' });

  return (
    <Section title={<Trans comment="Heading above the list of a user's passkeys">Passkeys</Trans>}>
      <p className={`${muted} max-w-prose`}>
        <Trans>
          A passkey signs you in without your password, using your device's screen lock or your password manager. It
          keeps working when you change your password.
        </Trans>
      </p>

      {passkeys.length > 0 && (
        <List>
          {passkeys.map((passkey) => {
            const { name } = passkey;
            const addedOn = days.format(new Date(passkey.created_at));
            const lastUsedOn = passkey.last_used_at && days.format(new Date(passkey.last_used_at));

            return (
              <ListItem key={passkey.id}>
                <span className="flex flex-col gap-0.5 text-sm">
                  <span className="font-medium break-all">{name}</span>
                  <span className={muted}>
                    {lastUsedOn ? (
                      <Trans comment="{addedOn} and {lastUsedOn} are dates, as in '11 December 2026'">
                        Added on {addedOn} · Last used on {lastUsedOn}
                      </Trans>
                    ) : (
                      <Trans comment="{addedOn} is a date, as in '11 December 2026'">
                        Added on {addedOn} · Never used
                      </Trans>
                    )}
                  </span>
                </span>

                <Form action={`/profile/passkeys/${passkey.id}`} method="delete" options={{ preserveScroll: true }}>
                  {({ processing }) => (
                    <Button
                      type="submit"
                      variant="secondary"
                      isPending={processing}
                      aria-label={t({
                        comment:
                          "Accessible name of the button that removes a passkey from the user's account; {name} is what the user called the passkey",
                        message: `Remove the passkey ${name}`,
                      })}
                    >
                      <Trans comment="Button next to a passkey; removes it from the user's account, so it no longer signs in">
                        Remove
                      </Trans>
                    </Button>
                  )}
                </Form>
              </ListItem>
            );
          })}
        </List>
      )}

      {canAdd ? (
        <AddPasskeyForm />
      ) : (
        <p className={muted}>
          <Trans>Confirm your primary email address before adding a passkey.</Trans>
        </p>
      )}
    </Section>
  );
}
