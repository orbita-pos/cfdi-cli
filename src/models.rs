use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Comprobante {
    pub version: String,
    pub serie: Option<String>,
    pub folio: Option<String>,
    pub fecha: String,
    pub sello: String,
    pub no_certificado: String,
    pub certificado: String,
    pub forma_pago: Option<String>,
    pub condiciones_de_pago: Option<String>,
    pub sub_total: String,
    pub descuento: Option<String>,
    pub moneda: String,
    pub tipo_cambio: Option<String>,
    pub total: String,
    pub tipo_de_comprobante: String,
    pub metodo_pago: Option<String>,
    pub lugar_expedicion: String,
    pub exportacion: Option<String>,
    pub emisor: Emisor,
    pub receptor: Receptor,
    pub conceptos: Vec<Concepto>,
    pub impuestos: Option<Impuestos>,
    pub complemento: Option<Complemento>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Emisor {
    pub rfc: String,
    pub nombre: Option<String>,
    pub regimen_fiscal: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Receptor {
    pub rfc: String,
    pub nombre: Option<String>,
    pub uso_cfdi: String,
    pub domicilio_fiscal_receptor: Option<String>,
    pub regimen_fiscal_receptor: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Concepto {
    pub clave_prod_serv: String,
    pub cantidad: String,
    pub clave_unidad: String,
    pub unidad: Option<String>,
    pub descripcion: String,
    pub valor_unitario: String,
    pub importe: String,
    pub descuento: Option<String>,
    pub objeto_imp: Option<String>,
    pub impuestos: Option<ConceptoImpuestos>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConceptoImpuestos {
    pub traslados: Vec<Traslado>,
    pub retenciones: Vec<Retencion>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Traslado {
    pub base: String,
    pub impuesto: String,
    pub tipo_factor: String,
    pub tasa_o_cuota: Option<String>,
    pub importe: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Retencion {
    pub base: Option<String>,
    pub impuesto: String,
    pub tipo_factor: Option<String>,
    pub tasa_o_cuota: Option<String>,
    pub importe: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Impuestos {
    pub total_impuestos_trasladados: Option<String>,
    pub total_impuestos_retenidos: Option<String>,
    pub traslados: Vec<Traslado>,
    pub retenciones: Vec<Retencion>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Complemento {
    pub timbre_fiscal: Option<TimbreFiscalDigital>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TimbreFiscalDigital {
    pub uuid: String,
    pub fecha_timbrado: String,
    pub rfc_prov_certif: Option<String>,
    pub sello_cfd: String,
    pub no_certificado_sat: String,
    pub sello_sat: String,
}

impl Comprobante {
    pub fn uuid(&self) -> Option<&str> {
        self.complemento
            .as_ref()
            .and_then(|c| c.timbre_fiscal.as_ref())
            .map(|t| t.uuid.as_str())
    }

    pub fn tipo_comprobante_str(&self) -> &str {
        match self.tipo_de_comprobante.as_str() {
            "I" => "Ingreso",
            "E" => "Egreso",
            "T" => "Traslado",
            "P" => "Pago",
            "N" => "Nomina",
            other => other,
        }
    }
}
