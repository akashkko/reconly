use std::io::{BufWriter, Cursor};
use std::str::FromStr;

use chrono::{DateTime, NaiveDate, Utc};
use printpdf::path::{PaintMode, WindingOrder};
use printpdf::*;
use rust_decimal::Decimal;

use crate::error::AppError;
use crate::routes::reports::{ReportData, ReportRow, ReportType};

const FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/DejaVuSans.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf");
const FONT_MONO: &[u8] = include_bytes!("../assets/fonts/DejaVuSansMono.ttf");
const LOGO_PNG: &[u8] = include_bytes!("../assets/reconly-logo.png");

const MARGIN: f32 = 16.0;
const FOOTER_HEIGHT: f32 = 16.0;
const TABLE_HEADER_HEIGHT: f32 = 8.0;
const TABLE_FONT_SIZE: f32 = 7.6;
const TABLE_CELL_PADDING: f32 = 2.0;
const TABLE_RIGHT_GAP: f32 = 4.0;
const TABLE_LINE_HEIGHT: f32 = 3.3;
const FINANCIAL_ROW_HEIGHT: f32 = 6.6;
const FINANCIAL_SECTION_HEIGHT: f32 = 6.2;
const FINANCIAL_HEADER_HEIGHT: f32 = 7.6;

const INK: (u8, u8, u8) = (23, 23, 23);
const MUTED: (u8, u8, u8) = (102, 99, 94);
const HAIRLINE: (u8, u8, u8) = (222, 217, 207);
const PAPER: (u8, u8, u8) = (250, 249, 246);
const SURFACE: (u8, u8, u8) = (246, 243, 238);
const BRAND: (u8, u8, u8) = (8, 20, 156);
const SUCCESS: (u8, u8, u8) = (6, 118, 71);
const WARNING: (u8, u8, u8) = (181, 71, 8);
const DANGER: (u8, u8, u8) = (180, 35, 24);
const NEUTRAL_STATUS: (u8, u8, u8) = (71, 84, 103);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FontKind {
    Regular,
    Bold,
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Align {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColumnKey {
    Status,
    InvoiceRef,
    Supplier,
    Date,
    Amount,
    PaymentRef,
    PaymentInvoiceRef,
    PaymentDate,
    PaymentAmount,
    Variance,
    ExceptionRef,
    ExceptionStatus,
    TransactionRef,
    Explanation,
}

#[derive(Debug, Clone)]
struct Column {
    label: &'static str,
    width: f32,
    align: Align,
    key: ColumnKey,
}

#[derive(Debug, Clone)]
struct FinancialRow {
    label: &'static str,
    count: String,
    amount: String,
    emphasis: bool,
}

struct FinancialSection {
    title: &'static str,
    rows: Vec<FinancialRow>,
}

#[derive(Debug, Clone)]
struct TableRow {
    cells: Vec<String>,
    status: Option<String>,
}

struct PdfReport<'a> {
    data: &'a ReportData,
    document: PdfDocumentReference,
    regular: IndirectFontRef,
    bold: IndirectFontRef,
    mono: IndirectFontRef,
    page: PdfPageIndex,
    layer: PdfLayerIndex,
    page_width: f32,
    page_height: f32,
    pages: Vec<(PdfPageIndex, PdfLayerIndex)>,
    cursor: f32,
}

impl<'a> PdfReport<'a> {
    fn new(data: &'a ReportData) -> Result<Self, AppError> {
        let landscape = data.report_type != ReportType::Summary;
        let (page_width, page_height) = if landscape {
            (297.0, 210.0)
        } else {
            (210.0, 297.0)
        };

        let (document, page, layer) =
            PdfDocument::new(data.title, Mm(page_width), Mm(page_height), "Report");
        let mut regular_reader = Cursor::new(FONT_REGULAR);
        let regular = document
            .add_external_font(&mut regular_reader)
            .map_err(|error| AppError::Internal(error.to_string()))?;
        let mut bold_reader = Cursor::new(FONT_BOLD);
        let bold = document
            .add_external_font(&mut bold_reader)
            .map_err(|error| AppError::Internal(error.to_string()))?;
        let mut mono_reader = Cursor::new(FONT_MONO);
        let mono = document
            .add_external_font(&mut mono_reader)
            .map_err(|error| AppError::Internal(error.to_string()))?;

        let mut report = Self {
            data,
            document,
            regular,
            bold,
            mono,
            page,
            layer,
            page_width,
            page_height,
            pages: vec![(page, layer)],
            cursor: MARGIN,
        };
        report.draw_first_header()?;
        Ok(report)
    }

    fn content_width(&self) -> f32 {
        self.page_width - MARGIN * 2.0
    }

    fn content_bottom(&self) -> f32 {
        self.page_height - FOOTER_HEIGHT
    }

    fn layer_ref(&self) -> PdfLayerReference {
        self.document.get_page(self.page).get_layer(self.layer)
    }

    fn font(&self, kind: FontKind) -> &IndirectFontRef {
        match kind {
            FontKind::Regular => &self.regular,
            FontKind::Bold => &self.bold,
            FontKind::Mono => &self.mono,
        }
    }

    fn add_page(&mut self) {
        let (page, layer) =
            self.document
                .add_page(Mm(self.page_width), Mm(self.page_height), "Report");
        self.page = page;
        self.layer = layer;
        self.pages.push((page, layer));
        self.cursor = MARGIN + 12.0;
        self.draw_continuation_header();
    }

    fn ensure_space(&mut self, height: f32) {
        if self.cursor + height > self.content_bottom() {
            self.add_page();
        }
    }

    fn color(rgb: (u8, u8, u8)) -> Color {
        Color::Rgb(Rgb::new(
            rgb.0 as f32 / 255.0,
            rgb.1 as f32 / 255.0,
            rgb.2 as f32 / 255.0,
            None,
        ))
    }

    fn text_width(&self, text: &str, size: f32, kind: FontKind) -> f32 {
        let factor = match kind {
            FontKind::Mono => 0.61,
            FontKind::Regular => 0.54,
            FontKind::Bold => 0.57,
        };
        text.chars().count() as f32 * size * 0.352_777_8 * factor
    }

    fn draw_text(
        &self,
        text: &str,
        size: f32,
        x: f32,
        y_top: f32,
        color: (u8, u8, u8),
        kind: FontKind,
    ) {
        let layer = self.layer_ref();
        layer.set_fill_color(Self::color(color));
        let baseline = y_top + size * 0.352_777_8 * 0.8;
        layer.use_text(
            text.to_string(),
            size,
            Mm(x),
            Mm(self.page_height - baseline),
            self.font(kind),
        );
    }

    fn draw_text_right(
        &self,
        text: &str,
        size: f32,
        right: f32,
        y_top: f32,
        color: (u8, u8, u8),
        kind: FontKind,
    ) {
        let width = self.text_width(text, size, kind);
        self.draw_text(text, size, right - width, y_top, color, kind);
    }

    fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, color: (u8, u8, u8), thickness: f32) {
        let layer = self.layer_ref();
        layer.set_outline_color(Self::color(color));
        layer.set_outline_thickness(thickness);
        layer.add_line(Line {
            points: vec![
                (Point::new(Mm(x1), Mm(self.page_height - y1)), false),
                (Point::new(Mm(x2), Mm(self.page_height - y2)), false),
            ],
            is_closed: false,
        });
    }

    fn draw_rect(
        &self,
        x: f32,
        y_top: f32,
        width: f32,
        height: f32,
        fill: (u8, u8, u8),
        stroke: Option<(u8, u8, u8)>,
    ) {
        let layer = self.layer_ref();
        layer.set_fill_color(Self::color(fill));
        if let Some(stroke) = stroke {
            layer.set_outline_color(Self::color(stroke));
            layer.set_outline_thickness(0.35);
        }
        layer.add_rect(
            Rect::new(
                Mm(x),
                Mm(self.page_height - y_top - height),
                Mm(x + width),
                Mm(self.page_height - y_top),
            )
            .with_mode(if stroke.is_some() {
                PaintMode::FillStroke
            } else {
                PaintMode::Fill
            }),
        );
    }

    fn draw_dot(&self, x: f32, y_top: f32, color: (u8, u8, u8)) {
        let layer = self.layer_ref();
        layer.set_fill_color(Self::color(color));
        let center_x = x + 1.0;
        let center_y = self.page_height - y_top - 1.0;
        let radius = 1.0;
        let points: Vec<(Point, bool)> = (0..16)
            .map(|index| {
                let angle = std::f32::consts::TAU * index as f32 / 16.0;
                (
                    Point {
                        x: Pt(mm_to_pt(center_x + angle.cos() * radius)),
                        y: Pt(mm_to_pt(center_y + angle.sin() * radius)),
                    },
                    false,
                )
            })
            .collect();
        layer.add_polygon(Polygon {
            rings: vec![points],
            mode: PaintMode::Fill,
            winding_order: WindingOrder::NonZero,
        });
    }

    fn wrap_text(
        &self,
        text: &str,
        width: f32,
        size: f32,
        kind: FontKind,
        max_lines: usize,
    ) -> Vec<String> {
        let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if clean.is_empty() {
            return vec![String::new()];
        }
        let mut lines = Vec::new();
        let mut current = String::new();
        for word in clean.split(' ') {
            if !current.is_empty() {
                let proposed = format!("{current} {word}");
                if self.text_width(&proposed, size, kind) <= width {
                    current = proposed;
                    continue;
                }
                lines.push(std::mem::take(&mut current));
            }
            let mut chunk = String::new();
            for character in word.chars() {
                let proposed = format!("{chunk}{character}");
                if chunk.is_empty() || self.text_width(&proposed, size, kind) <= width {
                    chunk = proposed;
                } else {
                    lines.push(std::mem::take(&mut chunk));
                    chunk.push(character);
                }
            }
            current = chunk;
        }
        if !current.is_empty() {
            lines.push(current);
        }
        if lines.len() > max_lines {
            lines.truncate(max_lines);
            if let Some(last) = lines.last_mut() {
                while self.text_width(&format!("{last}…"), size, kind) > width
                    && last.chars().count() > 1
                {
                    last.pop();
                }
                last.push('…');
            }
        }
        lines
    }

    fn draw_logo(&self, layer: &PdfLayerReference) {
        if let Ok(dynamic) = ::image::load_from_memory(LOGO_PNG) {
            let logo = Image::from_dynamic_image(&dynamic);
            let target_height_mm = 10.0;
            let native_height_mm = dynamic.height() as f32 / 300.0 * 25.4;
            let scale = target_height_mm / native_height_mm;
            logo.add_to_layer(
                layer.clone(),
                ImageTransform {
                    translate_x: Some(Mm(MARGIN)),
                    translate_y: Some(Mm(self.page_height - MARGIN - target_height_mm)),
                    scale_x: Some(scale),
                    scale_y: Some(scale),
                    dpi: Some(300.0),
                    ..Default::default()
                },
            );
            return;
        }

        self.draw_rect(MARGIN, MARGIN, 9.0, 9.0, INK, None);
        self.draw_text(
            "R",
            11.0,
            MARGIN + 2.0,
            MARGIN + 1.0,
            (255, 255, 255),
            FontKind::Bold,
        );
    }

    fn draw_first_header(&mut self) -> Result<(), AppError> {
        let layer = self.layer_ref();
        self.draw_logo(&layer);
        self.draw_text("Reconly", 17.0, 31.0, MARGIN, INK, FontKind::Bold);
        self.draw_text(
            "Financial reconciliation",
            8.0,
            31.0,
            MARGIN + 7.5,
            MUTED,
            FontKind::Regular,
        );
        self.draw_text_right(
            "Reconciliation report",
            8.0,
            self.page_width - MARGIN,
            MARGIN + 1.0,
            MUTED,
            FontKind::Regular,
        );
        self.draw_line(MARGIN, 38.0, self.page_width - MARGIN, 38.0, HAIRLINE, 0.45);

        self.cursor = 45.0;
        self.draw_text(
            self.data.title,
            19.0,
            MARGIN,
            self.cursor,
            INK,
            FontKind::Bold,
        );
        self.cursor += 9.0;
        self.draw_meta();
        self.cursor += 3.0;
        Ok(())
    }

    fn draw_meta(&mut self) {
        let gap = 5.0;
        let period =
            if let (Some(start), Some(end)) = (self.data.period_start, self.data.period_end) {
                format!("{} – {}", format_date(start), format_date(end))
            } else {
                self.data.period.clone()
            };
        let generated = format_generated_at(self.data.generated_at);
        let start = self.cursor;
        let labels = ["Period", "Currency", "Report type", "Generated"];
        let values = [
            period,
            self.data.currency.clone(),
            self.data.title.to_string(),
            generated,
        ];
        let column_width = (self.content_width() - gap * 3.0) / 4.0;
        let mut row_lines = 1;
        for (index, (label, value)) in labels.iter().zip(values.iter()).enumerate() {
            let x = MARGIN + index as f32 * (column_width + gap);
            row_lines = row_lines.max(self.draw_meta_item(label, value, x, start, column_width));
        }
        let reference_y = start + 4.8 + row_lines as f32 * 3.8 + 2.5;
        let reference = self.data.reconciliation_id.to_string();
        let reference_lines = self.draw_meta_item(
            "Run reference",
            &reference,
            MARGIN,
            reference_y,
            self.content_width(),
        );
        self.cursor = reference_y + 4.8 + reference_lines as f32 * 3.8 + 1.0;
    }

    fn draw_meta_item(&self, label: &str, value: &str, x: f32, y: f32, width: f32) -> usize {
        self.draw_text(label, 6.5, x, y, MUTED, FontKind::Bold);
        let lines = self.wrap_text(value, width, 8.2, FontKind::Regular, 2);
        for (line_index, line) in lines.iter().enumerate() {
            self.draw_text(
                line,
                8.2,
                x,
                y + 4.8 + line_index as f32 * 3.8,
                INK,
                FontKind::Regular,
            );
        }
        lines.len()
    }

    fn draw_continuation_header(&mut self) {
        self.draw_text("Reconly", 10.0, MARGIN, MARGIN, INK, FontKind::Bold);
        self.draw_text_right(
            self.data.title,
            8.0,
            self.page_width - MARGIN,
            MARGIN + 0.5,
            MUTED,
            FontKind::Regular,
        );
        self.draw_line(MARGIN, 29.0, self.page_width - MARGIN, 29.0, HAIRLINE, 0.4);
    }

    fn draw_section_title(&mut self, title: &str) {
        self.draw_text(title, 10.5, MARGIN, self.cursor, INK, FontKind::Bold);
        self.cursor += 5.5;
    }

    fn draw_financial_summary(&mut self) {
        let sections = financial_summary(self.data);
        let row_count: usize = sections.iter().map(|section| section.rows.len()).sum();
        let height = FINANCIAL_HEADER_HEIGHT
            + sections.len() as f32 * FINANCIAL_SECTION_HEIGHT
            + row_count as f32 * FINANCIAL_ROW_HEIGHT;
        self.ensure_space(height + 16.0);
        self.draw_section_title("Financial summary");

        let count_width = 24.0;
        let amount_width = if self.page_width > 250.0 { 63.0 } else { 52.0 };
        let measure_width = self.content_width() - count_width - amount_width;
        let count_right = MARGIN + measure_width + count_width - 3.0;
        let amount_right = self.page_width - MARGIN - 3.0;

        self.draw_rect(
            MARGIN,
            self.cursor,
            self.content_width(),
            FINANCIAL_HEADER_HEIGHT,
            SURFACE,
            Some(HAIRLINE),
        );
        self.draw_text(
            "Measure",
            7.0,
            MARGIN + 3.0,
            self.cursor + 2.5,
            MUTED,
            FontKind::Bold,
        );
        self.draw_text_right(
            "Count",
            7.0,
            count_right,
            self.cursor + 2.5,
            MUTED,
            FontKind::Bold,
        );
        self.draw_text_right(
            "Amount",
            7.0,
            amount_right,
            self.cursor + 2.5,
            MUTED,
            FontKind::Bold,
        );
        self.cursor += FINANCIAL_HEADER_HEIGHT;

        let mut index = 0usize;
        for section in &sections {
            self.draw_text(
                section.title,
                7.8,
                MARGIN + 3.0,
                self.cursor + 2.0,
                INK,
                FontKind::Bold,
            );
            self.draw_line(
                MARGIN,
                self.cursor + FINANCIAL_SECTION_HEIGHT - 1.0,
                self.page_width - MARGIN,
                self.cursor + FINANCIAL_SECTION_HEIGHT - 1.0,
                HAIRLINE,
                0.35,
            );
            self.cursor += FINANCIAL_SECTION_HEIGHT;
            for row in &section.rows {
                if index % 2 == 1 {
                    self.draw_rect(
                        MARGIN,
                        self.cursor,
                        self.content_width(),
                        FINANCIAL_ROW_HEIGHT,
                        PAPER,
                        None,
                    );
                }
                let color = if row.emphasis { BRAND } else { INK };
                let kind = if row.emphasis {
                    FontKind::Bold
                } else {
                    FontKind::Regular
                };
                self.draw_text(row.label, 8.2, MARGIN + 3.0, self.cursor + 2.0, color, kind);
                let count_color = if row.count == "—" { MUTED } else { color };
                let amount_color = if row.amount == "—" { MUTED } else { color };
                self.draw_text_right(
                    &row.count,
                    8.2,
                    count_right,
                    self.cursor + 2.0,
                    count_color,
                    FontKind::Mono,
                );
                self.draw_text_right(
                    &row.amount,
                    8.2,
                    amount_right,
                    self.cursor + 2.0,
                    amount_color,
                    FontKind::Mono,
                );
                self.draw_line(
                    MARGIN,
                    self.cursor + FINANCIAL_ROW_HEIGHT,
                    self.page_width - MARGIN,
                    self.cursor + FINANCIAL_ROW_HEIGHT,
                    HAIRLINE,
                    0.25,
                );
                self.cursor += FINANCIAL_ROW_HEIGHT;
                index += 1;
            }
        }
        self.cursor += 3.0;
    }

    fn draw_findings(&mut self) {
        let points = finding_points(self.data);
        if points.is_empty() {
            return;
        }
        let wrapped = points
            .iter()
            .map(|point| {
                self.wrap_text(point, self.content_width() - 4.0, 8.0, FontKind::Regular, 3)
            })
            .collect::<Vec<_>>();
        let line_count: usize = wrapped.iter().map(Vec::len).sum();
        let height = 8.0 + line_count as f32 * 3.9 + points.len().saturating_sub(1) as f32 * 1.8;
        self.ensure_space(height + 4.0);
        self.draw_section_title("Key findings");
        let start = self.cursor;
        let mut offset = 0.0;
        for lines in &wrapped {
            self.draw_text("•", 8.0, MARGIN, start + offset, BRAND, FontKind::Bold);
            for (index, line) in lines.iter().enumerate() {
                self.draw_text(
                    line,
                    8.0,
                    MARGIN + 4.0,
                    start + offset + index as f32 * 3.9,
                    INK,
                    FontKind::Regular,
                );
            }
            offset += lines.len() as f32 * 3.9 + 1.8;
        }
        self.cursor = start + offset + 3.0;
    }

    fn draw_table(
        &mut self,
        title: &str,
        columns: &[Column],
        rows: &[TableRow],
        show_status: bool,
        totals: Option<&[String]>,
    ) {
        self.ensure_space(12.0 + self.table_header_height(columns) + 8.0);
        self.draw_section_title(title);
        self.draw_table_header(columns);
        if rows.is_empty() {
            let height = 12.0;
            self.ensure_space(height);
            self.draw_rect(
                MARGIN,
                self.cursor,
                self.content_width(),
                height,
                PAPER,
                Some(HAIRLINE),
            );
            self.draw_text(
                "No records match this report for the selected filters.",
                8.0,
                MARGIN + 3.0,
                self.cursor + 4.0,
                MUTED,
                FontKind::Regular,
            );
            self.cursor += height + 4.0;
            return;
        }

        for (index, row) in rows.iter().enumerate() {
            let wrapped: Vec<Vec<String>> = columns
                .iter()
                .zip(row.cells.iter())
                .map(|(column, value)| {
                    let gap = if column.align == Align::Right {
                        TABLE_RIGHT_GAP
                    } else {
                        0.0
                    };
                    let status_gap = if column.key == ColumnKey::Status {
                        4.0
                    } else {
                        0.0
                    };
                    self.wrap_text(
                        value,
                        column.width - TABLE_CELL_PADDING * 2.0 - gap - status_gap,
                        TABLE_FONT_SIZE,
                        if column.align == Align::Right {
                            FontKind::Mono
                        } else {
                            FontKind::Regular
                        },
                        3,
                    )
                })
                .collect();
            let max_lines = wrapped.iter().map(Vec::len).max().unwrap_or(1);
            let row_height = (max_lines as f32 * TABLE_LINE_HEIGHT + 2.8).max(7.4);
            if self.cursor + row_height > self.content_bottom() {
                self.add_page();
                self.draw_table_header(columns);
            }
            if index % 2 == 1 {
                self.draw_rect(
                    MARGIN,
                    self.cursor,
                    self.content_width(),
                    row_height,
                    PAPER,
                    None,
                );
            }
            let mut x = MARGIN;
            for (column_index, column) in columns.iter().enumerate() {
                let is_status = show_status && column.key == ColumnKey::Status;
                let text_x = x + TABLE_CELL_PADDING + if is_status { 4.0 } else { 0.0 };
                if is_status {
                    self.draw_dot(
                        x + TABLE_CELL_PADDING,
                        self.cursor + 2.4,
                        status_color(row.status.as_deref().unwrap_or("")),
                    );
                }
                let inner_width =
                    column.width - TABLE_CELL_PADDING * 2.0 - if is_status { 4.0 } else { 0.0 };
                let lines = &wrapped[column_index];
                for (line_index, line) in lines.iter().enumerate() {
                    let line_width = self.text_width(
                        line,
                        TABLE_FONT_SIZE,
                        if column.align == Align::Right {
                            FontKind::Mono
                        } else {
                            FontKind::Regular
                        },
                    );
                    let draw_x = match column.align {
                        Align::Left => text_x,
                        Align::Right => text_x + inner_width - line_width - TABLE_RIGHT_GAP,
                    };
                    self.draw_text(
                        line,
                        TABLE_FONT_SIZE,
                        draw_x,
                        self.cursor + 2.1 + line_index as f32 * TABLE_LINE_HEIGHT,
                        INK,
                        if column.align == Align::Right {
                            FontKind::Mono
                        } else {
                            FontKind::Regular
                        },
                    );
                }
                x += column.width;
            }
            self.draw_line(
                MARGIN,
                self.cursor + row_height,
                self.page_width - MARGIN,
                self.cursor + row_height,
                HAIRLINE,
                0.3,
            );
            self.cursor += row_height;
        }
        if let Some(totals) = totals {
            self.draw_total_row(columns, totals);
        }
        self.cursor += 3.0;
    }

    fn draw_total_row(&mut self, columns: &[Column], totals: &[String]) {
        let height = 8.0;
        if self.cursor + height > self.content_bottom() {
            self.add_page();
            self.draw_table_header(columns);
        }
        self.draw_rect(
            MARGIN,
            self.cursor,
            self.content_width(),
            height,
            SURFACE,
            None,
        );
        self.draw_line(
            MARGIN,
            self.cursor,
            self.page_width - MARGIN,
            self.cursor,
            MUTED,
            0.45,
        );
        let mut x = MARGIN;
        for (column, value) in columns.iter().zip(totals.iter()) {
            if value.is_empty() {
                x += column.width;
                continue;
            }
            let text_width = self.text_width(value, 7.8, FontKind::Bold);
            let draw_x = match column.align {
                Align::Left => x + TABLE_CELL_PADDING,
                Align::Right => {
                    x + column.width - TABLE_CELL_PADDING - TABLE_RIGHT_GAP - text_width
                }
            };
            self.draw_text(value, 7.8, draw_x, self.cursor + 2.3, INK, FontKind::Bold);
            x += column.width;
        }
        self.cursor += height;
    }

    fn table_header_lines(&self, columns: &[Column]) -> Vec<Vec<String>> {
        columns
            .iter()
            .map(|column| {
                let gap = if column.align == Align::Right {
                    TABLE_RIGHT_GAP
                } else {
                    0.0
                };
                self.wrap_text(
                    column.label,
                    (column.width - TABLE_CELL_PADDING * 2.0 - gap).max(1.0),
                    7.0,
                    FontKind::Bold,
                    2,
                )
            })
            .collect()
    }

    fn table_header_height(&self, columns: &[Column]) -> f32 {
        let lines = self
            .table_header_lines(columns)
            .iter()
            .map(Vec::len)
            .max()
            .unwrap_or(1);
        TABLE_HEADER_HEIGHT.max(2.2 + lines as f32 * 3.2)
    }

    fn draw_table_header(&mut self, columns: &[Column]) {
        let lines = self.table_header_lines(columns);
        let height = TABLE_HEADER_HEIGHT
            .max(2.2 + lines.iter().map(Vec::len).max().unwrap_or(1) as f32 * 3.2);
        self.ensure_space(height + 4.0);
        self.draw_rect(
            MARGIN,
            self.cursor,
            self.content_width(),
            height,
            SURFACE,
            Some(HAIRLINE),
        );
        let mut x = MARGIN;
        for (column, column_lines) in columns.iter().zip(lines.iter()) {
            let top = self.cursor + (height - column_lines.len() as f32 * 3.2) / 2.0 + 0.2;
            for (line_index, line) in column_lines.iter().enumerate() {
                let text_width = self.text_width(line, 7.0, FontKind::Bold);
                let draw_x = match column.align {
                    Align::Left => x + TABLE_CELL_PADDING,
                    Align::Right => {
                        x + column.width - TABLE_CELL_PADDING - TABLE_RIGHT_GAP - text_width
                    }
                };
                self.draw_text(
                    line,
                    7.0,
                    draw_x,
                    top + line_index as f32 * 3.2,
                    MUTED,
                    FontKind::Bold,
                );
            }
            x += column.width;
        }
        self.cursor += height;
    }

    fn draw_summary_table(&mut self) {
        let total: usize = self.data.exception_counts.values().sum();
        if self.data.exception_counts.is_empty() {
            return;
        }
        let columns = vec![
            Column {
                label: "Exception type",
                width: self.content_width() - 62.0,
                align: Align::Left,
                key: ColumnKey::Status,
            },
            Column {
                label: "Findings",
                width: 30.0,
                align: Align::Right,
                key: ColumnKey::Amount,
            },
            Column {
                label: "Share",
                width: 32.0,
                align: Align::Right,
                key: ColumnKey::Amount,
            },
        ];
        let rows = status_order()
            .iter()
            .filter_map(|status| {
                self.data
                    .exception_counts
                    .get(*status)
                    .filter(|count| **count > 0)
                    .map(|count| TableRow {
                        cells: vec![
                            status_label(status).to_string(),
                            count.to_string(),
                            format!("{:.0}%", *count as f32 / total as f32 * 100.0),
                        ],
                        status: Some((*status).to_string()),
                    })
            })
            .collect::<Vec<_>>();
        let totals = vec!["Total".to_string(), total.to_string(), "100%".to_string()];
        self.draw_table("Exception mix", &columns, &rows, false, Some(&totals));
    }

    fn draw_footer(&self) {
        let total = self.pages.len();
        for (index, (page, layer)) in self.pages.iter().enumerate() {
            let _ = page;
            let _ = layer;
            let y = 10.5;
            let footer_layer = self.document.get_page(*page).get_layer(*layer);
            footer_layer.set_outline_color(Self::color(HAIRLINE));
            footer_layer.set_outline_thickness(0.35);
            footer_layer.add_line(Line {
                points: vec![
                    (Point::new(Mm(MARGIN), Mm(14.0)), false),
                    (Point::new(Mm(self.page_width - MARGIN), Mm(14.0)), false),
                ],
                is_closed: false,
            });
            footer_layer.set_fill_color(Self::color(MUTED));
            footer_layer.use_text(
                "Reconly · Financial reconciliation report",
                7.0,
                Mm(MARGIN),
                Mm(y),
                &self.regular,
            );
            let page_text = format!("Page {} of {}", index + 1, total);
            let page_width = self.text_width(&page_text, 7.0, FontKind::Mono);
            footer_layer.set_fill_color(Self::color(MUTED));
            footer_layer.use_text(
                page_text,
                7.0,
                Mm(self.page_width - MARGIN - page_width),
                Mm(y),
                &self.mono,
            );
        }
    }

    fn save(self) -> Result<Vec<u8>, AppError> {
        self.draw_footer();
        let cursor = Cursor::new(Vec::new());
        let mut writer = BufWriter::new(cursor);
        self.document
            .save(&mut writer)
            .map_err(|error| AppError::Internal(error.to_string()))?;
        let cursor = writer
            .into_inner()
            .map_err(|error| AppError::Internal(error.to_string()))?;
        Ok(cursor.into_inner())
    }
}

