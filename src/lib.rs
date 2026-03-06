pub mod models;
pub mod parser;
pub mod validator;

#[cfg(feature = "cli")]
pub mod bulk;
#[cfg(feature = "cli")]
pub mod formatter;

// WASM bindings
#[cfg(feature = "wasm")]
mod wasm {
    use wasm_bindgen::prelude::*;

    use crate::parser;
    use crate::validator;

    /// Parse a CFDI XML string and return JSON.
    #[wasm_bindgen(js_name = "parseCfdi")]
    pub fn parse_cfdi(xml: &str) -> Result<String, JsValue> {
        let cfdi = parser::parse_str(xml).map_err(|e| JsValue::from_str(&e.to_string()))?;
        serde_json::to_string(&cfdi).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Parse a CFDI XML string and return pretty-printed JSON.
    #[wasm_bindgen(js_name = "parseCfdiPretty")]
    pub fn parse_cfdi_pretty(xml: &str) -> Result<String, JsValue> {
        let cfdi = parser::parse_str(xml).map_err(|e| JsValue::from_str(&e.to_string()))?;
        serde_json::to_string_pretty(&cfdi).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Validate a CFDI XML string. Returns JSON with {valid, errors, warnings}.
    #[wasm_bindgen(js_name = "validateCfdi")]
    pub fn validate_cfdi(xml: &str) -> Result<String, JsValue> {
        let cfdi = parser::parse_str(xml).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let result = validator::validate(&cfdi);

        let output = serde_json::json!({
            "valid": result.valid,
            "errors": result.errors,
            "warnings": result.warnings,
        });

        serde_json::to_string(&output).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Quick info extraction: returns JSON with uuid, fecha, tipo, emisor, receptor, total.
    #[wasm_bindgen(js_name = "infoCfdi")]
    pub fn info_cfdi(xml: &str) -> Result<String, JsValue> {
        let cfdi = parser::parse_str(xml).map_err(|e| JsValue::from_str(&e.to_string()))?;

        let output = serde_json::json!({
            "uuid": cfdi.uuid(),
            "fecha": cfdi.fecha,
            "tipo": cfdi.tipo_de_comprobante,
            "tipoDescripcion": cfdi.tipo_comprobante_str(),
            "serie": cfdi.serie,
            "folio": cfdi.folio,
            "emisorRfc": cfdi.emisor.rfc,
            "emisorNombre": cfdi.emisor.nombre,
            "receptorRfc": cfdi.receptor.rfc,
            "receptorNombre": cfdi.receptor.nombre,
            "subTotal": cfdi.sub_total,
            "total": cfdi.total,
            "moneda": cfdi.moneda,
        });

        serde_json::to_string(&output).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Parse multiple CFDI XMLs at once. Input: JSON array of XML strings. Returns JSON array of results.
    #[wasm_bindgen(js_name = "parseCfdiBulk")]
    pub fn parse_cfdi_bulk(xmls_json: &str) -> Result<String, JsValue> {
        let xmls: Vec<String> =
            serde_json::from_str(xmls_json).map_err(|e| JsValue::from_str(&e.to_string()))?;

        let results: Vec<serde_json::Value> = xmls
            .iter()
            .map(|xml| match parser::parse_str(xml) {
                Ok(cfdi) => serde_json::json!({
                    "ok": true,
                    "data": cfdi,
                }),
                Err(e) => serde_json::json!({
                    "ok": false,
                    "error": e.to_string(),
                }),
            })
            .collect();

        serde_json::to_string(&results).map_err(|e| JsValue::from_str(&e.to_string()))
    }
}
