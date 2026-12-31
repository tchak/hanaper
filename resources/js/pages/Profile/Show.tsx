import { ChooseLanguage } from '../../components/profile/ChooseLanguage';
import { type Email, EmailAddresses } from '../../components/profile/EmailAddresses';
import { ProfileLayout } from '../../layouts/ProfileLayout';

interface Props {
  /** The user's addresses: the primary one first, then the others in the order they were added. */
  emails: Email[];
}

export default function Show({ emails }: Props) {
  return (
    <ProfileLayout current="account">
      <ChooseLanguage />

      <EmailAddresses emails={emails} />
    </ProfileLayout>
  );
}
