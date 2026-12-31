import { Trans } from '@lingui/react/macro';

import { Breadcrumb, Breadcrumbs, ProfileBreadcrumb } from '../../components/Breadcrumbs';
import { type PendingSetup, TwoFactorSetup } from '../../components/profile/TwoFactorSetup';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  title: string;
  enabled_at: string | null;
  setup: PendingSetup | null;
  recovery_codes: string[] | null;
  must_keep: boolean;
  next: string | null;
  can_skip: boolean;
}

export default function TwoFactor({ title, enabled_at, setup, recovery_codes, must_keep, next, can_skip }: Props) {
  return (
    <AppLayout
      breadcrumbs={
        <Breadcrumbs>
          <ProfileBreadcrumb />
          <Breadcrumb href="/profile/security">
            <Trans comment="Breadcrumb leading to the page of the profile about the user's password, passkeys and sessions">
              Security
            </Trans>
          </Breadcrumb>
          <Breadcrumb>{title}</Breadcrumb>
        </Breadcrumbs>
      }
    >
      <h1 className="text-2xl font-heading">{title}</h1>

      <TwoFactorSetup
        enabledAt={enabled_at}
        setup={setup}
        recoveryCodes={recovery_codes}
        mustKeep={must_keep}
        next={next}
        canSkip={can_skip}
      />
    </AppLayout>
  );
}
