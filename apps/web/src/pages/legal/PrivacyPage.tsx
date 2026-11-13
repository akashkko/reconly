import { LegalArticle } from '@/components/legal/LegalArticle';
import { useLanguage } from '@/lib/i18n';
import { usePageMetadata } from '@/lib/pageMetadata';
import {
  ENGLISH_LABELS,
  LEGAL_EFFECTIVE_DATE,
  LEGAL_VERSION,
  MALAY_LABELS,
} from './constants';
import { privacySections } from './privacyContent';

export function PrivacyPage() {
  const { language } = useLanguage();
  const isMalay = language === 'ms';
  const title = isMalay ? 'Notis Privasi' : 'Privacy Notice';
  const summary = isMalay
    ? 'Bagaimana demo portfolio Reconly mengendalikan maklumat laman web, aplikasi dan muat naik.'
    : 'How the Reconly portfolio demo handles website, application and uploaded information.';

  usePageMetadata(
    `${title} | Reconly`,
    isMalay
      ? 'Notis privasi untuk demo portfolio Reconly, termasuk data yang dikumpul, storan, pihak ketiga, pemprosesan rentas sempadan dan hak PDPA.'
      : 'Privacy notice for the Reconly portfolio demo, covering collected data, storage, third parties, cross-border processing and PDPA rights.',
  );

  return (
    <LegalArticle
      title={title}
      eyebrow={isMalay ? 'Perundangan & Kepercayaan' : 'Legal & Trust'}
      summary={summary}
      version={LEGAL_VERSION}
      effectiveDate={LEGAL_EFFECTIVE_DATE}
      language={isMalay ? 'ms' : 'en'}
      languageLabel={isMalay ? 'Bahasa Malaysia' : 'English'}
      demoLabel={isMalay ? 'Demo portfolio' : 'Portfolio demo'}
      labels={isMalay ? MALAY_LABELS : ENGLISH_LABELS}
      sections={privacySections(language)}
    />
  );
}