pub(crate) fn render_pdf(data: &ReportData) -> Result<Vec<u8>, AppError> {
    let mut report = PdfReport::new(data)?;
    report.draw_financial_summary();
    if data.report_type == ReportType::Summary {
        report.draw_summary_table();
        report.draw_findings();
    } else {
        report.draw_findings();
        let columns = transaction_columns(data.report_type, report.content_width());
        let rows = data
            .rows
            .iter()
            .map(|row| TableRow {
                cells: columns
                    .iter()
                    .map(|column| row_value(row, column.key, data))
                    .collect(),
                status: Some(row.status.clone()),
            })
            .collect::<Vec<_>>();
        let totals = transaction_totals(data, &columns);
        report.draw_table(
            "Transaction detail",
            &columns,
            &rows,
            true,
            totals.as_deref(),
        );
    }
    report.save()
}

fn financial_summary(data: &ReportData) -> Vec<FinancialSection> {
    let exception_total: usize = data.exception_counts.values().sum();
    let duplicate_total = duplicate_count(data);
    let amount = |value: Decimal| format_currency(value, &data.currency);
    let count = |value: usize| value.to_string();
    let dash = || "—".to_string();
    let invoice = || amount(data.total_invoice_value);
    let payment = || amount(data.total_payment_value);
    let matched = || amount(data.matched_amount);
    let unmatched_invoice = || amount(data.unmatched_invoice_amount);
    let unmatched_payment = || amount(data.unmatched_payment_amount);
    match data.report_type {
        ReportType::Summary => vec![
            FinancialSection {
                title: "Financial position",
                rows: vec![
                    financial_row("Total invoice value", dash(), invoice()),
                    financial_row("Total payment value", dash(), payment()),
                    financial_emphasis("Matched amount", dash(), matched()),
                ],
            },
            FinancialSection {
                title: "Reconciliation outcome",
                rows: vec![
                    financial_row("Matched transactions", count(data.matched_count), dash()),
                    financial_row(
                        "Unmatched invoices",
                        count(data.unmatched_invoice_count),
                        unmatched_invoice(),
                    ),
                    financial_row(
                        "Unmatched payments",
                        count(data.unmatched_payment_count),
                        unmatched_payment(),
                    ),
                ],
            },
            FinancialSection {
                title: "Exceptions",
                rows: vec![
                    financial_row("Discrepancies", count(data.discrepancy_count), dash()),
                    financial_row("Exception findings", count(exception_total), dash()),
                ],
            },
        ],
        ReportType::Matched => vec![FinancialSection {
            title: "Financial position",
            rows: vec![
                financial_row("Total invoice value", dash(), invoice()),
                financial_row("Total payment value", dash(), payment()),
                financial_emphasis("Matched transactions", count(data.matched_count), matched()),
            ],
        }],
        ReportType::UnmatchedInvoices => vec![
            FinancialSection {
                title: "Financial position",
                rows: vec![financial_row("Total invoice value", dash(), invoice())],
            },
            FinancialSection {
                title: "Reconciliation outcome",
                rows: vec![financial_emphasis(
                    "Unmatched invoices",
                    count(data.unmatched_invoice_count),
                    unmatched_invoice(),
                )],
            },
        ],
        ReportType::UnmatchedPayments => vec![
            FinancialSection {
                title: "Financial position",
                rows: vec![financial_row("Total payment value", dash(), payment())],
            },
            FinancialSection {
                title: "Reconciliation outcome",
                rows: vec![financial_emphasis(
                    "Unmatched payments",
                    count(data.unmatched_payment_count),
                    unmatched_payment(),
                )],
            },
        ],
        ReportType::AmountDiscrepancies => vec![
            FinancialSection {
                title: "Financial position",
                rows: vec![
                    financial_row("Total invoice value", dash(), invoice()),
                    financial_row("Total payment value", dash(), payment()),
                ],
            },
            FinancialSection {
                title: "Exceptions",
                rows: vec![financial_row(
                    "Discrepancies",
                    count(data.discrepancy_count),
                    dash(),
                )],
            },
        ],
        ReportType::Duplicates => vec![
            FinancialSection {
                title: "Financial position",
                rows: vec![
                    financial_row("Total invoice value", dash(), invoice()),
                    financial_row("Total payment value", dash(), payment()),
                ],
            },
            FinancialSection {
                title: "Exceptions",
                rows: vec![financial_row(
                    "Duplicate records",
                    count(duplicate_total),
                    dash(),
                )],
            },
        ],
        ReportType::Exceptions => vec![FinancialSection {
            title: "Exceptions",
            rows: vec![
                financial_row("Exception findings", count(exception_total), dash()),
                financial_row("Discrepancies", count(data.discrepancy_count), dash()),
                financial_row(
                    "Unmatched invoices",
                    count(data.unmatched_invoice_count),
                    dash(),
                ),
                financial_row(
                    "Unmatched payments",
                    count(data.unmatched_payment_count),
                    dash(),
                ),
            ],
        }],
    }
}

