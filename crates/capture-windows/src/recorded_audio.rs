use crate::{
    audio_mixer::{AudioMixer, MixedAudio},
    native_audio_backend::{
        WindowsWasapiAudioPacket, WindowsWasapiCaptureWorker, WindowsWasapiClientFoundation,
        now_100ns, start_default_loopback_worker, start_microphone_worker_for_input,
    },
    native_encoder_backend::{NativeSinkWriterFoundation, write_audio_sample},
};
use capture::{CaptureError, RecordingOptions};

/// The microphone and the system audio of a recording, as far as they are switched on.
pub(crate) struct RecordedAudio {
    devices: Vec<WindowsWasapiCaptureWorker>,
    /// Exists from the first video frame on. Until then the devices keep their packets.
    mixer: Option<AudioMixer>,
}

impl RecordedAudio {
    pub(crate) fn start(options: &RecordingOptions) -> Result<Self, CaptureError> {
        let mut devices = Vec::new();
        if options.mic_enabled {
            devices.push(
                start_microphone_worker_for_input(
                    &options.audio_input_id,
                    &crate::list_audio_inputs(),
                )
                .map_err(|error| {
                    CaptureError::BackendUnavailable(format!(
                        "Windows WASAPI microphone worker could not start: {error}"
                    ))
                })?,
            );
        }
        if options.system_audio_enabled {
            devices.push(start_default_loopback_worker().map_err(|error| {
                CaptureError::BackendUnavailable(format!(
                    "Windows WASAPI loopback worker could not start: {error}"
                ))
            })?);
        }
        Ok(Self {
            devices,
            mixer: None,
        })
    }

    /// The format of the sound track, which is the same for all devices.
    pub(crate) fn format(&self) -> Option<&WindowsWasapiClientFoundation> {
        self.devices.first().map(|device| device.foundation())
    }

    /// Writes what has arrived. `video_start_100ns` is the time of the first video frame.
    pub(crate) fn write(
        &mut self,
        writer: &NativeSinkWriterFoundation,
        video_start_100ns: Option<i64>,
    ) -> Result<(), CaptureError> {
        let Some(video_start_100ns) = video_start_100ns else {
            return Ok(());
        };
        let mixed = self.collect(video_start_100ns).mix(now_100ns());
        write_mixed(writer, mixed)
    }

    /// Writes the rest and stops the devices.
    pub(crate) fn finish(
        mut self,
        writer: &NativeSinkWriterFoundation,
        video_start_100ns: Option<i64>,
    ) -> Result<(), CaptureError> {
        let now = now_100ns();
        let mixed = self.collect(video_start_100ns.unwrap_or(now)).finish(now);
        let written = write_mixed(writer, mixed);
        // Every device has to stop, also after one of them failed.
        let stopped: Vec<_> = self
            .devices
            .into_iter()
            .map(|device| device.stop())
            .collect();
        written?;
        for result in stopped {
            result.map_err(CaptureError::StopFailed)?;
        }
        Ok(())
    }

    fn collect(&mut self, video_start_100ns: i64) -> &mut AudioMixer {
        let tracks = self.devices.len();
        let mixer = self
            .mixer
            .get_or_insert_with(|| AudioMixer::new(video_start_100ns, tracks));
        for (track, device) in self.devices.iter_mut().enumerate() {
            while let Some(packet) = device.try_recv_packet() {
                let samples: Vec<i16> = packet
                    .bytes
                    .chunks_exact(2)
                    .map(|sample| i16::from_le_bytes([sample[0], sample[1]]))
                    .collect();
                mixer.push(track, packet.sample_time_100ns, &samples);
            }
        }
        mixer
    }
}

fn write_mixed(
    writer: &NativeSinkWriterFoundation,
    mixed: Option<MixedAudio>,
) -> Result<(), CaptureError> {
    let Some(mixed) = mixed else {
        return Ok(());
    };
    write_audio_sample(
        writer,
        &WindowsWasapiAudioPacket {
            sample_time_100ns: mixed.time_100ns,
            duration_100ns: i64::from(mixed.frames) * 10_000_000
                / i64::from(crate::audio_mixer::SAMPLE_RATE_HZ),
            frames: mixed.frames,
            bytes: mixed
                .samples
                .iter()
                .flat_map(|sample| sample.to_le_bytes())
                .collect(),
        },
    )
}
