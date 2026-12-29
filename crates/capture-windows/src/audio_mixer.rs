//! Puts the sound of several devices on one time line that starts with the video.
//!
//! Devices do not send packets all the time: speakers send none while nothing plays. Every packet
//! therefore goes to the place that its capture time gives, and gaps become silence.
use std::collections::VecDeque;

pub(crate) const SAMPLE_RATE_HZ: u32 = 48_000;
pub(crate) const CHANNELS: u16 = 2;

const CHANNEL_COUNT: usize = CHANNELS as usize;
const UNITS_PER_SECOND: i64 = 10_000_000;
/// How long a packet may take from the device to the mixer before silence takes its place.
const MAX_DELAY_100NS: i64 = 250 * 10_000;
/// Clocks jitter, so smaller differences must not cut a running sound.
const TOLERANCE_FRAMES: i64 = SAMPLE_RATE_HZ as i64 / 25;

/// Sound that is ready to be written, as interleaved 16-bit samples.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct MixedAudio {
    /// Counted from the start of the video.
    pub time_100ns: i64,
    pub frames: u32,
    pub samples: Vec<i16>,
}

#[derive(Default)]
struct Track {
    /// What has arrived but is not mixed yet.
    samples: VecDeque<i16>,
    /// Whether the last packet ended where the next one is expected.
    running: bool,
}

impl Track {
    fn frames(&self) -> i64 {
        (self.samples.len() / CHANNEL_COUNT) as i64
    }
}

pub(crate) struct AudioMixer {
    start_100ns: i64,
    mixed_frames: i64,
    tracks: Vec<Track>,
}

impl AudioMixer {
    /// `start_100ns` is the time of the first video frame, on the clock that the packets use.
    pub(crate) fn new(start_100ns: i64, tracks: usize) -> Self {
        Self {
            start_100ns,
            mixed_frames: 0,
            tracks: (0..tracks).map(|_| Track::default()).collect(),
        }
    }

    pub(crate) fn push(&mut self, track: usize, time_100ns: i64, samples: &[i16]) {
        let packet_start = self.frame_at(time_100ns);
        let mixed_frames = self.mixed_frames;
        let track = &mut self.tracks[track];
        let track_end = mixed_frames + track.frames();
        let gap = packet_start - track_end;

        let mut skipped_frames = 0;
        if !track.running || gap.abs() > TOLERANCE_FRAMES {
            if gap > 0 {
                let silence = gap as usize * CHANNEL_COUNT;
                track.samples.extend(std::iter::repeat_n(0, silence));
            } else {
                skipped_frames = gap.unsigned_abs() as usize;
            }
        }
        if let Some(rest) = samples.get(skipped_frames.saturating_mul(CHANNEL_COUNT)..)
            && !rest.is_empty()
        {
            track.samples.extend(rest);
            track.running = true;
        }
    }

    /// Takes everything that no packet can change any more.
    pub(crate) fn mix(&mut self, now_100ns: i64) -> Option<MixedAudio> {
        let complete = self.tracks.iter().map(Track::frames).min()? + self.mixed_frames;
        self.mix_until(complete.max(self.frame_at(now_100ns - MAX_DELAY_100NS)))
    }

    /// Takes the rest, up to `now_100ns`. The result is never empty for a new mixer, because a
    /// file whose sound track has no samples cannot be finished.
    pub(crate) fn finish(&mut self, now_100ns: i64) -> Option<MixedAudio> {
        const SHORTEST: i64 = 1024;
        self.mix_until(self.frame_at(now_100ns).max(SHORTEST))
    }

    fn mix_until(&mut self, end: i64) -> Option<MixedAudio> {
        let frames = end - self.mixed_frames;
        if frames <= 0 || self.tracks.is_empty() {
            return None;
        }

        let mut sums = vec![0i32; frames as usize * CHANNEL_COUNT];
        for track in &mut self.tracks {
            let available = track.samples.len().min(sums.len());
            // A track that ran dry was filled up with silence, so its next packet starts anew.
            track.running &= available == sums.len();
            for (sum, sample) in sums.iter_mut().zip(track.samples.drain(..available)) {
                *sum += i32::from(sample);
            }
        }

        let time_100ns = self.mixed_frames * UNITS_PER_SECOND / i64::from(SAMPLE_RATE_HZ);
        self.mixed_frames = end;
        Some(MixedAudio {
            time_100ns,
            frames: frames as u32,
            samples: sums
                .into_iter()
                .map(|sum| sum.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16)
                .collect(),
        })
    }

    /// The position in the sound track, negative before the video starts.
    fn frame_at(&self, time_100ns: i64) -> i64 {
        let since_start = i128::from(time_100ns) - i128::from(self.start_100ns);
        (since_start * i128::from(SAMPLE_RATE_HZ)).div_euclid(i128::from(UNITS_PER_SECOND)) as i64
    }
}

#[cfg(test)]
mod tests {
    use super::{AudioMixer, CHANNEL_COUNT, MixedAudio};

    const MS: i64 = 10_000;
    const FRAMES_PER_MS: usize = 48;
    const START: i64 = 7_000_000_000;