fn financial_row(label: &'static str, count: String, amount: String) -> FinancialRow {
    FinancialRow {
        label,
        count,
        amount,
        emphasis: false,
    }
}

fn financial_emphasis(label: &'static str, count: String, amount: String) -> FinancialRow {
    FinancialRow {
        label,
        count,
        amount,
        emphasis: true,
    }
}

fn duplicate_count(data: &ReportData) -> usize {
    data.exception_counts
        .get("duplicate_invoice")
        .copied()
        .unwrap_or(0)
        + data
            .exception_counts
            .get("duplicate_payment")
            .copied()
            .unwrap_or(0)
}

fn finding_points(data: &ReportData) -> Vec<String> {
    let exception_total: usize = data.exception_counts.values().sum();
    if data.rows.is_empty() && data.report_type != ReportType::Summary {
        return vec!["No records match this report for the selected filters.".to_string()];
    }
    let money = |value: Decimal| format!("{} {}", data.currency, format_money(value));
    match data.report_type {
        ReportType::Summary => {
            let mut points = Vec::new();
            if data.matched_count == 0 {
                points.push("No invoice-payment pairs were matched.".to_string());
            } else {
                let share = percentage(data.matched_amount, data.total_invoice_value)
                    .map(|share| format!(", representing {share} of total invoice value"))
                    .unwrap_or_default();
                points.push(format!(
                    "{} invoice-payment {} {} matched for {}{share}.",
                    data.matched_count,
                    plural(data.matched_count, "pair", "pairs"),
                    plural(data.matched_count, "was", "were"),
                    money(data.matched_amount),
                ));
            }
            let mut unmatched = Vec::new();
            if data.unmatched_invoice_count > 0 {
                unmatched.push(format!(
                    "{} {} ({})",
                    data.unmatched_invoice_count,
                    plural(data.unmatched_invoice_count, "invoice", "invoices"),
                    money(data.unmatched_invoice_amount)
                ));
            }
            if data.unmatched_payment_count > 0 {
                unmatched.push(format!(
                    "{} {} ({})",
                    data.unmatched_payment_count,
                    plural(data.unmatched_payment_count, "payment", "payments"),
                    money(data.unmatched_payment_amount)
                ));
            }
            if unmatched.is_empty() {
                points.push("No unmatched invoices or payments remain.".to_string());
            } else {
                points.push(format!(
                    "{} {} unmatched.",
                    unmatched.join(" and "),
                    plural(unmatched.len(), "remains", "remain")
                ));
            }
            if exception_total == 0 {
                points.push("No exception findings require review.".to_string());
            } else if data.discrepancy_count > 0 {
                points.push(format!(
                    "{} exception {} {} review, including {} {}.",
                    exception_total,
                    plural(exception_total, "finding", "findings"),
                    plural(exception_total, "requires", "require"),
                    data.discrepancy_count,
                    plural(data.discrepancy_count, "discrepancy", "discrepancies"),
                ));
            } else {
                points.push(format!(
                    "{} exception {} {} review.",
                    exception_total,
                    plural(exception_total, "finding", "findings"),
                    plural(exception_total, "requires", "require"),
                ));
            }
            points
        }
        ReportType::Matched => {
            let share = percentage(data.matched_amount, data.total_invoice_value)
                .map(|share| format!(", representing {share} of total invoice value"))
                .unwrap_or_default();
            vec![format!(
                "{} invoice-payment {} {} confirmed for {}{share}.",
                data.matched_count,
                plural(data.matched_count, "pair", "pairs"),
                plural(data.matched_count, "was", "were"),
                money(data.matched_amount),
            )]
        }
        ReportType::UnmatchedInvoices => {
            let share = percentage(data.unmatched_invoice_amount, data.total_invoice_value)
                .map(|share| format!(" This represents {share} of total invoice value."))
                .unwrap_or_default();
            vec![format!(
                "{} {} totalling {} {} no confirmed payment in the selected period.{share}",
                data.unmatched_invoice_count,
                plural(data.unmatched_invoice_count, "invoice", "invoices"),
                money(data.unmatched_invoice_amount),
                plural(data.unmatched_invoice_count, "has", "have"),
            )]
        }
        ReportType::UnmatchedPayments => {
            let share = percentage(data.unmatched_payment_amount, data.total_payment_value)
                .map(|share| format!(" This represents {share} of total payment value."))
                .unwrap_or_default();
            vec![format!(
                "{} {} totalling {} {} no confirmed invoice in the selected period.{share}",
                data.unmatched_payment_count,
                plural(data.unmatched_payment_count, "payment", "payments"),
                money(data.unmatched_payment_amount),
                plural(data.unmatched_payment_count, "has", "have"),
            )]
        }
        ReportType::AmountDiscrepancies => vec![format!(
            "{} {} {} an amount variance beyond the selected tolerance.",
            data.discrepancy_count,
            plural(data.discrepancy_count, "record", "records"),
            plural(data.discrepancy_count, "has", "have"),
        )],
        ReportType::Duplicates => {
            let duplicate_invoices = data
                .exception_counts
                .get("duplicate_invoice")
                .copied()
                .unwrap_or(0);
            let duplicate_payments = data
                .exception_counts
                .get("duplicate_payment")
                .copied()
                .unwrap_or(0);
            let total = duplicate_invoices + duplicate_payments;
            if total == 0 {
                return vec!["No duplicate records were identified.".to_string()];
            }
            let mut parts = Vec::new();
            if duplicate_invoices > 0 {
                parts.push(format!(
                    "{} duplicate {}",
                    duplicate_invoices,
                    plural(duplicate_invoices, "invoice", "invoices")
                ));
            }
            if duplicate_payments > 0 {
                parts.push(format!(
                    "{} duplicate {}",
                    duplicate_payments,
                    plural(duplicate_payments, "payment", "payments")
                ));
            }
            vec![format!(
                "{} {} identified and {} review.",
                parts.join(" and "),
                plural(total, "was", "were"),
                plural(total, "requires", "require"),
            )]
        }
        ReportType::Exceptions => {
            if exception_total == 0 {
                return vec!["No non-matched findings require review.".to_string()];
            }
            if data.discrepancy_count > 0 {
                vec![format!(
                    "{} non-matched {} {} review, including {} {}.",
                    exception_total,
                    plural(exception_total, "finding", "findings"),
                    plural(exception_total, "requires", "require"),
                    data.discrepancy_count,
                    plural(data.discrepancy_count, "discrepancy", "discrepancies"),
                )]
            } else {
                vec![format!(
                    "{} non-matched {} {} review.",
                    exception_total,
                    plural(exception_total, "finding", "findings"),
                    plural(exception_total, "requires", "require"),
                )]
            }
        }
    }
}

