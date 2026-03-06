use std::fs;
use std::path::Path;

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::models::*;

#[derive(Debug)]
pub enum ParseError {
    Io(std::io::Error),
    Xml(quick_xml::Error),
    NotCfdi(String),
    MissingField(String),
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::Io(e) => write!(f, "IO error: {e}"),
            ParseError::Xml(e) => write!(f, "XML error: {e}"),
            ParseError::NotCfdi(msg) => write!(f, "Not a valid CFDI: {msg}"),
            ParseError::MissingField(field) => write!(f, "Missing required field: {field}"),
        }
    }
}

impl std::error::Error for ParseError {}

impl From<std::io::Error> for ParseError {
    fn from(e: std::io::Error) -> Self {
        ParseError::Io(e)
    }
}

impl From<quick_xml::Error> for ParseError {
    fn from(e: quick_xml::Error) -> Self {
        ParseError::Xml(e)
    }
}

/// Extract attributes as Vec<(String, String)> from a BytesStart event.
fn extract_attrs(e: &quick_xml::events::BytesStart<'_>) -> Vec<(String, String)> {
    e.attributes()
        .flatten()
        .map(|attr| {
            let local = attr.key.local_name();
            let key = std::str::from_utf8(local.as_ref())
                .unwrap_or("")
                .to_string();
            let val = attr.unescape_value().unwrap_or_default().to_string();
            (key, val)
        })
        .collect()
}

/// Get local element name from a BytesStart.
fn local_name(e: &quick_xml::events::BytesStart<'_>) -> String {
    let ln = e.local_name();
    std::str::from_utf8(ln.as_ref()).unwrap_or("").to_string()
}

/// Get local element name from a BytesEnd.
fn local_name_end(e: &quick_xml::events::BytesEnd<'_>) -> String {
    let ln = e.local_name();
    std::str::from_utf8(ln.as_ref()).unwrap_or("").to_string()
}

