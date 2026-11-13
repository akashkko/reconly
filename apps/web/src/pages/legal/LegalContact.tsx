import { REPOSITORY_ISSUES_URL, SECURITY_POLICY_URL } from './constants';

export function LegalContact({ language = 'en' }: { language?: 'en' | 'ms' }) {
  if (language === 'ms') {
    return (
      <>
        <p>
          Untuk pertanyaan privasi, buka isu tidak sensitif di{' '}
          <a href={REPOSITORY_ISSUES_URL} target="_blank" rel="noreferrer">
            penjejak isu GitHub Reconly
          </a>{' '}
          dan minta saluran peribadi daripada penyelenggara. Jangan masukkan data peribadi, rekod
          kewangan atau maklumat sulit dalam isu awam.
        </p>
        <p>
          Untuk laporan keselamatan, ikuti{' '}
          <a href={SECURITY_POLICY_URL} target="_blank" rel="noreferrer">
            SECURITY.md
          </a>{' '}
          dan jangan buka isu awam untuk kerentanan yang disyaki.
        </p>
      </>
    );
  }

  return (
    <>
      <p>
        For privacy enquiries, open a non-sensitive issue in the{' '}
        <a href={REPOSITORY_ISSUES_URL} target="_blank" rel="noreferrer">
          Reconly GitHub issue tracker
        </a>{' '}
        and ask the maintainer for a private channel. Do not include personal data, financial
        records or confidential information in a public issue.
      </p>
      <p>
        For security reports, follow{' '}
        <a href={SECURITY_POLICY_URL} target="_blank" rel="noreferrer">
          SECURITY.md
        </a>{' '}
        and do not open a public issue for a suspected vulnerability.
      </p>
    </>
  );
}