fn percentage(part: Decimal, total: Decimal) -> Option<String> {
    if total.is_zero() {
        return None;
    }
    let value = (part * Decimal::from(100) / total).round_dp(1);
    Some(format!("{value}%"))
}

fn plural<'a>(count: usize, singular: &'a str, plural: &'a str) -> &'a str {
    if count == 1 {
        singular
    } else {
        plural
    }
}

fn transaction_totals(data: &ReportData, columns: &[Column]) -> Option<Vec<String>> {
    if data.rows.is_empty() || data.report_type == ReportType::Exceptions {
        return None;
    }
    let mut totals = vec![String::new(); columns.len()];
    let mut has_total = false;
    for (index, column) in columns.iter().enumerate() {
        let total = match column.key {
            ColumnKey::Amount => Some(
                data.rows
                    .iter()
                    .filter_map(|row| {
                        let value = if row.invoice_amount.is_empty() {
                            &row.payment_amount
                        } else {
                            &row.invoice_amount
                        };
                        Decimal::from_str(value).ok()
                    })
                    .sum::<Decimal>(),
            ),
            ColumnKey::PaymentAmount => Some(
                data.rows
                    .iter()
                    .filter_map(|row| Decimal::from_str(&row.payment_amount).ok())
                    .sum::<Decimal>(),
            ),
            ColumnKey::Variance => Some(
                data.rows
                    .iter()
                    .filter_map(|row| Decimal::from_str(&row.variance).ok())
                    .sum::<Decimal>(),
            ),
            _ => None,
        };
        if let Some(total) = total {
            totals[index] = format_currency(total, &data.currency);
            has_total = true;
        }
    }
    if !has_total {
        return None;
    }
    totals[0] = "Total".to_string();
    Some(totals)
}

