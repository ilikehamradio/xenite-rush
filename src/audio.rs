//! Sound effects: CC0 recordings from Kenney's Sci-Fi, Impact and Interface
//! packs and rubberduck's fireworks pack (see assets/sfx/SOURCES.md), embedded
//! in the binary and decoded once at startup.

use std::io::Cursor;

use macroquad::rand::gen_range;
use rodio::buffer::SamplesBuffer;
use rodio::cpal::BufferSize;
use rodio::cpal::traits::HostTrait;
use rodio::{Decoder, Device, DeviceTrait, OutputStream, OutputStreamBuilder, Sink, Source, cpal};

/// PipeWire's usual native rate, so nothing gets resampled on the way out.
const RATE: u32 = 48000;
/// Output buffer of ~21 ms. cpal's default is ~100 ms, which makes effects trail the action.
const BUFFER_FRAMES: u32 = 1024;
const THRUST_VOLUME: f32 = 0.35;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sfx {
    Laser,
    EnemyLaser,
    Hit,
    Crack,
    Boom,
    Explosion,
    Hurt,
    Bump,
    Pickup,
    RarePickup,
    Dock,
    Cash,
    Upgrade,
    Deny,
    Alert,
    Click,
}

impl Sfx {
    const ALL: [Sfx; 16] = [
        Sfx::Laser,
        Sfx::EnemyLaser,
        Sfx::Hit,
        Sfx::Crack,
        Sfx::Boom,
        Sfx::Explosion,
        Sfx::Hurt,
        Sfx::Bump,
        Sfx::Pickup,
        Sfx::RarePickup,
        Sfx::Dock,
        Sfx::Cash,
        Sfx::Upgrade,
        Sfx::Deny,
        Sfx::Alert,
        Sfx::Click,
    ];
}

