use std::io::{self, Write};

use crate::models::Comprobante;

#[derive(Debug, Clone, Copy)]
pub enum OutputFormat {
    Json,
    Csv,
    Table,
}

impl std::str::FromStr for OutputFormat {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "json" => Ok(OutputFormat::Json),
            "csv" => Ok(OutputFormat::Csv),
            "table" => Ok(OutputFormat::Table),
            other => Err(format!("Unknown format: {other}. Use json, csv, or table")),
        }
    }
}

pub fn format_json(cfdi: &Comprobante, writer: &mut dyn Write) -> io::Result<()> {
    let json = serde_json::to_string_pretty(cfdi)
        .map_err(io::Error::other)?;
    writeln!(writer, "{json}")
}

pub fn format_csv_header(writer: &mut csv::Writer<impl Write>) -> Result<(), csv::Error> {
    writer.write_record([
        "UUID",
        "Fecha",
        "Tipo",
        "Serie",
        "Folio",
        "EmisorRFC",
        "EmisorNombre",
        "RegimenFiscal",
        "ReceptorRFC",
        "ReceptorNombre",
        "UsoCFDI",
        "SubTotal",
        "Descuento",
        "Total",
        "Moneda",
        "TipoCambio",
        "FormaPago",
        "MetodoPago",
        "IVATrasladado",
        "IVARetenido",
        "ISRRetenido",
        "LugarExpedicion",
    ])
}

pub fn format_csv_row(
    cfdi: &Comprobante,
    writer: &mut csv::Writer<impl Write>,
) -> Result<(), csv::Error> {
    let uuid = cfdi.uuid().unwrap_or("").to_string();
    let iva_trasladado = get_impuesto_trasladado(cfdi, "002");
    let iva_retenido = get_impuesto_retenido(cfdi, "002");
    let isr_retenido = get_impuesto_retenido(cfdi, "001");

    writer.write_record([
        &uuid,
        &cfdi.fecha,
        &cfdi.tipo_de_comprobante,
        cfdi.serie.as_deref().unwrap_or(""),
        cfdi.folio.as_deref().unwrap_or(""),
        &cfdi.emisor.rfc,
        cfdi.emisor.nombre.as_deref().unwrap_or(""),
        &cfdi.emisor.regimen_fiscal,
        &cfdi.receptor.rfc,
        cfdi.receptor.nombre.as_deref().unwrap_or(""),
        &cfdi.receptor.uso_cfdi,
        &cfdi.sub_total,
        cfdi.descuento.as_deref().unwrap_or("0"),
        &cfdi.total,
        &cfdi.moneda,
        cfdi.tipo_cambio.as_deref().unwrap_or(""),
        cfdi.forma_pago.as_deref().unwrap_or(""),
        cfdi.metodo_pago.as_deref().unwrap_or(""),
        &iva_trasladado,
        &iva_retenido,
        &isr_retenido,
        &cfdi.lugar_expedicion,
    ])
}

