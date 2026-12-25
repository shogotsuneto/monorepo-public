//! Capture on macOS, through `cpal` (specs/014-talknavi-transcript/research.md, R4).
//!
//! Not compiled in the container: type-checked there with `build/check-macos.sh` (R11), run only
//! on a Mac (docs/mac-checklist.md).

use std::sync::mpsc::Sender;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, SampleFormat};
use objc2_avf_audio::{AVAudioApplication, AVAudioApplicationRecordPermission};

use crate::{CaptureError, Chunk, Lost, Permission, Source, from_i16, from_i32};

pub(crate) fn microphone_permission() -> Permission {
    // SAFETY: both calls take no arguments and are documented as callable from any thread.
    let permission = unsafe { AVAudioApplication::sharedInstance().recordPermission() };
    if permission == AVAudioApplicationRecordPermission::Granted {
        Permission::Granted
    } else if permission == AVAudioApplicationRecordPermission::Denied {
        Permission::Refused
    } else {
        Permission::NotAsked
    }
}

fn error(error: cpal::Error) -> CaptureError {
    match error.kind() {
        ErrorKind::PermissionDenied => CaptureError::NotPermitted,
        ErrorKind::DeviceNotAvailable => CaptureError::NoDevice,
        _ => CaptureError::Failed(error.to_string()),
    }
}

/// Opens the default device of `source` and starts it. The microphone is the default input. The
/// computer's audio is an input stream on the default *output* device, which cpal makes with a
/// Core Audio process tap: macOS asks for the audio-capture permission, not for screen recording.
pub(crate) fn stream(
    source: Source,
    sink: Sender<Chunk>,
    lost: Lost,
) -> Result<cpal::Stream, CaptureError> {
    let host = cpal::default_host();
    let (device, config) = match source {
        Source::Microphone => {
            let device = host.default_input_device().ok_or(CaptureError::NoDevice)?;
            let config = device.default_input_config().map_err(error)?;
            (device, config)
        }
        Source::ComputerAudio => {
            let device = host.default_output_device().ok_or(CaptureError::NoDevice)?;
            let config = device.default_output_config().map_err(error)?;
            (device, config)
        }
    };
    let (rate, channels) = (config.sample_rate(), config.channels());
    let chunk = move |samples: Vec<f32>| {
        // The receiver is gone when the session has ended: nothing to do.
        let _ = sink.send(Chunk {
            samples,
            rate,
            channels,
        });
    };
    let problem = move |error: cpal::Error| match error.kind() {
        // The default device changed, went away, or changed its format: opened again, which
        // also reads the new rate and channel count.
        ErrorKind::DeviceChanged | ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated => {
            lost.tell(error.to_string())
        }
        // A late or refused real-time callback loses a few samples at most.
        _ => {}
    };

    let format = config.sample_format();
    let config = config.config();
    let stream = match format {
        SampleFormat::F32 => device.build_input_stream(
            config,
            move |samples: &[f32], _: &_| chunk(samples.to_vec()),
            problem,
            None,
        ),
        SampleFormat::I16 => device.build_input_stream(
            config,
            move |samples: &[i16], _: &_| chunk(from_i16(samples)),
            problem,
            None,
        ),
        SampleFormat::I32 => device.build_input_stream(
            config,
            move |samples: &[i32], _: &_| chunk(from_i32(samples)),
            problem,
            None,
        ),
        other => {
            return Err(CaptureError::Failed(format!(
                "the device delivers {other} samples, which talknavi does not read"
            )));
        }
    }
    .map_err(error)?;
    stream.play().map_err(error)?;
    Ok(stream)
}
