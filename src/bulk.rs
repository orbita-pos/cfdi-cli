use std::fs;
use std::io::{self, Write};
use std::path::Path;

use colored::Colorize;

use crate::formatter::{format_csv_header, format_csv_row, format_table, OutputFormat};
use crate::models::Comprobante;
use crate::parser;

pub struct BulkResult {
    pub total: usize,
    pub success: usize,
    pub failed: usize,
    pub errors: Vec<(String, String)>,
}

pub fn process_directory(
    dir: &Path,
    format: OutputFormat,
    output: Option<&Path>,
) -> io::Result<BulkResult> {
    let xml_files = collect_xml_files(dir)?;

    let mut result = BulkResult {
        total: xml_files.len(),
        success: 0,
        failed: 0,
        errors: Vec::new(),
    };

    let cfdis: Vec<(String, Comprobante)> = xml_files
        .iter()
        .filter_map(|path| {
            let filename = path.display().to_string();
            match parser::parse_file(path) {
                Ok(cfdi) => {
                    result.success += 1;
                    Some((filename, cfdi))
                }
                Err(e) => {
                    result.failed += 1;
                    result.errors.push((filename, e.to_string()));
                    None
                }
            }
        })
        .collect();

    let mut writer: Box<dyn Write> = match output {
        Some(path) => Box::new(fs::File::create(path)?),
        None => Box::new(io::stdout().lock()),
    };

    match format {
        OutputFormat::Json => {
            let all: Vec<&Comprobante> = cfdis.iter().map(|(_, c)| c).collect();
            let json = serde_json::to_string_pretty(&all)
                .map_err(io::Error::other)?;
            writeln!(writer, "{json}")?;
        }
        OutputFormat::Csv => {
            let mut csv_wtr = csv::Writer::from_writer(writer);
            format_csv_header(&mut csv_wtr)?;
            for (_, cfdi) in &cfdis {
                format_csv_row(cfdi, &mut csv_wtr)?;
            }
            csv_wtr.flush()?;
        }
        OutputFormat::Table => {
            for (filename, cfdi) in &cfdis {
                writeln!(writer, "  {} {}", "Archivo:".bold(), filename)?;
                format_table(cfdi, &mut writer)?;
                writeln!(writer)?;
            }
        }
    }

    Ok(result)
}

pub fn summary(dir: &Path) -> io::Result<()> {
    let xml_files = collect_xml_files(dir)?;
    let mut total_ingresos: f64 = 0.0;
    let mut total_egresos: f64 = 0.0;
    let mut total_iva: f64 = 0.0;
    let mut count_by_type: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    let mut by_rfc_emisor: std::collections::HashMap<String, f64> =
        std::collections::HashMap::new();
    let mut success = 0usize;
    let mut failed = 0usize;

    for path in &xml_files {
        match parser::parse_file(path) {
            Ok(cfdi) => {
                success += 1;
                let total: f64 = cfdi.total.parse().unwrap_or(0.0);
                let tipo = cfdi.tipo_de_comprobante.clone();

                *count_by_type.entry(tipo.clone()).or_insert(0) += 1;

                match tipo.as_str() {
                    "I" => total_ingresos += total,
                    "E" => total_egresos += total,
                    _ => {}
                }

                if let Some(imp) = &cfdi.impuestos {
                    if let Some(ref t) = imp.total_impuestos_trasladados {
                        total_iva += t.parse::<f64>().unwrap_or(0.0);
                    }
                }

                *by_rfc_emisor.entry(cfdi.emisor.rfc.clone()).or_insert(0.0) += total;
            }
            Err(_) => {
                failed += 1;
            }
        }
    }

    let stdout = io::stdout();
    let mut out = stdout.lock();

    writeln!(out, "\n{}", "RESUMEN DE CFDIS".bold().cyan())?;
    writeln!(out, "{}", "=".repeat(50).dimmed())?;
    writeln!(out, "  Archivos procesados: {success}/{}", xml_files.len())?;
    if failed > 0 {
        writeln!(out, "  {} {failed}", "Errores:".red())?;
    }
    writeln!(out)?;

    writeln!(out, "  {}", "Por tipo:".bold())?;
    for (tipo, count) in &count_by_type {
        let label = match tipo.as_str() {
            "I" => "Ingreso",
            "E" => "Egreso",
            "T" => "Traslado",
            "P" => "Pago",
            "N" => "Nomina",
            other => other,
        };
        writeln!(out, "    {label}: {count}")?;
    }
    writeln!(out)?;

    writeln!(out, "  {}", "Totales:".bold())?;
    writeln!(out, "    {} ${total_ingresos:.2}", "Ingresos:".green())?;
    writeln!(out, "    {} ${total_egresos:.2}", "Egresos:".red())?;
    writeln!(out, "    {} ${total_iva:.2}", "IVA Trasladado:".yellow())?;
    writeln!(
        out,
        "    {} ${:.2}",
        "Neto:".bold(),
        total_ingresos - total_egresos
    )?;
    writeln!(out)?;

    if !by_rfc_emisor.is_empty() {
        writeln!(out, "  {}", "Por RFC Emisor:".bold())?;
        let mut rfcs: Vec<_> = by_rfc_emisor.into_iter().collect();
        rfcs.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        for (rfc, total) in rfcs {
            writeln!(out, "    {rfc}: ${total:.2}")?;
        }
    }

    writeln!(out, "{}", "=".repeat(50).dimmed())?;
    Ok(())
}

fn collect_xml_files(dir: &Path) -> io::Result<Vec<std::path::PathBuf>> {
    let mut files = Vec::new();
    if !dir.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} is not a directory", dir.display()),
        ));
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() {
            if let Some(ext) = path.extension() {
                if ext.eq_ignore_ascii_case("xml") {
                    files.push(path);
                }
            }
        }
    }
    files.sort();
    Ok(files)
}