pub fn format_table(cfdi: &Comprobante, writer: &mut dyn Write) -> io::Result<()> {
    use colored::Colorize;

    let uuid = cfdi.uuid().unwrap_or("N/A");
    let tipo = cfdi.tipo_comprobante_str();

    writeln!(writer, "{}", "=".repeat(60).dimmed())?;
    writeln!(writer, "  {} {}", "UUID:".bold(), uuid.cyan())?;
    writeln!(
        writer,
        "  {} {}  {} {}  {} {}",
        "Fecha:".bold(),
        cfdi.fecha,
        "Tipo:".bold(),
        tipo,
        "Moneda:".bold(),
        cfdi.moneda
    )?;
    if let Some(ref serie) = cfdi.serie {
        write!(writer, "  {} {}", "Serie:".bold(), serie)?;
        if let Some(ref folio) = cfdi.folio {
            write!(writer, "  {} {}", "Folio:".bold(), folio)?;
        }
        writeln!(writer)?;
    }
    writeln!(writer)?;

    writeln!(writer, "  {}", "EMISOR".bold().green())?;
    writeln!(writer, "    RFC:    {}", cfdi.emisor.rfc)?;
    if let Some(ref nombre) = cfdi.emisor.nombre {
        writeln!(writer, "    Nombre: {nombre}")?;
    }
    writeln!(writer, "    Regimen: {}", cfdi.emisor.regimen_fiscal)?;
    writeln!(writer)?;

    writeln!(writer, "  {}", "RECEPTOR".bold().blue())?;
    writeln!(writer, "    RFC:    {}", cfdi.receptor.rfc)?;
    if let Some(ref nombre) = cfdi.receptor.nombre {
        writeln!(writer, "    Nombre: {nombre}")?;
    }
    writeln!(writer, "    UsoCFDI: {}", cfdi.receptor.uso_cfdi)?;
    writeln!(writer)?;

    writeln!(writer, "  {}", "CONCEPTOS".bold().yellow())?;
    for (i, c) in cfdi.conceptos.iter().enumerate() {
        writeln!(
            writer,
            "    {}. {} (x{}) ${} = ${}",
            i + 1,
            c.descripcion,
            c.cantidad,
            c.valor_unitario,
            c.importe
        )?;
    }
    writeln!(writer)?;

    writeln!(writer, "  {}", "TOTALES".bold().magenta())?;
    writeln!(writer, "    SubTotal: ${}", cfdi.sub_total)?;
    if let Some(ref desc) = cfdi.descuento {
        writeln!(writer, "    Descuento: ${desc}")?;
    }
    if let Some(ref imp) = cfdi.impuestos {
        if let Some(ref t) = imp.total_impuestos_trasladados {
            writeln!(writer, "    IVA Trasladado: ${t}")?;
        }
        if let Some(ref t) = imp.total_impuestos_retenidos {
            writeln!(writer, "    Impuestos Retenidos: ${t}")?;
        }
    }
    writeln!(writer, "    {} ${}", "Total:".bold(), cfdi.total.bold())?;
    writeln!(writer, "{}", "=".repeat(60).dimmed())?;

    Ok(())
}

fn get_impuesto_trasladado(cfdi: &Comprobante, codigo: &str) -> String {
    cfdi.impuestos
        .as_ref()
        .map(|imp| {
            imp.traslados
                .iter()
                .filter(|t| t.impuesto == codigo)
                .filter_map(|t| t.importe.as_deref())
                .next()
                .unwrap_or("0")
                .to_string()
        })
        .unwrap_or_else(|| "0".to_string())
}

fn get_impuesto_retenido(cfdi: &Comprobante, codigo: &str) -> String {
    cfdi.impuestos
        .as_ref()
        .map(|imp| {
            imp.retenciones
                .iter()
                .filter(|r| r.impuesto == codigo)
                .map(|r| r.importe.as_str())
                .next()
                .unwrap_or("0")
                .to_string()
        })
        .unwrap_or_else(|| "0".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_str;

    fn sample_cfdi_xml() -> &'static str {
        r#"<?xml version="1.0" encoding="utf-8"?>
<cfdi:Comprobante xmlns:cfdi="http://www.sat.gob.mx/cfd/4" xmlns:tfd="http://www.sat.gob.mx/TimbreFiscalDigital" Version="4.0" Fecha="2024-01-15T10:30:00" Sello="abc" NoCertificado="001" Certificado="CERT" SubTotal="1000.00" Total="1160.00" TipoDeComprobante="I" Moneda="MXN" LugarExpedicion="44100">
  <cfdi:Emisor Rfc="AAA010101AAA" Nombre="Test" RegimenFiscal="601"/>
  <cfdi:Receptor Rfc="BBB020202BBB" Nombre="Cliente" UsoCFDI="G03"/>
  <cfdi:Conceptos>
    <cfdi:Concepto ClaveProdServ="84111506" Cantidad="1" ClaveUnidad="E48" Descripcion="Servicio" ValorUnitario="1000.00" Importe="1000.00" ObjetoImp="02"/>
  </cfdi:Conceptos>
</cfdi:Comprobante>"#
    }

    #[test]
    fn test_format_json() {
        let cfdi = parse_str(sample_cfdi_xml()).unwrap();
        let mut buf = Vec::new();
        format_json(&cfdi, &mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("AAA010101AAA"));
        assert!(output.contains("1160.00"));
    }

    #[test]
    fn test_format_csv() {
        let cfdi = parse_str(sample_cfdi_xml()).unwrap();
        let mut wtr = csv::Writer::from_writer(Vec::new());
        format_csv_header(&mut wtr).unwrap();
        format_csv_row(&cfdi, &mut wtr).unwrap();
        let data = String::from_utf8(wtr.into_inner().unwrap()).unwrap();
        assert!(data.contains("AAA010101AAA"));
        assert!(data.contains("1160.00"));
    }
}
