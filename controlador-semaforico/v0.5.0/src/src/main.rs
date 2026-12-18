//! Simulador de dispositivo gerado pelo Camazotz, com o modelo de estado do dispositivo nos ganchos.

// `src/handlers.rs` (gerado) não é compilado: o modelo implementa `Hooks` direto em `hooks::DeviceHooks`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use camazotz_sim::cli::{SimulateOptions, Source, Sources, run};
use clap::Parser;
use controlador_semaforico::config::{self, Config};
use controlador_semaforico::device::Device;
use controlador_semaforico::hooks::{DeviceHooks, now_ms};
use controlador_semaforico::{BASELINE, RECORDING, SPEC, identities, load_baseline};

const MANIFEST: Option<&str> = None;

/// Simulated device `controlador-semaforico`: the specification and the recording it was inferred from are built in.
#[derive(Debug, Parser)]
// `--channel` também escolhe o canal do manifesto embutido, então não exige `--manifest`.
#[command(mut_arg("channel", |arg| arg.requires(clap::builder::Resettable::Reset)))]
struct Args {
    /// Specification (JSON) to use instead of the built-in one.
    #[arg(long, value_name = "FILE")]
    spec: Option<PathBuf>,
    /// Conversation to replay instead of the built-in one: a capture, a relay recording, or JSON lines of already
    /// separated messages.
    #[arg(long, value_name = "FILE")]
    recording: Option<PathBuf>,
    #[command(flatten)]
    options: SimulateOptions,
}

#[tokio::main]
async fn main() -> ExitCode {
    let args = Args::parse();
    let sources = Sources {
        spec: args.spec.map_or(Source::Embedded(SPEC), Source::File),
        recording: args.recording.map_or(Source::Embedded(RECORDING), Source::File),
        manifest: MANIFEST,
    };
    let device = match build(&args.options) {
        Ok(device) => device,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
    };
    let hooks = Arc::new(DeviceHooks::new(device));
    match run(&sources, &args.options, Some(hooks)).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            err.exit_code()
        }
    }
}

/// O modelo com a configuração de fora: perfil de partida, senha, seriais e `--state-dir`.
fn build(options: &SimulateOptions) -> Result<Device, String> {
    let config = Config::from_options(options)?;
    let mut base = load_baseline(BASELINE, RECORDING)?;
    if !config.start_safe_mode {
        config::apply_running_profile(&mut base);
    }
    if let Some(password) = &config.password {
        config::apply_password(&mut base, password);
    }
    let (identities, count) = identities(options, &config.serials)?;
    Ok(Device::with_config(base, identities, count, now_ms(), config))
}
