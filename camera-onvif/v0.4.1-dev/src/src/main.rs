//! Simulador de dispositivo gerado pelo Camazotz, um canal por módulo. O comportamento próprio do dispositivo vai em
//! `src/hooks/<canal>.rs`.

mod handlers {
    pub mod rtsp;
    pub mod onvif;
}
mod hooks {
    pub mod alpr;
    pub mod analytic;
    pub mod event_stream;
    pub mod ground;
    pub mod rtsp;
    pub mod onvif;
    pub mod pmv;
    pub mod props;
    pub mod ptz;
    pub mod recording;
    pub mod scene;
    pub mod snapshot;
    pub mod video;
}

use std::process::ExitCode;
use std::sync::Arc;

use camazotz_sim::cli::{BuiltInChannel, run_channels};

const MANIFEST: &str = include_str!("../manifest.toml");

#[tokio::main]
async fn main() -> ExitCode {
    let channels = vec![
        BuiltInChannel {
            name: "rtsp",
            spec: include_str!("../channels/rtsp/spec.json"),
            recording: include_str!("../channels/rtsp/recording.jsonl"),
            hooks: Some(Arc::new(handlers::rtsp::Dispatch::new(hooks::rtsp::Behavior::default()))),
        },
        BuiltInChannel {
            name: "onvif",
            spec: include_str!("../channels/onvif/spec.json"),
            recording: include_str!("../channels/onvif/recording.jsonl"),
            hooks: Some(Arc::new(handlers::onvif::Dispatch::new(hooks::onvif::Behavior::default()))),
        },
    ];
    run_channels("camera-onvif", MANIFEST, channels, std::env::args_os()).await
}