/// Find attribute value by key.
fn attr_val(attrs: &[(String, String)], key: &str) -> Option<String> {
    attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

fn attr_val_or(attrs: &[(String, String)], key: &str, default: &str) -> String {
    attr_val(attrs, key).unwrap_or_else(|| default.to_string())
}

pub fn parse_file(path: &Path) -> Result<Comprobante, ParseError> {
    let xml = fs::read_to_string(path)?;
    parse_str(&xml)
}

pub fn parse_str(xml: &str) -> Result<Comprobante, ParseError> {
    let mut reader = Reader::from_str(xml);

    let mut comprobante_attrs: Option<Vec<(String, String)>> = None;
    let mut emisor: Option<Emisor> = None;
    let mut receptor: Option<Receptor> = None;
    let mut conceptos: Vec<Concepto> = Vec::new();
    let mut current_concepto_attrs: Option<Vec<(String, String)>> = None;
    let mut concepto_traslados: Vec<Traslado> = Vec::new();
    let mut concepto_retenciones: Vec<Retencion> = Vec::new();
    let mut impuestos_attrs: Option<Vec<(String, String)>> = None;
    let mut global_traslados: Vec<Traslado> = Vec::new();
    let mut global_retenciones: Vec<Retencion> = Vec::new();
    let mut timbre: Option<TimbreFiscalDigital> = None;

    let mut in_conceptos = false;
    let mut in_concepto_impuestos = false;
    let mut in_impuestos_global = false;
    let mut in_complemento = false;

    loop {
        let event = reader.read_event();
        let (is_empty, event_ref) = match &event {
            Ok(Event::Empty(_)) => (true, &event),
            _ => (false, &event),
        };
        let _ = event_ref;

        match event {
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                let name = local_name(e);
                let attrs = extract_attrs(e);

                match name.as_str() {
                    "Comprobante" => {
                        if let Some(v) = attr_val(&attrs, "Version") {
                            if v != "4.0" && v != "3.3" {
                                return Err(ParseError::NotCfdi(format!(
                                    "Unsupported CFDI version: {v}"
                                )));
                            }
                        }
                        comprobante_attrs = Some(attrs);
                    }
                    "Emisor" => {
                        emisor = Some(Emisor {
                            rfc: attr_val_or(&attrs, "Rfc", ""),
                            nombre: attr_val(&attrs, "Nombre"),
                            regimen_fiscal: attr_val_or(&attrs, "RegimenFiscal", ""),
                        });
                    }
                    "Receptor" => {
                        receptor = Some(Receptor {
                            rfc: attr_val_or(&attrs, "Rfc", ""),
                            nombre: attr_val(&attrs, "Nombre"),
                            uso_cfdi: attr_val_or(&attrs, "UsoCFDI", ""),
                            domicilio_fiscal_receptor: attr_val(&attrs, "DomicilioFiscalReceptor"),
                            regimen_fiscal_receptor: attr_val(&attrs, "RegimenFiscalReceptor"),
                        });
                    }
                    "Conceptos" => {
                        in_conceptos = true;
                    }
                    "Concepto" if in_conceptos => {
                        if is_empty {
                            // Self-closing <Concepto .../> — push immediately
                            conceptos.push(Concepto {
                                clave_prod_serv: attr_val_or(&attrs, "ClaveProdServ", ""),
                                cantidad: attr_val_or(&attrs, "Cantidad", ""),
                                clave_unidad: attr_val_or(&attrs, "ClaveUnidad", ""),
                                unidad: attr_val(&attrs, "Unidad"),
                                descripcion: attr_val_or(&attrs, "Descripcion", ""),
                                valor_unitario: attr_val_or(&attrs, "ValorUnitario", ""),
                                importe: attr_val_or(&attrs, "Importe", ""),
                                descuento: attr_val(&attrs, "Descuento"),
                                objeto_imp: attr_val(&attrs, "ObjetoImp"),
                                impuestos: None,
                            });
                        } else {
                            current_concepto_attrs = Some(attrs);
                            concepto_traslados.clear();
                            concepto_retenciones.clear();
                        }
                    }
                    "Impuestos" if current_concepto_attrs.is_some() && in_conceptos => {
                        in_concepto_impuestos = true;
                    }
                    "Impuestos" if !in_conceptos => {
                        impuestos_attrs = Some(attrs);
                        in_impuestos_global = true;
                        global_traslados.clear();
                        global_retenciones.clear();
                    }
                    "Traslado" => {
                        let t = Traslado {
                            base: attr_val_or(&attrs, "Base", ""),
                            impuesto: attr_val_or(&attrs, "Impuesto", ""),
                            tipo_factor: attr_val_or(&attrs, "TipoFactor", ""),
                            tasa_o_cuota: attr_val(&attrs, "TasaOCuota"),
                            importe: attr_val(&attrs, "Importe"),
                        };
                        if in_concepto_impuestos {
                            concepto_traslados.push(t);
                        } else if in_impuestos_global {
                            global_traslados.push(t);
                        }
                    }
                    "Retencion" => {
                        let r = Retencion {
                            base: attr_val(&attrs, "Base"),
                            impuesto: attr_val_or(&attrs, "Impuesto", ""),
                            tipo_factor: attr_val(&attrs, "TipoFactor"),
                            tasa_o_cuota: attr_val(&attrs, "TasaOCuota"),
                            importe: attr_val_or(&attrs, "Importe", ""),
                        };
                        if in_concepto_impuestos {
                            concepto_retenciones.push(r);
                        } else if in_impuestos_global {
                            global_retenciones.push(r);
                        }
                    }
                    "Complemento" => {
                        in_complemento = true;
                    }
                    "TimbreFiscalDigital" if in_complemento => {
                        timbre = Some(TimbreFiscalDigital {
                            uuid: attr_val_or(&attrs, "UUID", ""),
                            fecha_timbrado: attr_val_or(&attrs, "FechaTimbrado", ""),
                            rfc_prov_certif: attr_val(&attrs, "RfcProvCertif"),
                            sello_cfd: attr_val_or(&attrs, "SelloCFD", ""),
                            no_certificado_sat: attr_val_or(&attrs, "NoCertificadoSAT", ""),
                            sello_sat: attr_val_or(&attrs, "SelloSAT", ""),
                        });
                    }
                    _ => {}
                }
            }
            Ok(Event::End(ref e)) => {
                let name = local_name_end(e);
                match name.as_str() {
                    "Conceptos" => in_conceptos = false,
                    "Concepto" if current_concepto_attrs.is_some() => {
                        if let Some(ca) = current_concepto_attrs.take() {
                            let imp = if concepto_traslados.is_empty()
                                && concepto_retenciones.is_empty()
                            {
                                None
                            } else {
                                Some(ConceptoImpuestos {
                                    traslados: std::mem::take(&mut concepto_traslados),
                                    retenciones: std::mem::take(&mut concepto_retenciones),
                                })
                            };
                            conceptos.push(Concepto {
                                clave_prod_serv: attr_val_or(&ca, "ClaveProdServ", ""),
                                cantidad: attr_val_or(&ca, "Cantidad", ""),
                                clave_unidad: attr_val_or(&ca, "ClaveUnidad", ""),
                                unidad: attr_val(&ca, "Unidad"),
                                descripcion: attr_val_or(&ca, "Descripcion", ""),
                                valor_unitario: attr_val_or(&ca, "ValorUnitario", ""),
                                importe: attr_val_or(&ca, "Importe", ""),
                                descuento: attr_val(&ca, "Descuento"),
                                objeto_imp: attr_val(&ca, "ObjetoImp"),
                                impuestos: imp,
                            });
                        }
                        in_concepto_impuestos = false;
                    }
                    "Impuestos" if in_concepto_impuestos => in_concepto_impuestos = false,
                    "Impuestos" if in_impuestos_global => in_impuestos_global = false,
                    "Complemento" => in_complemento = false,
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ParseError::Xml(e)),
            _ => {}
        }
    }

    let ca = comprobante_attrs
        .ok_or_else(|| ParseError::NotCfdi("No Comprobante element found".to_string()))?;
    let emisor = emisor.ok_or_else(|| ParseError::MissingField("Emisor".to_string()))?;
    let receptor = receptor.ok_or_else(|| ParseError::MissingField("Receptor".to_string()))?;

    let impuestos = impuestos_attrs.map(|ia| Impuestos {
        total_impuestos_trasladados: attr_val(&ia, "TotalImpuestosTrasladados"),
        total_impuestos_retenidos: attr_val(&ia, "TotalImpuestosRetenidos"),
        traslados: global_traslados,
        retenciones: global_retenciones,
    });

    let complemento = timbre.map(|t| Complemento {
        timbre_fiscal: Some(t),
    });

    Ok(Comprobante {
        version: attr_val_or(&ca, "Version", ""),
        serie: attr_val(&ca, "Serie"),
        folio: attr_val(&ca, "Folio"),
        fecha: attr_val_or(&ca, "Fecha", ""),
        sello: attr_val_or(&ca, "Sello", ""),
        no_certificado: attr_val_or(&ca, "NoCertificado", ""),
        certificado: attr_val_or(&ca, "Certificado", ""),
        forma_pago: attr_val(&ca, "FormaPago"),
        condiciones_de_pago: attr_val(&ca, "CondicionesDePago"),
        sub_total: attr_val_or(&ca, "SubTotal", ""),
        descuento: attr_val(&ca, "Descuento"),
        moneda: attr_val_or(&ca, "Moneda", "MXN"),
        tipo_cambio: attr_val(&ca, "TipoCambio"),
        total: attr_val_or(&ca, "Total", ""),
        tipo_de_comprobante: attr_val_or(&ca, "TipoDeComprobante", ""),
        metodo_pago: attr_val(&ca, "MetodoPago"),
        lugar_expedicion: attr_val_or(&ca, "LugarExpedicion", ""),
        exportacion: attr_val(&ca, "Exportacion"),
        emisor,
        receptor,
        conceptos,
        impuestos,
        complemento,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_cfdi() -> &'static str {
        r#"<?xml version="1.0" encoding="utf-8"?>
<cfdi:Comprobante xmlns:cfdi="http://www.sat.gob.mx/cfd/4" xmlns:tfd="http://www.sat.gob.mx/TimbreFiscalDigital" Version="4.0" Serie="A" Folio="123" Fecha="2024-01-15T10:30:00" Sello="abc123" NoCertificado="00001000000504465028" Certificado="CERT123" SubTotal="1000.00" Total="1160.00" TipoDeComprobante="I" MetodoPago="PUE" FormaPago="03" Moneda="MXN" LugarExpedicion="44100">
  <cfdi:Emisor Rfc="AAA010101AAA" Nombre="Empresa Test SA de CV" RegimenFiscal="601"/>
  <cfdi:Receptor Rfc="BBB020202BBB" Nombre="Cliente Test" UsoCFDI="G03" DomicilioFiscalReceptor="44100" RegimenFiscalReceptor="616"/>
  <cfdi:Conceptos>
    <cfdi:Concepto ClaveProdServ="84111506" Cantidad="1" ClaveUnidad="E48" Unidad="Servicio" Descripcion="Consultoria" ValorUnitario="1000.00" Importe="1000.00" ObjetoImp="02">
      <cfdi:Impuestos>
        <cfdi:Traslados>
          <cfdi:Traslado Base="1000.00" Impuesto="002" TipoFactor="Tasa" TasaOCuota="0.160000" Importe="160.00"/>
        </cfdi:Traslados>
      </cfdi:Impuestos>
    </cfdi:Concepto>
  </cfdi:Conceptos>
  <cfdi:Impuestos TotalImpuestosTrasladados="160.00">
    <cfdi:Traslados>
      <cfdi:Traslado Base="1000.00" Impuesto="002" TipoFactor="Tasa" TasaOCuota="0.160000" Importe="160.00"/>
    </cfdi:Traslados>
  </cfdi:Impuestos>
  <cfdi:Complemento>
    <tfd:TimbreFiscalDigital UUID="6128396F-0000-1111-2222-333344445555" FechaTimbrado="2024-01-15T10:31:00" RfcProvCertif="SAT970701NN3" SelloCFD="abc123" NoCertificadoSAT="00001000000504465028" SelloSAT="xyz789"/>
  </cfdi:Complemento>
</cfdi:Comprobante>"#
    }

    #[test]
    fn test_parse_basic_cfdi() {
        let cfdi = parse_str(sample_cfdi()).unwrap();
        assert_eq!(cfdi.version, "4.0");
        assert_eq!(cfdi.serie.as_deref(), Some("A"));
        assert_eq!(cfdi.folio.as_deref(), Some("123"));
        assert_eq!(cfdi.total, "1160.00");
        assert_eq!(cfdi.sub_total, "1000.00");
        assert_eq!(cfdi.tipo_de_comprobante, "I");
        assert_eq!(cfdi.moneda, "MXN");
    }

    #[test]
    fn test_parse_emisor() {
        let cfdi = parse_str(sample_cfdi()).unwrap();
        assert_eq!(cfdi.emisor.rfc, "AAA010101AAA");
        assert_eq!(cfdi.emisor.nombre.as_deref(), Some("Empresa Test SA de CV"));
        assert_eq!(cfdi.emisor.regimen_fiscal, "601");
    }

    #[test]
    fn test_parse_receptor() {
        let cfdi = parse_str(sample_cfdi()).unwrap();
        assert_eq!(cfdi.receptor.rfc, "BBB020202BBB");
        assert_eq!(cfdi.receptor.uso_cfdi, "G03");
    }

    #[test]
    fn test_parse_conceptos() {
        let cfdi = parse_str(sample_cfdi()).unwrap();
        assert_eq!(cfdi.conceptos.len(), 1);
        let c = &cfdi.conceptos[0];
        assert_eq!(c.descripcion, "Consultoria");
        assert_eq!(c.valor_unitario, "1000.00");
        assert_eq!(c.cantidad, "1");
    }

    #[test]
    fn test_parse_impuestos() {
        let cfdi = parse_str(sample_cfdi()).unwrap();
        let imp = cfdi.impuestos.as_ref().unwrap();
        assert_eq!(imp.total_impuestos_trasladados.as_deref(), Some("160.00"));
        assert_eq!(imp.traslados.len(), 1);
        assert_eq!(imp.traslados[0].importe.as_deref(), Some("160.00"));
    }

    #[test]
    fn test_parse_timbre() {
        let cfdi = parse_str(sample_cfdi()).unwrap();
        assert_eq!(
            cfdi.uuid(),
            Some("6128396F-0000-1111-2222-333344445555")
        );
    }

    #[test]
    fn test_tipo_comprobante_str() {
        let cfdi = parse_str(sample_cfdi()).unwrap();
        assert_eq!(cfdi.tipo_comprobante_str(), "Ingreso");
    }

    #[test]
    fn test_invalid_xml() {
        let result = parse_str("not xml at all");
        assert!(result.is_err());
    }

    #[test]
    fn test_empty_xml() {
        let result = parse_str("<?xml version=\"1.0\"?><root/>");
        assert!(result.is_err());
    }
}
