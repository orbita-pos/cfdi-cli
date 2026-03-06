use std::path::{Path, PathBuf};
use std::process;

use cfdi_cli::{bulk, formatter, parser, validator};
use clap::{Parser, Subcommand};
use colored::Colorize;

#[derive(Parser)]
#[command(
    name = "cfdi-cli",
    version,
    about = "Parse, validate and convert Mexican CFDI 4.0 electronic invoices"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Parse a CFDI XML file and output as JSON, CSV, or table
    Parse {
        /// Path to the XML file
        file: PathBuf,
        /// Output format: json, csv, table (default: json)
        #[arg(short, long, default_value = "json")]
        output: String,
    },
    /// Validate a CFDI XML file structure and required fields
    Validate {
        /// Path to the XML file
        file: PathBuf,
    },
    /// Process a directory of XML files in bulk
    Bulk {
        /// Path to directory with XML files
        dir: PathBuf,
        /// Output file (default: stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Output format: json, csv, table (default: csv)
        #[arg(short, long, default_value = "csv")]
        format: String,
    },
    /// Show summary of a directory of CFDI files (totals, by RFC, by type)
    Summary {
        /// Path to directory with XML files
        dir: PathBuf,
    },
    /// Show quick metadata of a CFDI file
    Info {
        /// Path to the XML file
        file: PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();

    let result = match cli.command {
        Commands::Parse { file, output } => cmd_parse(&file, &output),
        Commands::Validate { file } => cmd_validate(&file),
        Commands::Bulk { dir, output, format } => cmd_bulk(&dir, output.as_deref(), &format),
        Commands::Summary { dir } => cmd_summary(&dir),
        Commands::Info { file } => cmd_info(&file),
    };

    if let Err(e) = result {
        eprintln!("{} {e}", "Error:".red().bold());
        process::exit(1);
    }
}

fn cmd_parse(file: &Path, output_format: &str) -> Result<(), Box<dyn std::error::Error>> {
    let cfdi = parser::parse_file(file)?;
    let format = output_format.parse::<formatter::OutputFormat>()
        .map_err(Box::<dyn std::error::Error>::from)?;
    let mut stdout = std::io::stdout().lock();
    match format {
        formatter::OutputFormat::Json => formatter::format_json(&cfdi, &mut stdout)?,
        formatter::OutputFormat::Csv => {
            let mut wtr = csv::Writer::from_writer(stdout);
            formatter::format_csv_header(&mut wtr)?;
            formatter::format_csv_row(&cfdi, &mut wtr)?;
            wtr.flush()?;
        }
        formatter::OutputFormat::Table => formatter::format_table(&cfdi, &mut stdout)?,
    }
    Ok(())
}

fn cmd_validate(file: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let cfdi = parser::parse_file(file)?;
    let result = validator::validate(&cfdi);

    if result.valid {
        println!("{} {}", "VALIDO".green().bold(), file.display());
    } else {
        println!("{} {}", "INVALIDO".red().bold(), file.display());
    }

    for err in &result.errors {
        println!("  {} {err}", "ERROR:".red());
    }
    for warn in &result.warnings {
        println!("  {} {warn}", "WARN:".yellow());
    }

    if !result.valid {
        process::exit(1);
    }
    Ok(())
}

fn cmd_bulk(
    dir: &Path,
    output: Option<&Path>,
    format_str: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let format = format_str.parse::<formatter::OutputFormat>()
        .map_err(Box::<dyn std::error::Error>::from)?;
    let result = bulk::process_directory(dir, format, output)?;

    eprintln!(
        "\n{} {}/{} archivos procesados",
        "Bulk:".bold(),
        result.success,
        result.total
    );
    if result.failed > 0 {
        eprintln!("{} {} archivos con error:", "Errores:".red(), result.failed);
        for (file, err) in &result.errors {
            eprintln!("  {file}: {err}");
        }
    }
    Ok(())
}

fn cmd_summary(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    bulk::summary(dir)?;
    Ok(())
}

fn cmd_info(file: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let cfdi = parser::parse_file(file)?;

    println!("{}", "=".repeat(50).dimmed());
    println!("  {} {}", "UUID:".bold(), cfdi.uuid().unwrap_or("N/A").cyan());
    println!("  {} {}", "Fecha:".bold(), cfdi.fecha);
    println!(
        "  {} {} ({})",
        "Tipo:".bold(),
        cfdi.tipo_comprobante_str(),
        cfdi.tipo_de_comprobante
    );
    if let Some(ref serie) = cfdi.serie {
        print!("  {} {serie}", "Serie:".bold());
        if let Some(ref folio) = cfdi.folio {
            print!("  {} {folio}", "Folio:".bold());
        }
        println!();
    }
    println!(
        "  {} {} - {}",
        "Emisor:".bold(),
        cfdi.emisor.rfc,
        cfdi.emisor.nombre.as_deref().unwrap_or("")
    );
    println!(
        "  {} {} - {}",
        "Receptor:".bold(),
        cfdi.receptor.rfc,
        cfdi.receptor.nombre.as_deref().unwrap_or("")
    );
    println!(
        "  {} ${} {}",
        "Total:".bold(),
        cfdi.total.bold(),
        cfdi.moneda
    );
    println!("{}", "=".repeat(50).dimmed());

    Ok(())
}
