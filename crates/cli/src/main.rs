use std::{env, path::Path, process::ExitCode};
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if matches!(args.as_slice(), [flag] if flag=="--help" || flag=="-h") {
        println!("Usage: cli [--cabinet | project.json [offer.json]] NEW_OUTPUT_DIRECTORY");
        return Ok(());
    }
    let (project, out) = match args.as_slice() {
        [input, offer, out] => (
            exchange::apply_offer(Path::new(offer), &exchange::load(Path::new(input))?)?,
            out,
        ),
        [out] => (model::Project::default(), out),
        [preset, out] if preset == "--cabinet" => (model::Project::living_room(), out),
        [input, out] => (exchange::load(Path::new(input))?, out),
        _ => {
            return Err(
                "Usage: cli [--cabinet | project.json [offer.json]] NEW_OUTPUT_DIRECTORY".into(),
            );
        }
    };
    let plan = manufacturing::plan(&project)?;
    exchange::export(Path::new(out), &plan)?;
    tracing::info!(
        panels = plan.parts.len(),
        sheets = plan.layout.sheets,
        screws = plan.screws,
        priced_cents = plan.quote.cents,
        quote_required = plan.quote.pending,
        "Export complete"
    );
    Ok(())
}
fn main() -> ExitCode {
    tracing_subscriber::fmt().init();
    if let Err(e) = run() {
        tracing::error!("{e}");
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