    fn sound(value: i16, milliseconds: usize) -> Vec<i16> {
        vec![value; milliseconds * FRAMES_PER_MS * CHANNEL_COUNT]
    }

    /// The left sample at each full millisecond.
    fn by_millisecond(audio: &MixedAudio) -> Vec<i16> {
        audio
            .samples
            .iter()
            .step_by(FRAMES_PER_MS * CHANNEL_COUNT)
            .copied()
            .collect()
    }

    #[test]
    fn adds_the_sound_of_both_devices() {
        let mut mixer = AudioMixer::new(START, 2);
        mixer.push(0, START, &sound(100, 10));
        mixer.push(1, START, &sound(20, 10));
        let mixed = mixer.mix(START + 10 * MS).unwrap();
        assert_eq!((mixed.time_100ns, mixed.frames), (0, 480));
        assert_eq!(by_millisecond(&mixed), vec![120; 10]);
        assert_eq!(mixer.mix(START + 10 * MS), None);
    }

    #[test]
    fn loud_sounds_do_not_wrap_around() {
        let mut mixer = AudioMixer::new(START, 2);
        mixer.push(0, START, &sound(30_000, 1));
        mixer.push(1, START, &sound(30_000, 1));
        assert_eq!(
            by_millisecond(&mixer.mix(START).unwrap()),
            vec![i16::MAX; 1]
        );
    }

    #[test]
    fn silent_speakers_do_not_hold_up_the_microphone() {
        let mut mixer = AudioMixer::new(START, 2);
        for packet in 0..100 {
            mixer.push(0, START + packet * 10 * MS, &sound(100, 10));
        }
        let mixed = mixer.mix(START + 1000 * MS).unwrap();
        assert_eq!(by_millisecond(&mixed), vec![100; 750]);
        let rest = mixer.finish(START + 1000 * MS).unwrap();
        assert_eq!(rest.time_100ns, 750 * MS);
        assert_eq!(by_millisecond(&rest), vec![100; 250]);
    }

    #[test]
    fn a_sound_after_a_pause_keeps_its_time() {
        let mut mixer = AudioMixer::new(START, 1);
        mixer.push(0, START, &sound(100, 10));
        let mut heard = by_millisecond(&mixer.mix(START + 1000 * MS).unwrap());
        assert_eq!(heard.len(), 750);
        mixer.push(0, START + 990 * MS, &sound(200, 10));
        heard.extend(by_millisecond(&mixer.finish(START + 1000 * MS).unwrap()));
        assert_eq!(heard.len(), 1000);
        assert!(heard[..10].iter().all(|value| *value == 100));
        assert!(heard[10..990].iter().all(|value| *value == 0));
        assert!(heard[990..].iter().all(|value| *value == 200));
    }

    #[test]
    fn leaves_out_what_was_heard_before_the_video() {
        let mut mixer = AudioMixer::new(START, 1);
        mixer.push(0, START - 20 * MS, &sound(1, 10));
        mixer.push(0, START - 4 * MS, &sound(2, 10));
        mixer.push(0, START + 6 * MS, &sound(3, 4));
        let mixed = mixer.mix(START + 10 * MS).unwrap();
        assert_eq!(by_millisecond(&mixed), [2, 2, 2, 2, 2, 2, 3, 3, 3, 3]);
    }

    #[test]
    fn a_shaky_clock_does_not_cut_a_running_sound() {
        let mut mixer = AudioMixer::new(START, 1);
        for packet in 0..50 {
            let shake = [0, 3, -2, 5, -4][packet as usize % 5];
            mixer.push(0, START + (packet * 10 + shake) * MS, &sound(9, 10));
        }
        let mixed = mixer.mix(START + 500 * MS).unwrap();
        assert_eq!(by_millisecond(&mixed), vec![9; 500]);
    }

    #[test]
    fn follows_the_clock_when_a_device_drifts() {
        let mut mixer = AudioMixer::new(START, 1);
        let mut frames = 0;
        // This device sends 1 % less than it should.
        for packet in 0..6000i64 {
            let time = START + packet * 101 * MS / 10;
            mixer.push(0, time, &sound(9, 10));
            frames += mixer.mix(time).map_or(0, |audio| audio.frames as i64);
        }
        let missing_ms = 60_600 - frames / FRAMES_PER_MS as i64;
        assert!(missing_ms.abs() <= 50, "{missing_ms} ms apart");
    }

    #[test]
    fn a_late_packet_does_not_move_the_ones_after_it() {
        let mut mixer = AudioMixer::new(START, 1);
        mixer.mix(START + 260 * MS);
        mixer.push(0, START, &sound(1, 5));
        mixer.push(0, START + 5 * MS, &sound(2, 10));
        let mixed = mixer.finish(START + 40 * MS).unwrap();
        assert_eq!(by_millisecond(&mixed)[..6], [2, 2, 2, 2, 2, 0]);
    }

    #[test]
    fn the_sound_track_is_never_empty() {
        let mut mixer = AudioMixer::new(START, 2);
        assert_eq!(mixer.finish(START).unwrap().frames, 1024);
    }
}