fn transaction_columns(report_type: ReportType, width: f32) -> Vec<Column> {
    let columns = match report_type {
        ReportType::Matched => vec![
            column("Status", 24.0, Align::Left, ColumnKey::Status),
            column(
                "Invoice reference",
                30.0,
                Align::Left,
                ColumnKey::InvoiceRef,
            ),
            column("Supplier", 58.0, Align::Left, ColumnKey::Supplier),
            column("Invoice date", 22.0, Align::Left, ColumnKey::Date),
            column("Invoice amount", 28.0, Align::Right, ColumnKey::Amount),
            column(
                "Payment reference",
                30.0,
                Align::Left,
                ColumnKey::PaymentRef,
            ),
            column("Payment date", 22.0, Align::Left, ColumnKey::PaymentDate),
            column(
                "Payment amount",
                28.0,
                Align::Right,
                ColumnKey::PaymentAmount,
            ),
            column("Variance", 23.0, Align::Right, ColumnKey::Variance),
        ],
        ReportType::UnmatchedInvoices => vec![
            column("Status", 24.0, Align::Left, ColumnKey::Status),
            column(
                "Invoice reference",
                32.0,
                Align::Left,
                ColumnKey::InvoiceRef,
            ),
            column("Supplier", 58.0, Align::Left, ColumnKey::Supplier),
            column("Invoice date", 24.0, Align::Left, ColumnKey::Date),
            column("Invoice amount", 30.0, Align::Right, ColumnKey::Amount),
            column(
                "Exception reference",
                32.0,
                Align::Left,
                ColumnKey::ExceptionRef,
            ),
            column("Explanation", 65.0, Align::Left, ColumnKey::Explanation),
        ],
        ReportType::UnmatchedPayments => vec![
            column("Status", 24.0, Align::Left, ColumnKey::Status),
            column(
                "Payment reference",
                32.0,
                Align::Left,
                ColumnKey::PaymentRef,
            ),
            column("Supplier", 56.0, Align::Left, ColumnKey::Supplier),
            column("Payment date", 24.0, Align::Left, ColumnKey::PaymentDate),
            column(
                "Payment amount",
                30.0,
                Align::Right,
                ColumnKey::PaymentAmount,
            ),
            column(
                "Invoice reference",
                30.0,
                Align::Left,
                ColumnKey::PaymentInvoiceRef,
            ),
            column(
                "Exception reference",
                32.0,
                Align::Left,
                ColumnKey::ExceptionRef,
            ),
            column("Explanation", 37.0, Align::Left, ColumnKey::Explanation),
        ],
        ReportType::AmountDiscrepancies => vec![
            column("Status", 28.0, Align::Left, ColumnKey::Status),
            column(
                "Invoice reference",
                28.0,
                Align::Left,
                ColumnKey::InvoiceRef,
            ),
            column("Supplier", 37.0, Align::Left, ColumnKey::Supplier),
            column("Invoice date", 23.0, Align::Left, ColumnKey::Date),
            column("Invoice amount", 27.0, Align::Right, ColumnKey::Amount),
            column(
                "Payment reference",
                27.0,
                Align::Left,
                ColumnKey::PaymentRef,
            ),
            column("Payment date", 23.0, Align::Left, ColumnKey::PaymentDate),
            column(
                "Payment amount",
                27.0,
                Align::Right,
                ColumnKey::PaymentAmount,
            ),
            column("Variance", 23.0, Align::Right, ColumnKey::Variance),
            column(
                "Exception reference",
                22.0,
                Align::Left,
                ColumnKey::ExceptionRef,
            ),
        ],
        ReportType::Duplicates => vec![
            column("Status", 24.0, Align::Left, ColumnKey::Status),
            column(
                "Invoice or payment reference",
                36.0,
                Align::Left,
                ColumnKey::TransactionRef,
            ),
            column("Supplier", 54.0, Align::Left, ColumnKey::Supplier),
            column("Date", 24.0, Align::Left, ColumnKey::Date),
            column("Amount", 30.0, Align::Right, ColumnKey::Amount),
            column(
                "Exception reference",
                34.0,
                Align::Left,
                ColumnKey::ExceptionRef,
            ),
            column("Explanation", 63.0, Align::Left, ColumnKey::Explanation),
        ],
        ReportType::Exceptions => vec![
            column("Status", 24.0, Align::Left, ColumnKey::Status),
            column(
                "Exception reference",
                30.0,
                Align::Left,
                ColumnKey::ExceptionRef,
            ),
            column("Supplier", 44.0, Align::Left, ColumnKey::Supplier),
            column(
                "Transaction reference",
                34.0,
                Align::Left,
                ColumnKey::TransactionRef,
            ),
            column("Date", 22.0, Align::Left, ColumnKey::Date),
            column("Amount", 28.0, Align::Right, ColumnKey::Amount),
            column(
                "Investigation status",
                30.0,
                Align::Left,
                ColumnKey::ExceptionStatus,
            ),
            column("Explanation", 53.0, Align::Left, ColumnKey::Explanation),
        ],
        ReportType::Summary => Vec::new(),
    };
    scale_columns(columns, width)
}

