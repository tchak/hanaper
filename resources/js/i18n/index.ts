import { i18n } from '@lingui/core';

import { messages } from '../locales/en-GB/messages.po';
import { sourceLocale } from './locales';

// The only locale is bundled and active before the first render, in the browser and during SSR...
i18n.loadAndActivate({ locale: sourceLocale, messages });

export { i18n };
