use crate::models::Comprobante;

#[derive(Debug)]
pub struct ValidationResult {
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn validate(cfdi: &Comprobante) -> ValidationResult {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    // Version check
    if cfdi.version != "4.0" && cfdi.version != "3.3" {
        errors.push(format!("Version no soportada: {}", cfdi.version));
    }

    // Required fields
    if cfdi.fecha.is_empty() {
        errors.push("Fecha es requerida".to_string());
    }
    if cfdi.sub_total.is_empty() {
        errors.push("SubTotal es requerido".to_string());
    }
    if cfdi.total.is_empty() {
        errors.push("Total es requerido".to_string());
    }
    if cfdi.tipo_de_comprobante.is_empty() {
        errors.push("TipoDeComprobante es requerido".to_string());
    }
    if cfdi.lugar_expedicion.is_empty() {
        errors.push("LugarExpedicion es requerido".to_string());
    }
    if cfdi.sello.is_empty() {
        errors.push("Sello digital es requerido".to_string());
    }
    if cfdi.certificado.is_empty() {
        errors.push("Certificado es requerido".to_string());
    }
    if cfdi.no_certificado.is_empty() {
        errors.push("NoCertificado es requerido".to_string());
    }

    // Emisor
    if cfdi.emisor.rfc.is_empty() {
        errors.push("Emisor RFC es requerido".to_string());
    } else if !is_valid_rfc(&cfdi.emisor.rfc) {
        errors.push(format!("Emisor RFC invalido: {}", cfdi.emisor.rfc));
    }
    if cfdi.emisor.regimen_fiscal.is_empty() {
        errors.push("Emisor RegimenFiscal es requerido".to_string());
    }

    // Receptor
    if cfdi.receptor.rfc.is_empty() {
        errors.push("Receptor RFC es requerido".to_string());
    } else if !is_valid_rfc(&cfdi.receptor.rfc) {
        warnings.push(format!(
            "Receptor RFC podria ser invalido: {}",
            cfdi.receptor.rfc
        ));
    }
    if cfdi.receptor.uso_cfdi.is_empty() {
        errors.push("Receptor UsoCFDI es requerido".to_string());
    }

    // Conceptos
    if cfdi.conceptos.is_empty() {
        errors.push("Debe tener al menos un Concepto".to_string());
    }
    for (i, concepto) in cfdi.conceptos.iter().enumerate() {
        let prefix = format!("Concepto[{}]", i + 1);
        if concepto.clave_prod_serv.is_empty() {
            errors.push(format!("{prefix}: ClaveProdServ es requerido"));
        }
        if concepto.cantidad.is_empty() {
            errors.push(format!("{prefix}: Cantidad es requerida"));
        }
        if concepto.descripcion.is_empty() {
            errors.push(format!("{prefix}: Descripcion es requerida"));
        }
        if concepto.valor_unitario.is_empty() {
            errors.push(format!("{prefix}: ValorUnitario es requerido"));
        }
        if concepto.importe.is_empty() {
            errors.push(format!("{prefix}: Importe es requerido"));
        }
    }

    // Total arithmetic check
    if let (Ok(sub), Ok(total)) = (
        cfdi.sub_total.parse::<f64>(),
        cfdi.total.parse::<f64>(),
    ) {
        let descuento: f64 = cfdi
            .descuento
            .as_deref()
            .and_then(|d| d.parse().ok())
            .unwrap_or(0.0);
        let trasladados: f64 = cfdi
            .impuestos
            .as_ref()
            .and_then(|i| i.total_impuestos_trasladados.as_deref())
            .and_then(|t| t.parse().ok())
            .unwrap_or(0.0);
        let retenidos: f64 = cfdi
            .impuestos
            .as_ref()
            .and_then(|i| i.total_impuestos_retenidos.as_deref())
            .and_then(|t| t.parse().ok())
            .unwrap_or(0.0);

        let expected = sub - descuento + trasladados - retenidos;
        if (expected - total).abs() > 0.01 {
            warnings.push(format!(
                "Total ({total}) no coincide con calculo esperado ({expected:.2}): SubTotal({sub}) - Descuento({descuento}) + Trasladados({trasladados}) - Retenidos({retenidos})"
            ));
        }
    }

    // Timbre fiscal
    if cfdi.uuid().is_none() {
        warnings.push("No tiene TimbreFiscalDigital (UUID)".to_string());
    }

    // TipoDeComprobante valid values
    if !["I", "E", "T", "P", "N"].contains(&cfdi.tipo_de_comprobante.as_str()) {
        errors.push(format!(
            "TipoDeComprobante invalido: {}",
            cfdi.tipo_de_comprobante
        ));
    }

    ValidationResult {
        valid: errors.is_empty(),
        errors,
        warnings,
    }
}

fn is_valid_rfc(rfc: &str) -> bool {
    let len = rfc.len();
    // Persona moral: 12 chars, persona fisica: 13 chars
    // Generic receptor: XAXX010101000, foreign: XEXX010101000
    (len == 12 || len == 13) && rfc.chars().all(|c| c.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_str;

    fn valid_cfdi_xml() -> &'static str {
        r#"<?xml version="1.0" encoding="utf-8"?>
<cfdi:Comprobante xmlns:cfdi="http://www.sat.gob.mx/cfd/4" xmlns:tfd="http://www.sat.gob.mx/TimbreFiscalDigital" Version="4.0" Fecha="2024-01-15T10:30:00" Sello="abc123" NoCertificado="00001000000504465028" Certificado="CERT123" SubTotal="1000.00" Total="1160.00" TipoDeComprobante="I" FormaPago="03" Moneda="MXN" LugarExpedicion="44100">
  <cfdi:Emisor Rfc="AAA010101AAA" Nombre="Test" RegimenFiscal="601"/>
  <cfdi:Receptor Rfc="BBB020202BBB" Nombre="Cliente" UsoCFDI="G03"/>
  <cfdi:Conceptos>
    <cfdi:Concepto ClaveProdServ="84111506" Cantidad="1" ClaveUnidad="E48" Descripcion="Servicio" ValorUnitario="1000.00" Importe="1000.00" ObjetoImp="02"/>
  </cfdi:Conceptos>
  <cfdi:Impuestos TotalImpuestosTrasladados="160.00">
    <cfdi:Traslados>
      <cfdi:Traslado Base="1000.00" Impuesto="002" TipoFactor="Tasa" TasaOCuota="0.160000" Importe="160.00"/>
    </cfdi:Traslados>
  </cfdi:Impuestos>
  <cfdi:Complemento>
    <tfd:TimbreFiscalDigital UUID="6128396F-0000-1111-2222-333344445555" FechaTimbrado="2024-01-15T10:31:00" SelloCFD="abc123" NoCertificadoSAT="001" SelloSAT="xyz"/>
  </cfdi:Complemento>
</cfdi:Comprobante>"#
    }

    #[test]
    fn test_valid_cfdi() {
        let cfdi = parse_str(valid_cfdi_xml()).unwrap();
        let result = validate(&cfdi);
        assert!(result.valid, "Errors: {:?}", result.errors);
    }

    #[test]
    fn test_rfc_validation() {
        assert!(is_valid_rfc("AAA010101AAA")); // moral 12
        assert!(is_valid_rfc("AABB010101CCC")); // fisica 13 (hypothetical)
        assert!(!is_valid_rfc("SHORT"));
        assert!(!is_valid_rfc("AAA-010101-AAA")); // has dashes
    }
}