fn column(label: &'static str, width: f32, align: Align, key: ColumnKey) -> Column {
    Column {
        label,
        width,
        align,
        key,
    }
}

fn scale_columns(mut columns: Vec<Column>, width: f32) -> Vec<Column> {
    let total: f32 = columns.iter().map(|column| column.width).sum();
    if total > 0.0 && (total - width).abs() > 0.1 {
        let factor = width / total;
        for column in &mut columns {
            column.width *= factor;
        }
    }
    columns
}

fn row_value(row: &ReportRow, key: ColumnKey, data: &ReportData) -> String {
    match key {
        ColumnKey::Status => status_label(&row.status).to_string(),
        ColumnKey::InvoiceRef => missing(&row.invoice_number),
        ColumnKey::Supplier => missing(&row.supplier_name),
        ColumnKey::Date => {
            if !row.invoice_date.is_empty() {
                format_date_string(&row.invoice_date)
            } else if !row.payment_date.is_empty() {
                format_date_string(&row.payment_date)
            } else {
                "—".to_string()
            }
        }
        ColumnKey::Amount => {
            if !row.invoice_amount.is_empty() {
                format_currency_string(
                    &row.invoice_amount,
                    if row.invoice_currency.is_empty() {
                        &data.currency
                    } else {
                        &row.invoice_currency
                    },
                )
            } else if !row.payment_amount.is_empty() {
                format_currency_string(
                    &row.payment_amount,
                    if row.payment_currency.is_empty() {
                        &data.currency
                    } else {
                        &row.payment_currency
                    },
                )
            } else {
                "—".to_string()
            }
        }
        ColumnKey::PaymentRef => missing(&row.payment_reference),
        ColumnKey::PaymentInvoiceRef => missing(&row.payment_invoice_reference),
        ColumnKey::PaymentDate => {
            if row.payment_date.is_empty() {
                "—".to_string()
            } else {
                format_date_string(&row.payment_date)
            }
        }
        ColumnKey::PaymentAmount => {
            if row.payment_amount.is_empty() {
                "—".to_string()
            } else {
                format_currency_string(
                    &row.payment_amount,
                    if row.payment_currency.is_empty() {
                        &data.currency
                    } else {
                        &row.payment_currency
                    },
                )
            }
        }
        ColumnKey::Variance => {
            if row.variance.is_empty() {
                "—".to_string()
            } else {
                format_currency_string(
                    &row.variance,
                    if row.invoice_currency.is_empty() {
                        &data.currency
                    } else {
                        &row.invoice_currency
                    },
                )
            }
        }
        ColumnKey::ExceptionRef => missing(&row.exception_reference),
        ColumnKey::ExceptionStatus => {
            if row.exception_status.is_empty() {
                "—".to_string()
            } else {
                exception_status_label(&row.exception_status).to_string()
            }
        }
        ColumnKey::TransactionRef => {
            if !row.invoice_number.is_empty() {
                row.invoice_number.clone()
            } else if !row.payment_reference.is_empty() {
                row.payment_reference.clone()
            } else {
                "—".to_string()
            }
        }
        ColumnKey::Explanation => missing(&row.explanation),
    }
}

