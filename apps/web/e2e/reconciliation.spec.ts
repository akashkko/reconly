import { expect, test } from '@playwright/test';
import { readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';

const invoiceFile = path.resolve(process.cwd(), '../../sample-data/invoices.csv');
const paymentFile = path.resolve(process.cwd(), '../../sample-data/payments.csv');

test('complete reconciliation, search, exceptions, imports, reports and comparison workflow', async ({
  page,
}, testInfo) => {
  const invoiceCopy = testInfo.outputPath('invoices-e2e.csv');
  const paymentCopy = testInfo.outputPath('payments-e2e.csv');
  await writeFile(invoiceCopy, `${await readFile(invoiceFile, 'utf8')}\n`);
  await writeFile(paymentCopy, `${await readFile(paymentFile, 'utf8')}\n`);

  await page.goto('/');
  await expect(
    page.getByRole('heading', { name: /Good (morning|afternoon|evening)/ }),
  ).toBeVisible();
  await expect(page.getByRole('link', { name: 'Home' })).toBeVisible();

  await page.getByRole('link', { name: 'New reconciliation' }).first().click();
  await expect(page.getByRole('heading', { name: 'New reconciliation' })).toBeVisible();

  const fileInputs = page.locator('input[type=file]');
  await fileInputs.nth(0).setInputFiles(invoiceCopy);
  await fileInputs.nth(1).setInputFiles(paymentCopy);

  await expect(page.getByText('5 of 5 required mapped')).toBeVisible();
  await expect(page.getByText('4 of 4 required mapped')).toBeVisible();
  await expect(page.getByLabel(/Invoice number/)).toHaveValue('invoice_number');
  await expect(page.getByLabel(/Supplier name/).first()).toHaveValue('supplier_name');
  await expect(page.getByLabel(/Invoice reference/)).toHaveValue('invoice_reference');

  const rowsImported = page.getByText('13 rows imported');
  const forceImport = page.getByRole('button', { name: 'Import anyway' });
  await page.getByRole('button', { name: 'Upload invoice CSV' }).click();
  await expect(forceImport.or(rowsImported).first()).toBeVisible();
  if ((await forceImport.count()) > 0) {
    await forceImport.click();
  }
  await expect(rowsImported).toHaveCount(1);
  await page.getByRole('button', { name: 'Upload payment CSV' }).click();
  await expect
    .poll(async () => (await forceImport.count()) > 0 || (await rowsImported.count()) === 2)
    .toBe(true);
  if ((await forceImport.count()) > 0) {
    await forceImport.click();
  }
  await expect(rowsImported).toHaveCount(2);
  await expect(page.getByText('Both imports are ready.')).toBeVisible();

  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByRole('heading', { name: 'Run settings' })).toBeVisible();
  await page.getByRole('button', { name: 'Run reconciliation' }).click();

  await expect(page).toHaveURL(/\/reconciliations\/[0-9a-f-]+/);
  await expect(page.getByRole('heading', { name: 'Reconciliation' })).toBeVisible();

  const summary = page.getByRole('region', { name: 'Reconciliation summary' });
  await expect(summary.getByText('8,490.50')).toBeVisible();

  await summary.getByRole('button', { name: /change display currency/i }).click();
  await page.getByRole('option', { name: /USD/ }).click();
  await expect(summary.getByText('1,250.00')).toBeVisible();
  await expect(summary.getByText('8,490.50')).toHaveCount(0);

  await page.getByLabel('Filter by status').selectOption('amount_discrepancy');
  await expect(page.getByText('INV-1002')).toBeVisible();
  await page.getByRole('button', { name: 'Show explanation for INV-1002' }).click();
  await expect(page.getByText('Variance 25.00')).toBeVisible();
  await expect(page.getByText(/Amount variance of 25.00/)).toBeVisible();

  const downloadPromise = page.waitForEvent('download');
  await page.getByRole('link', { name: 'Export CSV' }).click();
  const download = await downloadPromise;
  expect(download.suggestedFilename()).toMatch(/^reconciliation-[0-9a-f-]+\.csv$/);
  const exportPath = testInfo.outputPath('reconciliation-export.csv');
  await download.saveAs(exportPath);
  const exported = await readFile(exportPath, 'utf8');
  expect(exported.split('\n')[0]).toBe(
    'status,review_required,invoice_number,supplier_name,invoice_date,invoice_amount,invoice_currency,payment_reference,payment_date,payment_amount,payment_currency,variance,explanation,criteria',
  );
  expect(exported).toContain('amount_discrepancy');
  expect(exported).toContain('missing_payment');

  const runId = page.url().match(/\/reconciliations\/([0-9a-f-]+)/)?.[1];
  expect(runId).toBeTruthy();

  await page.goto(`/reports?run=${runId}`);
  await expect(page.getByRole('heading', { name: 'Reports' })).toBeVisible();
  const reportDownloadPromise = page.waitForEvent('download');
  await page.getByRole('link', { name: 'Download CSV' }).click();
  const reportDownload = await reportDownloadPromise;
  const reportPath = testInfo.outputPath('report.csv');
  await reportDownload.saveAs(reportPath);
  const reportCsv = await readFile(reportPath, 'utf8');
  expect(reportCsv).toContain('matched_amount');
  expect(reportCsv).toContain('MYR');

  await page.goto('/imports?tab=upload');
  await expect(page.getByRole('heading', { name: 'Imports' })).toBeVisible();
  await page.locator('input[type=file]').setInputFiles(invoiceCopy);
  await expect(page.getByText('5 of 5 required mapped')).toBeVisible();
  await page.getByRole('button', { name: 'Upload invoice CSV' }).click();
  await expect(page.getByText(/already been imported/i)).toBeVisible();
  await page.getByRole('button', { name: 'Import anyway' }).click();
  await expect(page.getByText('13 rows imported')).toBeVisible();
  const templateName = `E2E invoice ${Date.now()}`;
  await page.getByLabel('Template name').fill(templateName);
  await page.getByRole('button', { name: 'Save mapping as template' }).click();
  await expect(page.getByText('Template saved.')).toBeVisible();

  await page.goto('/exceptions');
  await expect(page.getByRole('heading', { name: 'Exception inbox' })).toBeVisible();
  const firstException = page.getByRole('link', { name: /^EXC-/ }).first();
  const exceptionRef = (await firstException.textContent())?.trim() ?? '';
  await firstException.click();
  await expect(page.getByRole('heading', { name: exceptionRef })).toBeVisible();
  await page.getByLabel('New note').fill('E2E investigation note');
  await page.getByRole('button', { name: 'Add note' }).click();
  await expect(page.getByText('E2E investigation note')).toBeVisible();
  await page.getByRole('button', { name: 'Under investigation', exact: true }).click();
  await page.getByRole('button', { name: 'Update status' }).click();
  await expect(page.getByText('Investigating', { exact: true }).first()).toBeVisible();

  await page.goto('/reconciliations');
  await expect(page.getByRole('heading', { name: 'Reconciliation history' })).toBeVisible();
  const compareBoxes = page.getByRole('checkbox', { name: /Select run .* for comparison/ });
  await compareBoxes.nth(0).check();
  await compareBoxes.nth(1).check();
  await page.getByRole('button', { name: 'Compare runs' }).click();
  await expect(page.getByRole('heading', { name: 'Compare runs' })).toBeVisible();
  await expect(page.getByText('What changed')).toBeVisible();

  await page.goto('/');
  await expect(
    page.getByRole('heading', { name: /Good (morning|afternoon|evening)/ }),
  ).toBeVisible();
  const matchedCard = page.getByRole('region', { name: 'Matched value' });
  await expect(matchedCard).toContainText('MYR');
  await expect(matchedCard).toContainText('RM');

  await page.getByRole('button', { name: /change display currency/i }).click();
  await page.getByRole('option', { name: /USD/ }).click();
  await expect(matchedCard).toContainText('US$');
  await expect(matchedCard).not.toContainText('RM ');

  await page.getByRole('button', { name: /change display currency/i }).click();
  await page.getByRole('option', { name: /MYR/ }).click();
  await page.getByRole('button', { name: /Open Amount discrepancy findings/i }).first().click();
  await expect(page).toHaveURL(/\/findings\?/);
  await expect(page.getByRole('heading', { name: 'Amount discrepancy' })).toBeVisible();
  await expect(page.getByText('INV-1002').first()).toBeVisible();

  await page.goto('/');
  await expect(
    page.getByRole('heading', { name: /Good (morning|afternoon|evening)/ }),
  ).toBeVisible();
  await expect(page.getByRole('link', { name: 'New run' })).toHaveCount(0);
  const homeCta = page.getByRole('main').getByRole('link', { name: 'New reconciliation' });
  await expect(homeCta.locator('svg.lucide-plus')).toBeVisible();
  const lightCtaColors = await homeCta.evaluate((element) => ({
    background: getComputedStyle(element).backgroundColor,
    color: getComputedStyle(element).color,
  }));

  await page.getByRole('switch', { name: 'Switch language to Bahasa Melayu' }).click();
  await expect(page.getByRole('link', { name: 'Utama' })).toBeVisible();
  await expect(page.getByRole('switch', { name: 'Tukar bahasa kepada Bahasa Inggeris' })).toBeVisible();
  await page.getByRole('switch', { name: 'Tukar bahasa kepada Bahasa Inggeris' }).click();
  await expect(page.getByRole('link', { name: 'Home' })).toBeVisible();

  await page.getByRole('button', { name: 'Choose colour theme' }).click();
  await page.getByRole('menuitem', { name: 'Dark' }).click();
  await expect(page.locator('html')).toHaveClass(/dark/);
  const darkColors = await page.evaluate(() => ({
    body: getComputedStyle(document.body).backgroundColor,
    sidebar: getComputedStyle(document.querySelector('aside')!).backgroundColor,
    header: getComputedStyle(document.querySelector('header')!).backgroundColor,
    search: getComputedStyle(document.querySelector('header input')!).backgroundColor,
  }));
  expect(darkColors.body).toBe('rgb(20, 20, 20)');
  expect(darkColors.sidebar).toBe('rgb(0, 0, 0)');
  expect(darkColors.header).toBe('rgb(20, 20, 20)');
  expect(darkColors.search).toBe('rgb(43, 43, 43)');
  const darkCtaColors = await homeCta.evaluate((element) => ({
    background: getComputedStyle(element).backgroundColor,
    color: getComputedStyle(element).color,
  }));
  expect(darkCtaColors.background).toBe(lightCtaColors.background);
  expect(darkCtaColors.color).toBe('rgb(255, 255, 255)');
  await page.getByRole('button', { name: 'Choose colour theme' }).click();
  await page.getByRole('menuitem', { name: 'System' }).click();
  const systemPrefersDark = await page.evaluate(
    () => window.matchMedia('(prefers-color-scheme: dark)').matches,
  );
  if (systemPrefersDark) {
    await expect(page.locator('html')).toHaveClass(/dark/);
  } else {
    await expect(page.locator('html')).not.toHaveClass(/dark/);
  }
  await page.getByRole('button', { name: 'Choose colour theme' }).click();
  await page.getByRole('menuitem', { name: 'Light' }).click();
  await expect(page.locator('html')).not.toHaveClass(/dark/);

  for (const viewport of [
    { width: 1440, height: 900 },
    { width: 1920, height: 1080 },
  ]) {
    await page.setViewportSize(viewport);
    await page.goto('/');
    await expect(
      page.getByRole('heading', { name: /Good (morning|afternoon|evening)/ }),
    ).toBeVisible();
    for (const chart of [
      'Matched value',
      'Reconciliation activity',
      'Exception breakdown',
      'Monthly performance',
    ]) {
      const box = await page.getByRole('region', { name: chart }).boundingBox();
      expect(box, `${chart} should be visible at ${viewport.width}x${viewport.height}`).not.toBeNull();
      expect(box!.y + box!.height).toBeLessThanOrEqual(viewport.height);
    }
  }
});
