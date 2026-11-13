import type { ReactNode } from 'react';
import { Badge } from '@/components/ui/badge';

export interface LegalSection {
  id: string;
  title: string;
  content: ReactNode;
}

interface LegalArticleLabels {
  onThisPage: string;
  version: string;
  effective: string;
  language: string;
  notLegalAdvice: string;
}

interface LegalArticleProps {
  title: string;
  eyebrow: string;
  summary: string;
  version: string;
  effectiveDate: string;
  language: string;
  languageLabel: string;
  demoLabel: string;
  sections: LegalSection[];
  labels: LegalArticleLabels;
}

export function LegalArticle({
  title,
  eyebrow,
  summary,
  version,
  effectiveDate,
  language,
  languageLabel,
  demoLabel,
  sections,
  labels,
}: LegalArticleProps) {
  return (
    <div className="grid gap-10 lg:grid-cols-[220px_minmax(0,1fr)] lg:gap-14">
      <aside className="hidden lg:block">
        <div className="sticky top-8">
          <p className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
            {labels.onThisPage}
          </p>
          <nav aria-label={labels.onThisPage} className="mt-3 border-l border-border">
            {sections.map((section) => (
              <a
                key={section.id}
                href={`#${section.id}`}
                className="block border-l border-transparent py-1.5 pl-3 text-[12px] leading-snug text-muted-foreground transition-colors hover:border-primary hover:text-foreground"
              >
                {section.title}
              </a>
            ))}
          </nav>
          <div className="mt-6 border-t border-border pt-4 text-[11px] leading-relaxed text-muted-foreground">
            <p>
              {labels.version}: {version}
            </p>
            <p className="mt-1">
              {labels.effective}: {effectiveDate}
            </p>
          </div>
        </div>
      </aside>

      <article lang={language} className="min-w-0 max-w-3xl">
        <header>
          <p className="text-[11px] font-semibold uppercase tracking-[0.16em] text-primary">
            {eyebrow}
          </p>
          <h1 className="mt-2 text-3xl font-semibold tracking-tight sm:text-4xl">{title}</h1>
          <p className="mt-4 text-sm leading-7 text-muted-foreground">{summary}</p>
          <div className="mt-5 flex flex-wrap gap-2">
            <Badge variant="outline">
              {labels.version} {version}
            </Badge>
            <Badge variant="secondary">
              {labels.effective} {effectiveDate}
            </Badge>
            <Badge variant="muted">
              {labels.language} {languageLabel}
            </Badge>
            <Badge variant="warning">{demoLabel}</Badge>
          </div>
        </header>

        <div className="mt-10 space-y-10">
          {sections.map((section) => (
            <section key={section.id} id={section.id} className="scroll-mt-24">
              <h2 className="text-lg font-semibold tracking-tight text-foreground">
                {section.title}
              </h2>
              <div className="legal-copy mt-3">{section.content}</div>
            </section>
          ))}
        </div>

        <div className="mt-12 border-t border-border pt-5">
          <p className="text-[11px] leading-relaxed text-muted-foreground">{labels.notLegalAdvice}</p>
        </div>
      </article>
    </div>
  );
}