fn missing(value: &str) -> String {
    if value.trim().is_empty() {
        "—".to_string()
    } else {
        value.trim().to_string()
    }
}

fn status_label(status: &str) -> &'static str {
    match status {
        "matched" => "Matched",
        "amount_discrepancy" => "Amount discrepancy",
        "date_discrepancy" => "Date discrepancy",
        "supplier_mismatch" => "Supplier mismatch",
        "currency_mismatch" => "Currency mismatch",
        "duplicate_payment" => "Duplicate payment",
        "duplicate_invoice" => "Duplicate invoice",
        "missing_payment" => "Missing payment",
        "unmatched_payment" => "Unmatched payment",
        "ambiguous_match" => "Ambiguous match",
        _ => "Other",
    }
}

fn exception_status_label(status: &str) -> &'static str {
    match status {
        "open" => "Open",
        "under_investigation" => "Under investigation",
        "escalated" => "Escalated",
        "resolved" => "Resolved",
        _ => "—",
    }
}

fn status_color(status: &str) -> (u8, u8, u8) {
    match status {
        "matched" => SUCCESS,
        "amount_discrepancy" | "date_discrepancy" => WARNING,
        "supplier_mismatch" | "currency_mismatch" | "missing_payment" | "unmatched_payment" => {
            DANGER
        }
        "duplicate_invoice" | "duplicate_payment" => WARNING,
        _ => NEUTRAL_STATUS,
    }
}

fn status_order() -> &'static [&'static str] {
    &[
        "missing_payment",
        "unmatched_payment",
        "amount_discrepancy",
        "date_discrepancy",
        "supplier_mismatch",
        "currency_mismatch",
        "duplicate_invoice",
        "duplicate_payment",
        "ambiguous_match",
    ]
}

fn format_money(value: Decimal) -> String {
    let normalized = value.normalize();
    let text = format!("{normalized:.2}");
    let (sign, rest) = if let Some(rest) = text.strip_prefix('-') {
        ("-", rest)
    } else {
        ("", text.as_str())
    };
    let mut parts = rest.split('.');
    let whole = parts.next().unwrap_or("0");
    let fraction = parts.next().unwrap_or("00");
    let grouped = whole
        .as_bytes()
        .rchunks(3)
        .rev()
        .map(|chunk| std::str::from_utf8(chunk).unwrap_or(""))
        .collect::<Vec<_>>()
        .join(",");
    format!("{sign}{grouped}.{fraction}")
}

fn format_currency(value: Decimal, currency: &str) -> String {
    format!("{} {}", currency_symbol(currency), format_money(value))
}

fn format_currency_string(value: &str, currency: &str) -> String {
    Decimal::from_str(value)
        .map(|amount| format_currency(amount, currency))
        .unwrap_or_else(|_| "—".to_string())
}

fn currency_symbol(currency: &str) -> &'static str {
    match currency {
        "MYR" => "RM",
        "USD" => "US$",
        "EUR" => "€",
        "INR" => "₹",
        "GBP" => "£",
        _ => currency_code(currency),
    }
}

fn currency_code(currency: &str) -> &'static str {
    match currency {
        "MYR" => "MYR",
        "USD" => "USD",
        "EUR" => "EUR",
        "INR" => "INR",
        "GBP" => "GBP",
        _ => "",
    }
}

fn format_date(value: NaiveDate) -> String {
    value.format("%d %b %Y").to_string()
}

fn format_date_string(value: &str) -> String {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map(format_date)
        .unwrap_or_else(|_| value.to_string())
}

fn format_generated_at(value: DateTime<Utc>) -> String {
    value.format("%d %b %Y, %H:%M UTC").to_string()
}