/// A layer's gain and its interchangeable recordings (embedded Ogg bytes).
type Layer = (f32, Vec<&'static [u8]>);

/// A layer: embedded Ogg files from assets/sfx by name, optionally with a gain
/// relative to the other layers (`clips![0.5; "a", "b"]`).
macro_rules! clips {
    ($gain:expr; $($name:literal),* $(,)?) => {
        ($gain, vec![$(include_bytes!(concat!("../assets/sfx/", $name, ".ogg")) as &[u8]),*])
    };
    ($($name:literal),* $(,)?) => {
        clips![1.0; $($name),*]
    };
}

/// An effect is one or more layers played together; each time it plays, one
/// variant is picked at random from every layer so repeats don't sound
/// identical. Returns the effect's mix level and its layers.
fn recipe(sfx: Sfx) -> (f32, Vec<Layer>) {
    match sfx {
        Sfx::Laser => (0.3, vec![clips!["laserSmall_000", "laserSmall_001", "laserSmall_002", "laserSmall_003", "laserSmall_004"]]),
        Sfx::EnemyLaser => (0.25, vec![clips!["laserLarge_000", "laserLarge_001", "laserLarge_002", "laserLarge_003", "laserLarge_004"]]),
        Sfx::Hit => (0.5, vec![clips!["impactMining_000", "impactMining_001", "impactMining_002", "impactMining_003", "impactMining_004"]]),
        // Rock breaking up: real recordings of stone cracking, with rubble
        // tumbling after. Big rocks add a muffled, distant-sounding blast underneath.
        // (Spring Spring's and rubberduck's CC0 packs; see assets/sfx/SOURCES.md.)
        Sfx::Crack => (
            1.1,
            vec![
                clips!["bfh1_rock_breaking_01", "bfh1_rock_breaking_02", "bfh1_rock_breaking_03"],
                clips![0.7; "bfh1_rock_falling_01", "bfh1_rock_falling_03", "bfh1_rock_falling_05", "bfh1_rock_falling_06", "bfh1_rock_falling_09"],
            ],
        ),
        Sfx::Boom => (
            0.8,
            vec![
                clips!["dull_explosion"],
                clips![0.7; "break_stone"],
                clips![1.2; "bfh1_rock_falling_01", "bfh1_rock_falling_02", "bfh1_rock_falling_03", "bfh1_rock_falling_04", "bfh1_rock_falling_09"],
            ],
        ),
        // The ship going up: a real cannon recording (rubberduck's CC0 fireworks
        // pack) with metal debris under it.
        Sfx::Explosion => (
            0.9,
            vec![clips!["cannon_01", "cannon_02", "cannon_04"], clips![0.6; "impactMetal_000", "impactMetal_001", "impactMetal_002"]],
        ),
        Sfx::Hurt => (0.6, vec![clips!["impactMetal_000", "impactMetal_001", "impactMetal_002", "impactMetal_003", "impactMetal_004"]]),
        Sfx::Bump => (0.6, vec![clips![
            "impactPlate_heavy_000",
            "impactPlate_heavy_001",
            "impactPlate_heavy_002",
            "impactPlate_heavy_003",
            "impactPlate_heavy_004",
        ]]),
        Sfx::Pickup => (0.35, vec![clips![
            "impactMetal_light_000",
            "impactMetal_light_001",
            "impactMetal_light_002",
            "impactMetal_light_003",
            "impactMetal_light_004",
        ]]),
        Sfx::RarePickup => (
            0.45,
            vec![
                clips!["impactGlass_light_000", "impactGlass_light_001", "impactGlass_light_002", "impactGlass_light_003", "impactGlass_light_004"],
                clips!["impactMetal_light_000", "impactMetal_light_001", "impactMetal_light_002"],
            ],
        ),
        Sfx::Dock => (0.6, vec![clips!["doorClose_000", "doorClose_001", "doorClose_002"]]),
        Sfx::Cash => (0.45, vec![clips!["confirmation_001"]]),
        Sfx::Upgrade => (0.6, vec![clips!["doorOpen_000", "doorOpen_001", "doorOpen_002"]]),
        Sfx::Deny => (0.45, vec![clips!["error_004"]]),
        Sfx::Alert => (0.5, vec![clips!["forceField_000"]]),
        Sfx::Click => (0.35, vec![clips!["select_001"]]),
    }
}

/// A decoded recording.
struct Clip {
    channels: u16,
    rate: u32,
    samples: Vec<f32>,
}

fn decode(bytes: &'static [u8]) -> Clip {
    let decoder = Decoder::new(Cursor::new(bytes)).expect("embedded sound effects should decode");
    let (channels, rate) = (decoder.channels(), decoder.sample_rate());
    Clip { channels, rate, samples: decoder.collect() }
}

struct Effect {
    level: f32,
    /// Each layer's gain and its interchangeable variants.
    layers: Vec<(f32, Vec<Clip>)>,
}

/// Plays sound effects through rodio. If no audio device can be opened the game
/// simply runs silent.
pub struct Audio {
    output: Option<Output>,
    thrust_volume: f32,
}

struct Output {
    stream: OutputStream,
    effects: Vec<Effect>,
    thrust: Sink,
}

impl Audio {
    pub fn load() -> Self {
        let output = match Output::open() {
            Ok(output) => Some(output),
            Err(e) => {
                eprintln!("No audio: {e}");
                None
            }
        };
        Self { output, thrust_volume: 0.0 }
    }

    pub fn play(&self, sfx: Sfx, volume: f32) {
        let Some(out) = &self.output else { return };
        let effect = &out.effects[sfx as usize];
        for (gain, variants) in &effect.layers {
            let clip = &variants[gen_range(0, variants.len())];
            let samples = SamplesBuffer::new(clip.channels, clip.rate, clip.samples.clone());
            out.stream.mixer().add(samples.amplify(volume * effect.level * gain));
        }
    }

    /// Call every frame. The engine starts at full volume the moment thrust does,
    /// and fades out over a few frames when it stops.
    pub fn set_thrust(&mut self, on: bool) {
        let target = if on { THRUST_VOLUME } else { 0.0 };
        if (self.thrust_volume - target).abs() < 0.001 {
            return;
        }
        self.thrust_volume = if on { target } else { self.thrust_volume * 0.5 };
        if let Some(out) = &self.output {
            out.thrust.set_volume(self.thrust_volume);
        }
    }
}

impl Output {
    fn open() -> Result<Self, String> {
        let builder = match sound_server_device() {
            Some(device) => OutputStreamBuilder::from_device(device),
            None => OutputStreamBuilder::from_default_device(),
        }
        .map_err(|e| e.to_string())?;
        // Falls back to the device's defaults if it rejects the small buffer.
        let mut stream = builder
            .with_sample_rate(RATE)
            .with_buffer_size(BufferSize::Fixed(BUFFER_FRAMES))
            .open_stream_or_fallback()
            .map_err(|e| e.to_string())?;
        stream.log_on_drop(false);

        // The engine loops forever; it's faded in and out rather than started and stopped.
        let thrust = Sink::connect_new(stream.mixer());
        thrust.set_volume(0.0);
        let engine = seamless_loop(decode(include_bytes!("../assets/sfx/thrusterFire_000.ogg")), 0.4);
        thrust.append(SamplesBuffer::new(engine.channels, engine.rate, engine.samples).repeat_infinite());

        let effects = Sfx::ALL
            .map(|sfx| {
                let (level, layers) = recipe(sfx);
                let layers = layers.into_iter().map(|(gain, files)| (gain, files.into_iter().map(decode).collect())).collect();
                Effect { level, layers }
            })
            .into_iter()
            .collect();
        Ok(Self { stream, effects, thrust })
    }
}

/// Cross-fades the last `fade` seconds of a recording into its start so it
/// can repeat without an audible seam.
fn seamless_loop(clip: Clip, fade: f32) -> Clip {
    let ch = clip.channels as usize;
    let frames = clip.samples.len() / ch;
    let fade_frames = ((fade * clip.rate as f32) as usize).min(frames / 2);
    let body = frames - fade_frames;
    let mut samples = clip.samples[..body * ch].to_vec();
    for f in 0..fade_frames {
        let t = f as f32 / fade_frames as f32;
        for c in 0..ch {
            samples[f * ch + c] = samples[f * ch + c] * t + clip.samples[(body + f) * ch + c] * (1.0 - t);
        }
    }
    Clip { samples, ..clip }
}

/// ALSA's "default" device isn't always routed through the sound server (when
/// pipewire-alsa's default config isn't enabled it means the raw sound card), so
/// ask for the PipeWire or PulseAudio device by name. That way the game shows up
/// in the desktop's mixer and plays wherever the user's output is set.
fn sound_server_device() -> Option<Device> {
    let devices: Vec<Device> = cpal::default_host().output_devices().ok()?.collect();
    ["pipewire", "pulse"]
        .into_iter()
        .find_map(|want| devices.iter().position(|d| d.name().is_ok_and(|n| n == want)))
        .map(|i| devices.into_iter().nth(i).expect("index came from this list"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_decodes_to_audible_sound() {
        for sfx in Sfx::ALL {
            let (_, layers) = recipe(sfx);
            for bytes in layers.into_iter().flat_map(|(_, files)| files) {
                let clip = decode(bytes);
                assert!(clip.channels > 0 && clip.rate > 0);
                assert!(clip.samples.iter().any(|s| s.abs() > 0.05));
            }
        }
        let engine = seamless_loop(decode(include_bytes!("../assets/sfx/thrusterFire_000.ogg")), 0.4);
        assert!(engine.samples.len() > engine.rate as usize);
    }
}
