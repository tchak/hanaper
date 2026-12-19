import type { MessageDescriptor } from '@lingui/core';
import { msg } from '@lingui/core/macro';
import { Trans, useLingui } from '@lingui/react/macro';
import { ArrowRight, CircleCheck, CircleMinus, CircleX, type LucideIcon } from 'lucide-react';
import { useId, useState } from 'react';
import { Button as AriaButton } from 'react-aria-components';

import { Button } from '../Button';
import { Dialog } from '../Dialog';
import { Form } from '../Form';
import { TextField } from '../TextField';

export type Decision = 'approved' | 'rejected' | 'dismissed';

interface Choice {
  decision: Decision;
  icon: LucideIcon;
  /** The colour of the icon. */
  tone: string;
  title: MessageDescriptor;
  description: MessageDescriptor;
  /** What the reason field says it is for. */
  reason: MessageDescriptor;
}

const choices: Choice[] = [
  {
    decision: 'approved',
    icon: CircleCheck,
    tone: 'text-success-soft-fg',
    title: msg({
      comment: 'Choice that approves an application under review, as for a job or a grant',
      message: 'Approve',
    }),
    description: msg`The application is accepted.`,
    reason: msg`Why the application is approved, if there is anything to say. The applicant will read it.`,
  },
  {
    decision: 'rejected',
    icon: CircleX,
    tone: 'text-danger-soft-fg',
    title: msg({ comment: 'Choice that rejects an application under review', message: 'Reject' }),
    description: msg`The application is refused.`,
    reason: msg`Why the application is rejected. The applicant will read it.`,
  },
  {
    decision: 'dismissed',
    icon: CircleMinus,
    tone: 'text-fg-muted',
    title: msg({
      comment: 'Choice that closes an application under review without approving or rejecting it',
      message: 'Dismiss',
    }),
    description: msg`The application is closed without being approved or rejected, such as one sent twice.`,
    reason: msg`Why the application is dismissed. The applicant will read it.`,
  },
];

const card =
  'flex w-full items-start gap-4 rounded-box border border-line bg-surface p-4 text-left outline-offset-2 outline-focus transition-colors data-focus-visible:outline-2 data-hovered:border-line-hover data-pressed:bg-subtle';

interface Props {
  /** Where the decision is sent. */
  action: string;
  /** The address of the applicant, who the application is named after. */
  email: string;
}

/**
 * Ends the review of an application, in two steps: what the decision is, then why. Going back to the first keeps the
 * reason, for a reviewer who changes their mind about the decision.
 */
export function DecisionDialog({ action, email }: Props) {
  const { t } = useLingui();
  const [decision, setDecision] = useState<Decision | null>(null);
  const [reason, setReason] = useState('');
  const chosen = choices.find((choice) => choice.decision === decision);
  const id = useId();

  function forget(isOpen: boolean) {
    if (isOpen) return;

    setDecision(null);
    setReason('');
  }

  const titles: Record<Decision, string> = {
    approved: t({
      comment: 'Title of the dialog that approves an application; {email} is the applicant',
      message: `Approve the application from ${email}`,
    }),
    rejected: t({
      comment: 'Title of the dialog that rejects an application; {email} is the applicant',
      message: `Reject the application from ${email}`,
    }),
    dismissed: t({
      comment: 'Title of the dialog that dismisses an application; {email} is the applicant',
      message: `Dismiss the application from ${email}`,
    }),
  };

  return (
    <Dialog
      trigger={
        <Button>
          <Trans comment="Button that opens the dialog where a reviewer approves, rejects or dismisses an application">
            Make a decision
          </Trans>
        </Button>
      }
      title={
        chosen
          ? titles[chosen.decision]
          : t({
              comment: 'Title of the dialog where a reviewer decides on an application; {email} is the applicant',
              message: `Decide on the application from ${email}`,
            })
      }
      onOpenChange={forget}
    >
      {(close) =>
        chosen ? (
          <Form action={action} method="post" onSuccess={close} className="flex flex-col gap-4">
            {({ processing }) => (
              <>
                <input type="hidden" name="decision" value={chosen.decision} />
                <TextField
                  name="reason"
                  label={t({
                    comment: 'Label of the field where a reviewer explains their decision',
                    message: 'Reason',
                  })}
                  description={t(chosen.reason)}
                  multiline
                  isRequired={chosen.decision !== 'approved'}
                  value={reason}
                  onChange={setReason}
                  autoFocus
                />
                <div className="flex justify-end gap-3">
                  <Button variant="secondary" onPress={() => setDecision(null)}>
                    <Trans comment="Button that goes back to the choice between approving, rejecting and dismissing an application">
                      Back
                    </Trans>
                  </Button>
                  <Button type="submit" isPending={processing}>
                    <Trans comment="Button that sends a reviewer's decision on an application">Confirm decision</Trans>
                  </Button>
                </div>
              </>
            )}
          </Form>
        ) : (
          <>
            <div className="flex flex-col gap-3">
              {choices.map(({ decision, icon: Icon, tone, title, description }) => (
                <AriaButton
                  key={decision}
                  className={card}
                  aria-labelledby={`${id}-${decision}`}
                  aria-describedby={`${id}-${decision}-description`}
                  onPress={() => setDecision(decision)}
                >
                  <Icon aria-hidden className={`mt-0.5 size-5 shrink-0 ${tone}`} />
                  <span className="flex flex-1 flex-col gap-1">
                    <span id={`${id}-${decision}`} className="font-heading">
                      {t(title)}
                    </span>
                    <span id={`${id}-${decision}-description`} className="text-sm text-fg-muted">
                      {t(description)}
                    </span>
                  </span>
                  <ArrowRight aria-hidden className="size-4 self-center text-fg-muted" />
                </AriaButton>
              ))}
            </div>
            <div className="flex justify-end">
              <Button variant="secondary" onPress={close}>
                <Trans comment="Button that closes the dialog of a decision on an application without making one">
                  Cancel
                </Trans>
              </Button>
            </div>
          </>
        )
      }
    </Dialog>
  );
}