fn mm_to_pt(mm: f32) -> f32 {
    mm * 72.0 / 25.4
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use uuid::Uuid;

    fn sample_row(index: usize) -> ReportRow {
        ReportRow {
            status: "matched".to_string(),
            review_required: false,
            invoice_number: format!("INV-{index:04}"),
            supplier_name: "Acme Office Supplies Sdn Bhd".to_string(),
            invoice_date: "2026-01-02".to_string(),
            invoice_amount: "5200.00".to_string(),
            invoice_currency: "MYR".to_string(),
            payment_reference: format!("PAY-{index:04}"),
            payment_invoice_reference: format!("INV-{index:04}"),
            payment_date: "2026-01-04".to_string(),
            payment_amount: "5200.00".to_string(),
            payment_currency: "MYR".to_string(),
            variance: "0.00".to_string(),
            explanation: "Reference, supplier, currency, amount and date matched.".to_string(),
            exception_reference: String::new(),
            exception_status: String::new(),
        }
    }

    fn sample_data(report_type: ReportType, rows: Vec<ReportRow>) -> ReportData {
        ReportData {
            title: report_type.title(),
            report_type,
            reconciliation_id: Uuid::nil(),
            period: "2026-01".to_string(),
            period_start: NaiveDate::from_ymd_opt(2026, 1, 1),
            period_end: NaiveDate::from_ymd_opt(2026, 1, 31),
            generated_at: Utc::now(),
            currency: "MYR".to_string(),
            source_files: vec!["invoices.csv".to_string(), "payments.csv".to_string()],
            total_invoice_value: Decimal::new(520000, 2),
            total_payment_value: Decimal::new(520000, 2),
            matched_amount: Decimal::new(520000, 2),
            matched_count: rows.len(),
            unmatched_invoice_count: 0,
            unmatched_invoice_amount: Decimal::ZERO,
            unmatched_payment_count: 0,
            unmatched_payment_amount: Decimal::ZERO,
            discrepancy_count: 0,
            exception_counts: BTreeMap::new(),
            rows,
        }
    }

    struct PdfFacts {
        pages: usize,
        landscape: bool,
    }

    fn inspect_pdf(bytes: &[u8]) -> PdfFacts {
        let document = lopdf::Document::load_mem(bytes).expect("valid PDF");
        let page_ids = document.get_pages().values().copied().collect::<Vec<_>>();
        let landscape = page_ids.iter().any(|page_id| {
            document
                .get_object(*page_id)
                .ok()
                .and_then(|object| object.as_dict().ok())
                .and_then(|dict| dict.get(b"MediaBox").ok())
                .and_then(|media_box| media_box.as_array().ok())
                .is_some_and(|values| {
                    values.len() == 4
                        && values[2].as_float().unwrap_or(0.0) > values[3].as_float().unwrap_or(0.0)
                })
        });

        PdfFacts {
            pages: document.get_pages().len(),
            landscape,
        }
    }

    #[test]
    fn formats_financial_values_with_symbols_and_exact_decimals() {
        assert_eq!(format_money(Decimal::new(123450, 2)), "1,234.50");
        assert_eq!(
            format_currency(Decimal::new(4500000, 2), "INR"),
            "₹ 45,000.00"
        );
        assert_eq!(format_currency(Decimal::new(-25, 2), "GBP"), "£ -0.25");
    }

    #[test]
    fn missing_transaction_fields_are_distinct_from_zero() {
        let mut row = sample_row(1);
        row.payment_reference.clear();
        row.payment_amount = "0.00".to_string();
        assert_eq!(
            row_value(
                &row,
                ColumnKey::PaymentRef,
                &sample_data(ReportType::Matched, vec![])
            ),
            "—"
        );
        assert_eq!(
            row_value(
                &row,
                ColumnKey::PaymentAmount,
                &sample_data(ReportType::Matched, vec![])
            ),
            "RM 0.00"
        );
    }

    #[test]
    fn financial_summary_reflects_report_data() {
        let mut data = sample_data(ReportType::Summary, vec![sample_row(1)]);
        data.unmatched_invoice_count = 2;
        data.unmatched_invoice_amount = Decimal::new(77700, 2);
        data.exception_counts
            .insert("missing_payment".to_string(), 2);
        let rows = financial_summary(&data)
            .into_iter()
            .flat_map(|section| section.rows)
            .collect::<Vec<_>>();
        assert!(rows
            .iter()
            .any(|row| row.label == "Matched amount" && row.amount == "RM 5,200.00"));
        assert!(rows
            .iter()
            .any(|row| row.label == "Unmatched invoices" && row.count == "2"));
        assert!(rows
            .iter()
            .any(|row| row.label == "Exception findings" && row.count == "2"));
    }

    #[test]
    fn findings_use_singular_and_plural_copy() {
        let mut data = sample_data(ReportType::Summary, vec![sample_row(1)]);
        data.matched_count = 1;
        data.unmatched_invoice_count = 1;
        data.unmatched_payment_count = 1;
        data.discrepancy_count = 1;
        data.exception_counts
            .insert("missing_payment".to_string(), 1);
        let singular = finding_points(&data).join(" ");
        assert!(singular.contains("1 invoice-payment pair was matched"));
        assert!(singular.contains("1 payment (MYR 0.00) remain unmatched"));
        assert!(singular.contains("1 exception finding requires review"));
        assert!(singular.contains("1 discrepancy"));

        data.matched_count = 2;
        data.unmatched_invoice_count = 2;
        data.unmatched_payment_count = 2;
        data.discrepancy_count = 2;
        data.exception_counts
            .insert("missing_payment".to_string(), 2);
        let plural = finding_points(&data).join(" ");
        assert!(plural.contains("2 invoice-payment pairs were matched"));
        assert!(plural.contains("2 payments (MYR 0.00) remain unmatched"));
        assert!(plural.contains("2 exception findings require review"));
        assert!(plural.contains("2 discrepancies"));

        let mut payments = sample_data(ReportType::UnmatchedPayments, vec![sample_row(1)]);
        payments.unmatched_payment_count = 1;
        payments.unmatched_payment_amount = Decimal::new(520000, 2);
        assert!(finding_points(&payments)
            .join(" ")
            .contains("1 payment totalling MYR 5,200.00 has"));
    }

    #[test]
    fn long_unbroken_references_wrap_inside_their_columns() {
        let data = sample_data(ReportType::Exceptions, vec![sample_row(1)]);
        let report = PdfReport::new(&data).expect("PDF");
        let lines = report.wrap_text(
            "INV-2026-EXTREMELY-LONG-REFERENCE-00000001",
            30.0,
            TABLE_FONT_SIZE,
            FontKind::Mono,
            3,
        );
        assert!(lines.len() > 1);
        assert!(lines
            .iter()
            .all(|line| report.text_width(line, TABLE_FONT_SIZE, FontKind::Mono) <= 30.01));
    }

    #[test]
    fn narrow_table_headers_wrap_within_their_columns() {
        let data = sample_data(ReportType::Duplicates, vec![sample_row(1)]);
        let report = PdfReport::new(&data).expect("PDF");
        let columns = transaction_columns(ReportType::Duplicates, report.content_width());
        let lines = report.table_header_lines(&columns);
        for (column, column_lines) in columns.iter().zip(lines.iter()) {
            for line in column_lines {
                assert!(
                    report.text_width(line, 7.0, FontKind::Bold)
                        <= column.width - TABLE_CELL_PADDING * 2.0 + 0.01,
                    "header overflow: {line:?} in {}",
                    column.label
                );
            }
        }
        assert!(report.table_header_height(&columns) > TABLE_HEADER_HEIGHT);
    }

    #[test]
    fn every_report_type_renders_as_pdf() {
        for report_type in [
            ReportType::Summary,
            ReportType::Matched,
            ReportType::UnmatchedInvoices,
            ReportType::UnmatchedPayments,
            ReportType::AmountDiscrepancies,
            ReportType::Duplicates,
            ReportType::Exceptions,
        ] {
            let bytes = render_pdf(&sample_data(report_type, vec![sample_row(1)]))
                .unwrap_or_else(|error| panic!("{report_type:?}: {error:?}"));
            assert!(bytes.starts_with(b"%PDF"));
            let facts = inspect_pdf(&bytes);
            assert!(facts.pages >= 1, "{report_type:?}");
            assert_eq!(
                facts.landscape,
                report_type != ReportType::Summary,
                "{report_type:?}"
            );
        }
    }

    #[test]
    fn large_reports_paginate_and_repeat_the_table_header() {
        let rows = (1..=80).map(sample_row).collect::<Vec<_>>();
        let bytes = render_pdf(&sample_data(ReportType::Matched, rows)).expect("large PDF");
        let facts = inspect_pdf(&bytes);
        assert!(facts.pages > 1);
    }

    #[test]
    fn empty_transaction_reports_still_render() {
        for report_type in [
            ReportType::Summary,
            ReportType::Matched,
            ReportType::UnmatchedInvoices,
            ReportType::UnmatchedPayments,
            ReportType::AmountDiscrepancies,
            ReportType::Duplicates,
            ReportType::Exceptions,
        ] {
            let bytes = render_pdf(&sample_data(report_type, vec![]))
                .unwrap_or_else(|error| panic!("{report_type:?}: {error:?}"));
            let facts = inspect_pdf(&bytes);
            assert!(facts.pages >= 1, "{report_type:?}");
        }
    }

    #[test]
    fn transaction_totals_sum_financial_columns() {
        let data = sample_data(ReportType::Matched, vec![sample_row(1), sample_row(2)]);
        let columns = transaction_columns(ReportType::Matched, 265.0);
        let totals = transaction_totals(&data, &columns).expect("totals");
        assert_eq!(totals[0], "Total");
        let amount = columns
            .iter()
            .position(|column| column.key == ColumnKey::Amount)
            .expect("amount column");
        let payment = columns
            .iter()
            .position(|column| column.key == ColumnKey::PaymentAmount)
            .expect("payment column");
        assert_eq!(totals[amount], "RM 10,400.00");
        assert_eq!(totals[payment], "RM 10,400.00");
    }

    #[test]
    fn long_references_and_suppliers_wrap_without_panicking() {
        let mut row = sample_row(1);
        row.supplier_name = "A Very Long Supplier Name That Must Wrap Across Multiple Lines In The Report Table Sdn Bhd".to_string();
        row.invoice_number = "INV-2026-EXTREMELY-LONG-REFERENCE-00000001".to_string();
        row.payment_reference = "PAY-2026-EXTREMELY-LONG-REFERENCE-00000001".to_string();
        row.exception_reference = "EXC-2026-EXTREMELY-LONG-REFERENCE-00000001".to_string();
        row.explanation = "A long explanation that describes an amount variance and must wrap across the available explanation column without running outside the page boundary or overlapping any adjacent content.".to_string();
        for report_type in [ReportType::Matched, ReportType::Exceptions] {
            let bytes = render_pdf(&sample_data(report_type, vec![row.clone()]))
                .unwrap_or_else(|error| panic!("{report_type:?}: {error:?}"));
            assert!(bytes.starts_with(b"%PDF"));
        }
    }
}
