import { Trans, useLingui } from '@lingui/react/macro';

import { localeNames, locales } from '../../i18n/locales';
import { Button } from '../Button';
import { Card } from '../Card';
import { Form } from '../Form';
import { Section } from '../Section';
import { Select } from '../Select';

const options = locales.map((id) => ({ id, name: localeNames[id] }));

/** The page is then loaded again, in the language that was chosen. */
export function ChooseLanguage() {
  const { t, i18n } = useLingui();

  return (
    <Section
      title={
        <Trans context="heading" comment="Heading above the form where users choose the language of the application">
          Language
        </Trans>
      }
    >
      <Card className="max-w-2xl">
        <Form action="/profile/locale" method="put" options={{ preserveScroll: true }} className="flex flex-col gap-4">
          {({ processing }) => (
            <>
              <Select
                label={t({
                  context: 'field',
                  comment: 'Label of the field for the language of the application',
                  message: 'Language',
                })}
                name="locale"
                options={options}
                defaultValue={i18n.locale}
                description={t`The language of the pages, and of the emails we send you.`}
              />
              <Button type="submit" isPending={processing} className="self-start">
                <Trans context="button" comment="Button that saves the language the user chose">
                  Change language
                </Trans>
              </Button>
            </>
          )}
        </Form>
      </Card>
    </Section>
  );
}
