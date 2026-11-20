import { useEffect, useState } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import {
  ArrowRight,
  Check,
  FileSpreadsheet,
  Loader2,
  Save,
  Trash2,
  UploadCloud,
} from 'lucide-react';
import { FileMappingCard } from '@/components/FileMappingCard';
import { PdfImportCard } from '@/components/PdfImportCard';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { Skeleton } from '@/components/ui/skeleton';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table';
import { useCsvImport } from '@/hooks/useCsvImport';
import {
  createImportTemplate,
  deleteImportTemplate,
  listImportTemplates,
  listImports,
} from '@/lib/api';
import { useAppAuth } from '@/lib/auth/context';
import { hasPermission } from '@/lib/auth/roles';
import { buildColumnMapping } from '@/lib/csv';
import { formatDateTime } from '@/lib/format';
import { useLanguage } from '@/lib/i18n';
import { cn } from '@/lib/utils';
import type { ImportHistoryItem, ImportKind, ImportTemplate } from '@/types';

const TABS = [
  { value: 'history', label: 'Import history' },
  { value: 'templates', label: 'Templates' },
  { value: 'upload', label: 'Upload' },
] as const;

type Tab = (typeof TABS)[number]['value'];

function HistoryTable({ items }: { items: ImportHistoryItem[] }) {
  const { t } = useLanguage();
  return (
    <div className="overflow-hidden rounded-lg border border-border bg-card">
      <Table className="min-w-[760px]">
        <TableHeader>
          <TableRow className="hover:bg-transparent">
            <TableHead className="pl-5">{t('File')}</TableHead>
            <TableHead>{t('Kind')}</TableHead>
            <TableHead>{t('Rows')}</TableHead>
            <TableHead>{t('Status')}</TableHead>
            <TableHead>{t('Imported')}</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {items.map((item) => (
            <TableRow key={item.id}>
              <TableCell className="pl-5">
                <div className="flex items-center gap-2">
                  <FileSpreadsheet aria-hidden="true" className="h-4 w-4 text-muted-foreground" />
                  <span className="text-[12px] font-medium">{item.original_filename}</span>
                  <Badge variant="secondary">{item.source_format === 'pdf' ? t('PDF') : t('CSV')}</Badge>
                </div>
                <p className="mt-1 font-mono text-[10px] text-muted-foreground">{item.id.slice(0, 8)}</p>
              </TableCell>
              <TableCell>
                <Badge variant="secondary" className="capitalize">
                  {t(item.kind)}
                </Badge>
              </TableCell>
              <TableCell>
                <p className="font-mono text-[12px] tabular-nums">{item.row_count}</p>
                {item.failed_rows > 0 ? (
                  <p className="mt-0.5 text-[10px] text-destructive">{t('{count} failed', { count: item.failed_rows })}</p>
                ) : null}
              </TableCell>
              <TableCell>
                <Badge variant={item.status === 'completed' ? 'success' : 'destructive'}>
                  {t(item.status)}
                </Badge>
              </TableCell>
              <TableCell className="text-[12px] text-muted-foreground">
                {formatDateTime(item.created_at)}
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </div>
  );
}

function TemplateList({
  templates,
  onDelete,
}: {
  templates: ImportTemplate[];
  onDelete: (template: ImportTemplate) => void;
}) {
  const { t } = useLanguage();
  if (templates.length === 0) {
    return (
      <div className="rounded-lg border border-dashed border-border bg-card px-5 py-10 text-center">
        <Save aria-hidden="true" className="mx-auto h-5 w-5 text-muted-foreground" />
        <p className="mt-3 text-[13px] font-medium">{t('No templates yet')}</p>
        <p className="mx-auto mt-1 max-w-md text-[12px] leading-relaxed text-muted-foreground">
          {t('Open the Upload tab, choose a CSV and save its column mapping. Templates are reusable for future imports of the same kind.')}
        </p>
      </div>
    );
  }

  return (
    <div className="grid gap-3 sm:grid-cols-2">
      {templates.map((template) => (
        <div key={template.id} className="rounded-lg border border-border bg-card p-4">
          <div className="flex items-start justify-between gap-3">
            <div className="min-w-0">
              <p className="truncate text-[13px] font-medium">{template.name}</p>
              <p className="mt-1 text-[11px] capitalize text-muted-foreground">
                {template.kind} import · {Object.values(template.column_mapping).filter(Boolean).length}{' '}
                mapped columns
              </p>
            </div>
            <Badge variant="secondary" className="capitalize">
              {template.kind}
            </Badge>
          </div>
          {template.date_format ? (
            <p className="mt-3 font-mono text-[10px] text-muted-foreground">
              Date format: {template.date_format}
            </p>
          ) : null}
          <div className="mt-3 flex justify-end border-t border-border pt-3">
            <Button
              variant="ghost"
              size="sm"
              className="text-destructive hover:bg-destructive/10 hover:text-destructive"
              onClick={() => onDelete(template)}
            >
              <Trash2 aria-hidden="true" className="h-3.5 w-3.5" />
              {t('Delete')}
            </Button>
          </div>
        </div>
      ))}
    </div>
  );
}

function ImportUploader({
  kind,
  templates,
  onTemplatesChanged,
}: {
  kind: ImportKind;
  templates: ImportTemplate[];
  onTemplatesChanged: () => void;
}) {
  const { t } = useLanguage();
  const importer = useCsvImport(kind);
  const [templateName, setTemplateName] = useState('');
  const [templateBusy, setTemplateBusy] = useState(false);
  const [templateError, setTemplateError] = useState('');
  const [templateSaved, setTemplateSaved] = useState(false);
  const relevantTemplates = templates.filter((template) => template.kind === kind);
  const uploadedBatchId = importer.upload.batch?.id;

  useEffect(() => {
    if (uploadedBatchId) {
      onTemplatesChanged();
    }
  }, [uploadedBatchId]);

  const saveTemplate = async () => {
    if (!templateName.trim()) {
      setTemplateError('Give the template a name first.');
      return;
    }
    setTemplateBusy(true);
    setTemplateError('');
    setTemplateSaved(false);
    try {
      await createImportTemplate({
        name: templateName.trim(),
        kind,
        column_mapping: buildColumnMapping(importer.mapping),
        date_format: importer.dateFormat || null,
      });
      setTemplateName('');
      setTemplateSaved(true);
      onTemplatesChanged();
    } catch (reason) {
      setTemplateError(reason instanceof Error ? reason.message : t('The template could not be saved.'));
    } finally {
      setTemplateBusy(false);
    }
  };

  return (
    <div className="grid gap-5 xl:grid-cols-[minmax(0,1fr)_320px]">
      <div className="space-y-4">
        <FileMappingCard
          kind={kind}
          title={kind === 'invoice' ? t('Supplier invoices') : t('Payments')}
          description={
            kind === 'invoice'
              ? t('Required: invoice number, supplier, invoice date, amount and currency.')
              : t('Required: supplier, payment date, amount and currency. Invoice reference improves matching.')
          }
          file={importer.file}
          headers={importer.headers}
          mapping={importer.mapping}
          dateFormat={importer.dateFormat}
          parseError={importer.parseError}
          reading={importer.reading}
          upload={importer.upload}
          onFileSelected={(file) => {
            void importer.selectFile(file);
          }}
          onMappingChange={importer.changeMapping}
          onDateFormatChange={importer.setDateFormat}
          onUpload={() => {
            void importer.uploadImport();
          }}
          onForceUpload={() => {
            void importer.uploadImport(true);
          }}
        />

      </div>

      <div className="space-y-4">
        <Card>
          <CardHeader>
            <CardTitle>{t('Use a template')}</CardTitle>
            <CardDescription>{t('Apply a saved mapping to this upload.')}</CardDescription>
          </CardHeader>
          <CardContent>
            {relevantTemplates.length === 0 ? (
              <p className="text-[12px] text-muted-foreground">
                {t('No {kind} templates saved yet.', { kind: t(kind) })}
              </p>
            ) : (
              <Select
                aria-label={t('Apply import template')}
                value=""
                onChange={(event) => {
                  const template = relevantTemplates.find((entry) => entry.id === event.target.value);
                  if (template) {
                    importer.applyTemplateMapping(template.column_mapping, template.date_format);
                  }
                  event.target.value = '';
                }}
              >
                <option value="">Choose a template…</option>
                {relevantTemplates.map((template) => (
                  <option key={template.id} value={template.id}>
                    {template.name}
                  </option>
                ))}
              </Select>
            )}
            <p className="mt-2 text-[10px] leading-relaxed text-muted-foreground">
              {t('Templates only apply columns that exist in the selected file header row.')}
            </p>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>{t('Save this mapping')}</CardTitle>
            <CardDescription>
              {t('Reuse the current column mapping on the next {kind} file.', { kind: t(kind) })}
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3">
            <div className="space-y-1.5">
              <Label htmlFor={`${kind}-template-name`} className="text-[11px] text-muted-foreground">
                {t('Template name')}
              </Label>
              <Input
                id={`${kind}-template-name`}
                value={templateName}
                onChange={(event) => setTemplateName(event.target.value)}
                placeholder={kind === 'invoice' ? t('Monthly supplier invoices') : t('Monthly payments')}
                maxLength={100}
              />
            </div>
            {templateError ? <p className="text-[11px] text-destructive">{templateError}</p> : null}
            {templateSaved ? (
              <p className="inline-flex items-center gap-1 text-[11px] text-success">
                <Check aria-hidden="true" className="h-3.5 w-3.5" />
                {t('Template saved.')}
              </p>
            ) : null}
            <Button
              size="sm"
              variant="outline"
              className="w-full"
              onClick={() => void saveTemplate()}
              disabled={templateBusy || importer.headers.length === 0 || !templateName.trim()}
            >
              {templateBusy ? (
                <Loader2 aria-hidden="true" className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Save aria-hidden="true" className="h-3.5 w-3.5" />
              )}
              {t('Save mapping as template')}
            </Button>
          </CardContent>
        </Card>

        <div className="rounded-lg border border-border bg-secondary/30 p-4 text-[11px] leading-relaxed text-muted-foreground">
          {t('After both files are uploaded, go to')}{' '}
          <Link to="/reconciliations/new" className="font-medium text-primary hover:underline">
            {t('New reconciliation')}
          </Link>{' '}
          {t('to run the match. Import history keeps the original filename, row counts and status.')}
        </div>
      </div>
    </div>
  );
}

export function ImportsPage() {
  const { t } = useLanguage();
  const auth = useAppAuth();
  const canImport = hasPermission(auth.me?.organization?.permissions ?? [], 'imports.create');
  const visibleTabs = canImport ? TABS : TABS.filter((tab) => tab.value === 'history');
  const [searchParams, setSearchParams] = useSearchParams();
  const requestedTab = (searchParams.get('tab') as Tab) || 'history';
  const activeTab = visibleTabs.some((tab) => tab.value === requestedTab)
    ? requestedTab
    : 'history';
  const [history, setHistory] = useState<ImportHistoryItem[]>([]);
  const [templates, setTemplates] = useState<ImportTemplate[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [kind, setKind] = useState<ImportKind>('invoice');
  const [source, setSource] = useState<'csv' | 'pdf'>('csv');
  const [refreshKey, setRefreshKey] = useState(0);

  useEffect(() => {
    let active = true;
    setLoading(true);
    setError('');
    Promise.all([listImports({ page_size: 50 }), listImportTemplates()])
      .then(([historyResponse, templateResponse]) => {
        if (active) {
          setHistory(historyResponse.items);
          setTemplates(templateResponse);
        }
      })
      .catch((reason: unknown) => {
        if (active) {
          setError(reason instanceof Error ? reason.message : t('Imports could not be loaded.'));
        }
      })
      .finally(() => {
        if (active) {
          setLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, [refreshKey]);

  const setTab = (tab: Tab) => {
    const next = new URLSearchParams(searchParams);
    if (tab === 'history') next.delete('tab');
    else next.set('tab', tab);
    setSearchParams(next);
  };

  const refreshTemplates = () => setRefreshKey((value) => value + 1);

  const handleDelete = async (template: ImportTemplate) => {
    if (!window.confirm(`Delete template “${template.name}”?`)) {
      return;
    }
    try {
      await deleteImportTemplate(template.id);
      setTemplates((current) => current.filter((entry) => entry.id !== template.id));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('The template could not be deleted.'));
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h1 className="text-[26px] font-semibold leading-tight tracking-tight">{t('Imports')}</h1>
          <p className="mt-1.5 max-w-2xl text-[13px] leading-relaxed text-muted-foreground">
            {t('Upload invoice and payment CSVs or PDFs, reuse column mappings and inspect every import before it feeds a reconciliation.')}
          </p>
        </div>
        <Link to="/reconciliations/new" className={buttonVariants()}>
          <ArrowRight aria-hidden="true" className="h-3.5 w-3.5" />
          {t('New reconciliation')}
        </Link>
      </div>

      <div className="flex gap-1 rounded-lg border border-border bg-card p-1">
        {visibleTabs.map((tab) => (
          <button
            key={tab.value}
            type="button"
            onClick={() => setTab(tab.value)}
            className={cn(
              'rounded-md px-3 py-1.5 text-[12px] font-medium transition-colors',
              activeTab === tab.value
                ? 'bg-primary text-primary-foreground'
                : 'text-muted-foreground hover:bg-secondary hover:text-foreground',
            )}
          >
            {t(tab.label)}
          </button>
        ))}
      </div>

      {error ? (
        <Alert variant="destructive">
          <AlertTitle>{t('Could not load imports')}</AlertTitle>
          <AlertDescription>
            <p>{error}</p>
            <Button variant="outline" size="sm" className="mt-3" onClick={refreshTemplates}>
              {t('Try again')}
            </Button>
          </AlertDescription>
        </Alert>
      ) : null}

      {activeTab === 'history' ? (
        loading ? (
          <Skeleton className="h-64 w-full" />
        ) : history.length === 0 ? (
          <div className="rounded-lg border border-dashed border-border bg-card px-5 py-12 text-center">
            <UploadCloud aria-hidden="true" className="mx-auto h-5 w-5 text-muted-foreground" />
            <p className="mt-3 text-[13px] font-medium">{t('No imports yet')}</p>
            <p className="mt-1 text-[12px] text-muted-foreground">
              {t('Upload a CSV or PDF from the Upload tab to start building import history.')}
            </p>
            {canImport ? (
              <Button variant="outline" size="sm" className="mt-4" onClick={() => setTab('upload')}>
                {t('Upload a file')}
              </Button>
            ) : null}
          </div>
        ) : (
          <HistoryTable items={history} />
        )
      ) : null}

      {activeTab === 'templates' ? (
        <TemplateList templates={templates} onDelete={(template) => void handleDelete(template)} />
      ) : null}

      {activeTab === 'upload' ? (
        <div className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              <span className="text-[11px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
                {t('Import type')}
              </span>
              <div className="flex gap-1 rounded-md border border-border bg-card p-1">
                {(['invoice', 'payment'] as const).map((entry) => (
                  <button
                    key={entry}
                    type="button"
                    onClick={() => setKind(entry)}
                    className={cn(
                      'rounded px-3 py-1 text-[12px] font-medium capitalize transition-colors',
                      kind === entry
                        ? 'bg-secondary text-foreground'
                        : 'text-muted-foreground hover:text-foreground',
                    )}
                  >
                    {entry === 'invoice' ? t('Invoices') : t('Payments')}
                  </button>
                ))}
              </div>
            </div>
            <div className="flex items-center gap-2">
              <span className="text-[11px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
                {t('Source')}
              </span>
              <div className="flex gap-1 rounded-md border border-border bg-card p-1">
                {(['csv', 'pdf'] as const).map((entry) => (
                  <button
                    key={entry}
                    type="button"
                    onClick={() => setSource(entry)}
                    className={cn(
                      'rounded px-3 py-1 text-[12px] font-medium uppercase transition-colors',
                      source === entry
                        ? 'bg-secondary text-foreground'
                        : 'text-muted-foreground hover:text-foreground',
                    )}
                  >
                    {entry.toUpperCase()}
                  </button>
                ))}
              </div>
            </div>
          </div>
          {source === 'csv' ? (
            <ImportUploader
              key={`csv-${kind}`}
              kind={kind}
              templates={templates}
              onTemplatesChanged={refreshTemplates}
            />
          ) : (
            <PdfImportCard key={`pdf-${kind}`} kind={kind} />
          )}
        </div>
      ) : null}
    </div>
  );
}
