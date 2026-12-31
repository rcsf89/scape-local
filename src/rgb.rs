//! Scape lighting: local renderer and pure, slot-1 P911 payload builder.
//! No USB handles, discovery, network, streaming, or firmware commands here.
//! Public Adjust Pro protocol: main.893cac2bcbcde67a.js, bytes 62038..82725,
//! 104931..108843, 148328..151201, 175321..175352. Independent confirmation:
//! https://github.com/losnoco/ajuste/blob/master/FINDINGS.md, section 8.
//!
//! Still, Shift and TwoColorFade have independently published device captures.
//! Breathe and WaveRipple are derived mathematically from the web renderer,
//! but do not yet have independent device captures. LavaLamp uses independently
//! implemented, seeded random keyframes from the documented web renderer
//! (LavaLampEffect 74164..77900, EffectBase renderEffect 63202). The seed is
//! repeatable for the requested settings, not the web page's ambient randomness.
//! A payload is not evidence that the headset has applied or persisted anything.

use serde::{Deserialize, Serialize};

const LEDS: usize = 12;
const FPS: usize = 20;
const FRAME_BYTES: usize = LEDS * 3;
const HEADER_BYTES: usize = 48;
const CHUNK_BYTES: usize = 60;
const CUSTOM_METADATA_ID: u8 = 64;
const SLOT: u8 = 1;
const EFFECT_GROUP: u8 = 0xA4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Self = Self::new(0, 0, 0);

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(s: &str) -> Result<Self, String> {
        let s = s.trim();
        let s = s.strip_prefix('#').unwrap_or(s);
        if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("A cor deve ter seis dígitos hexadecimais (RRGGBB).".into());
        }
        let v = u32::from_str_radix(s, 16).map_err(|_| "Cor inválida.".to_string())?;
        Ok(Self::new((v >> 16) as u8, (v >> 8) as u8, v as u8))
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    fn bytes(self) -> [u8; 3] {
        [self.r, self.g, self.b]
    }

    fn scale(self, percentage: u8) -> Self {
        let f = |x: u8| ((u16::from(x) * u16::from(percentage) + 50) / 100) as u8;
        Self::new(f(self.r), f(self.g), f(self.b))
    }

    fn mix(self, other: Self, amount: f64) -> Self {
        let amount = amount.clamp(0.0, 1.0);
        let f = |a: u8, b: u8| -> u8 {
            (f64::from(a) + (f64::from(b) - f64::from(a)) * amount).round() as u8
        };
        Self::new(f(self.r, other.r), f(self.g, other.g), f(self.b, other.b))
    }

    fn dim_for_breathe(self) -> Self {
        let f = |x: u8| u16::from(x).div_ceil(20) as u8;
        Self::new(f(self.r), f(self.g), f(self.b))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    Shift,
    Still,
    Breathe,
    WaveRipple,
    TwoColorFade,
    LavaLamp,
}

impl Effect {
    pub const ALL: [Self; 6] = [
        Self::Shift,
        Self::Still,
        Self::Breathe,
        Self::WaveRipple,
        Self::TwoColorFade,
        Self::LavaLamp,
    ];

    pub const fn color_count(self) -> usize {
        match self {
            Self::Shift | Self::LavaLamp => 6,
            Self::Still => 1,
            Self::Breathe | Self::WaveRipple | Self::TwoColorFade => 2,
        }
    }

    pub const fn has_speed(self) -> bool {
        !matches!(self, Self::Still)
    }

    pub const fn can_save(self) -> bool {
        matches!(self,Self::Shift|Self::Still|Self::Breathe|Self::WaveRipple|Self::TwoColorFade|Self::LavaLamp)
    }

    pub const fn has_independent_device_evidence(self) -> bool {
        matches!(self, Self::Shift | Self::Still | Self::TwoColorFade)
    }

    pub const fn mode(self) -> u8 {
        match self {
            Self::Shift => 0,
            Self::Still => 1,
            Self::Breathe => 2,
            Self::WaveRipple => 7,
            Self::TwoColorFade => 8,
            Self::LavaLamp => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaveSettings {
    pub up: u8,
    pub top: u8,
    pub down: u8,
    /// Stored in P911 metadata inverted (100-frequency). The official headset
    /// frame generator does not use this field; do not promise a visual effect.
    pub frequency: u8,
}

impl Default for WaveSettings {
    fn default() -> Self {
        Self {
            up: 10,
            top: 10,
            down: 4,
            frequency: 50,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LightingSettings {
    pub enabled: bool,
    pub effect: Effect,
    pub brightness: u8,
    pub speed: u8,
    pub colors: Vec<Rgb>,
    pub wave: WaveSettings,
}

impl Default for LightingSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            effect: Effect::Still,
            brightness: 50,
            speed: 50,
            colors: vec![Rgb::new(45, 122, 200)],
            wave: WaveSettings::default(),
        }
    }
}

/// Catalog of the ten Scape cards shown in Adjust Pro's Fractal themes tab.
/// Source: the locally inspected official Adjust Pro 1.0.12 bundle,
/// main.893cac2bcbcde67a.js (SHA-256 documented in docs/PROTOCOL-RESEARCH.md).
/// The Scape list selects preset IDs 0,1,2,13,12,14,15,3,11,5 from the
/// Shift/WaveRipple/TwoColorFade/LavaLamp tables; global brightness Un=100.
/// These are parameters, not hardware receipts or a new firmware command.
/// All six effect modes are represented by their own frame generator;
/// reproducible Lava uses the web algorithm's keyframe semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FractalTheme {
    NorthernLights, SummerSky, Sunset, Starfall, GlisteningIce,
    PinkSapphire, LunarMist, MysticNight, Campfire, RadiantDawn,
}
const fn palette_rgb(value:u32)->Rgb {
    Rgb::new((value>>16) as u8,(value>>8) as u8,value as u8)
}
#[derive(Clone, Copy)]
struct FractalSpec {
    id:u8,
    effect:Effect,
    speed:u8,
    colors:&'static [Rgb],
    wave:Option<WaveSettings>,
}
impl FractalTheme {
    /// Exact official ordering: five cards across, two rows.
    pub const ALL:[Self;10]=[
        Self::NorthernLights,Self::SummerSky,Self::Sunset,Self::Starfall,Self::GlisteningIce,
        Self::PinkSapphire,Self::LunarMist,Self::MysticNight,Self::Campfire,Self::RadiantDawn,
    ];
    pub const fn name(self)->&'static str {
        match self {
            Self::NorthernLights=>"Northern lights",Self::SummerSky=>"Summer sky",
            Self::Sunset=>"Sunset",Self::Starfall=>"Starfall",Self::GlisteningIce=>"Glistening ice",
            Self::PinkSapphire=>"Pink sapphire",Self::LunarMist=>"Lunar mist",
            Self::MysticNight=>"Mystic night",Self::Campfire=>"Campfire",Self::RadiantDawn=>"Radiant dawn",
        }
    }
    const fn spec(self)->FractalSpec {
        const NORTHERN:&[Rgb]=&[palette_rgb(0x0074C5),palette_rgb(0x6E00FA),palette_rgb(0x00FAEB),palette_rgb(0xC940BD),palette_rgb(0x95FDE4),palette_rgb(0x00F03C)];
        const SUMMER:&[Rgb]=&[palette_rgb(0xFFF4A8),palette_rgb(0xFA9A00),palette_rgb(0xFA1500),palette_rgb(0xB040C9),palette_rgb(0x959EFD),palette_rgb(0xFFFFFF)];
        const SUNSET:&[Rgb]=&[palette_rgb(0xC60000),palette_rgb(0xC60000),palette_rgb(0xE55F00),palette_rgb(0xE55F00),palette_rgb(0xC10016),palette_rgb(0xF400A3)];
        const STARFALL:&[Rgb]=&[palette_rgb(0x000E07),palette_rgb(0x77FF22)];
        const ICE:&[Rgb]=&[palette_rgb(0x28D0FF),palette_rgb(0x13F3FF),palette_rgb(0x00B7F4),palette_rgb(0xFFFFFF),palette_rgb(0xC1F0FF),palette_rgb(0x0020DB)];
        const PINK:&[Rgb]=&[palette_rgb(0xFF0059),Rgb::BLACK];
        const LUNAR:&[Rgb]=&[palette_rgb(0x9B9B9B),Rgb::BLACK];
        const MYSTIC:&[Rgb]=&[palette_rgb(0x560055),palette_rgb(0x9A00FA),palette_rgb(0xFA00CC),palette_rgb(0x431447),palette_rgb(0xAC03D2),palette_rgb(0x3C0042)];
        const CAMP:&[Rgb]=&[palette_rgb(0xFF0A00),palette_rgb(0x0A0500),palette_rgb(0xFF1E00),palette_rgb(0xFF3200),palette_rgb(0xFF5000),palette_rgb(0x0A0A05)];
        const DAWN:&[Rgb]=&[palette_rgb(0xFFA25B),palette_rgb(0xFF9123),palette_rgb(0xFF9122),palette_rgb(0xFFC35B),palette_rgb(0xFFA023),palette_rgb(0xFFC35B)];
        let (id,effect,speed,colors,wave)=match self {
            Self::NorthernLights=>(0,Effect::Shift,40,NORTHERN,None),
            Self::SummerSky=>(1,Effect::Shift,35,SUMMER,None),
            Self::Sunset=>(2,Effect::Shift,75,SUNSET,None),
            Self::Starfall=>(13,Effect::WaveRipple,3,STARFALL,Some(WaveSettings{up:6,top:3,down:6,frequency:100})),
            Self::GlisteningIce=>(12,Effect::LavaLamp,15,ICE,None),
            Self::PinkSapphire=>(14,Effect::TwoColorFade,75,PINK,None),
            Self::LunarMist=>(15,Effect::TwoColorFade,75,LUNAR,None),
            Self::MysticNight=>(3,Effect::Shift,60,MYSTIC,None),
            Self::Campfire=>(11,Effect::LavaLamp,50,CAMP,None),
            Self::RadiantDawn=>(5,Effect::Shift,45,DAWN,None),
        };
        FractalSpec{id,effect,speed,colors,wave}
    }
    /// The official preset metadata identifier, not the hardware slot.
    /// Used for exact stock parameters in an explicitly authorized save.
    pub const fn official_id(self)->u8 {self.spec().id}
    /// Exact unscaled official colors, also used to draw original local card gradients.
    pub const fn colors(self)->&'static [Rgb] {self.spec().colors}
    pub fn settings(self)->LightingSettings {
        let s=self.spec();
        LightingSettings{
            enabled:true,effect:s.effect,brightness:100,speed:s.speed,
            colors:s.colors.to_vec(),wave:s.wave.unwrap_or_default(),
        }
    }
    /// Match active lighting parameters, not a remembered UI click or a physical
    /// preset ID. Irrelevant dormant wave fields do not affect non-wave themes.
    /// The existing JSON schema remains unchanged: an exact match is recovered
    /// on load/import/Undo; any meaningful custom edit removes the selection.
    pub fn matching(settings:&LightingSettings)->Option<Self> {
        Self::ALL.into_iter().find(|theme|{
            let s=theme.spec();
            settings.enabled&&settings.effect==s.effect&&settings.brightness==100&&
                settings.speed==s.speed&&settings.colors.as_slice()==s.colors&&
                s.wave.is_none_or(|wave|settings.wave==wave)
        })
    }
}

impl LightingSettings {
    /// Changes effect while retaining as many existing editable colours as possible.
    pub fn set_effect(&mut self, effect: Effect) {
        const PALETTE: [Rgb; 6] = [
            Rgb::new(45, 122, 200),
            Rgb::new(10, 180, 155),
            Rgb::new(198, 76, 222),
            Rgb::new(245, 139, 38),
            Rgb::new(115, 96, 235),
            Rgb::new(237, 64, 105),
        ];
        self.effect = effect;
        let needed = effect.color_count();
        self.colors.truncate(needed);
        while self.colors.len() < needed {
            self.colors.push(PALETTE[self.colors.len()]);
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.colors.len() != self.effect.color_count() {
            return Err(format!(
                "O efeito requer exatamente {} cores.",
                self.effect.color_count()
            ));
        }
        if self.speed > 100 || self.brightness > 100 {
            return Err("A velocidade e o brilho têm de estar entre 0 e 100%.".into());
        }
        if self.wave.up > 25
            || self.wave.top > 25
            || self.wave.down > 25
            || self.wave.frequency > 100
        {
            return Err("A onda admite 0–25 LEDs por secção e frequência entre 0 e 100.".into());
        }
        if self.effect == Effect::WaveRipple
            && self.wave.up == 0
            && self.wave.top == 0
            && self.wave.down == 0
        {
            return Err("A onda necessita de pelo menos uma secção não nula.".into());
        }
        Ok(())
    }

    fn effective_speed(&self) -> u8 {
        if self.effect == Effect::Still {
            100
        } else {
            self.speed
        }
    }

    fn seconds(&self) -> usize {
        11 - usize::from(self.effective_speed().clamp(10, 100)) / 10
    }

    fn frame_count(&self) -> usize {
        let nominal = self.seconds() * FPS;
        if self.effect == Effect::LavaLamp {
            self.lava_timeline(&self.scaled_palette()).frame_count()
        } else if self.effect == Effect::Shift {
            // Nearest whole number of frames in each of six palette transitions.
            6 * ((nominal + 3) / 6)
        } else {
            nominal
        }
    }

    fn scaled_palette(&self) -> Vec<Rgb> {
        self.colors
            .iter()
            .map(|c| c.scale(self.brightness))
            .collect()
    }

    /// A stable, versioned seed derived from canonical editable parameters.
    /// No time, OS entropy, device identifiers or hidden mutable state can change
    /// the authorized upload between preflight, encoding and header readback.
    fn lava_seed(&self)->u32{
        let prefix=[b'L',b'A',b'V',b'A',1,LEDS as u8,self.speed,self.brightness];
        let mut seed=0x811c_9dc5u32;
        for byte in prefix.into_iter().chain(self.colors.iter().flat_map(|c|c.bytes())){
            seed=(seed^u32::from(byte)).wrapping_mul(0x0100_0193);
        }
        if seed==0{0x6d2b_79f5}else{seed}
    }

    fn lava_timeline(&self,scaled:&[Rgb])->LavaTimeline{
        LavaTimeline::new(self.lava_seed(),self.speed,self.seconds()*FPS,scaled)
    }

    /// One local frame at the protocol's sample rate. Time is measured in seconds.
    /// No invocation performs device I/O; disabled lighting always previews black.
    pub fn preview(&self, time_seconds: f32) -> Result<[Rgb; LEDS], String> {
        self.validate()?;
        if !time_seconds.is_finite() || time_seconds < 0.0 {
            return Err("O tempo de previsão tem de ser finito e não negativo.".into());
        }
        if !self.enabled {
            return Ok([Rgb::BLACK; LEDS]);
        }
        let colors=self.scaled_palette();
        if self.effect==Effect::LavaLamp{
            let timeline=self.lava_timeline(&colors);
            let total=timeline.frame_count();
            if total==0{return Err("Linha temporal RGB vazia.".into())}
            let frame=(f64::from(time_seconds)*FPS as f64).floor().rem_euclid(total as f64) as usize;
            return Ok(timeline.render(frame))
        }
        let total = self.frame_count();
        let frame = (f64::from(time_seconds) * FPS as f64)
            .floor()
            .rem_euclid(total as f64) as usize;
        Ok(self.render_frame(frame, &colors))
    }

    fn render_frame(&self, index: usize, colors: &[Rgb]) -> [Rgb; LEDS] {
        if self.effect==Effect::LavaLamp{return self.lava_timeline(colors).render(index)}
        let frames = self.frame_count();
        let index = index % frames;
        match self.effect {
            Effect::Still => [colors[0]; LEDS],
            Effect::Shift => shift_frame(index, frames, colors),
            Effect::Breathe => breathe_frame(index, frames, colors),
            Effect::WaveRipple => wave_frame(index, frames, colors, self.wave),
            Effect::TwoColorFade => two_color_frame(index, frames, colors),
            Effect::LavaLamp => unreachable!("Lava has its own variable-length timeline"),
        }
    }

    /// Off does not overwrite the stored effect. On selects the already stored slot.
    /// This operation is separate from changing the effect, so it avoids flash writes.
    pub fn encode_toggle(enabled: bool) -> Vec<u8> {
        vec![EFFECT_GROUP, 0x04, u8::from(enabled)]
    }

    /// Build payloads excluding HID report ID. The transport must pad short reports
    /// to 63 bytes and match ACKs before advancing. Never resend an uncertain commit.
    /// Call only after explicit user approval, after validating identity/state and
    /// excluding Windows Dynamic Lighting ownership. Nothing is transmitted here.
    pub fn encode_save(&self) -> Result<Vec<Vec<u8>>, String> {
        self.validate()?;
        if !self.enabled {
            return Ok(vec![Self::encode_toggle(false)]);
        }
        Self::upload_payloads(self.encode_effect_data(CUSTOM_METADATA_ID)?)
    }

    /// The actual headset save plan. Preserve the official metadata ID for an
    /// exact Fractal card (e.g. Summer sky = 1); a custom editor value uses the
    /// independent custom ID. Neither this method nor the data encoder does I/O.
    pub(crate) fn encode_device_save(&self) -> Result<Vec<Vec<u8>>, String> {
        Self::upload_payloads(self.encode_device_data()?)
    }

    pub(crate) fn encode_device_data(&self) -> Result<Vec<u8>, String> {
        if !self.enabled {
            return Err("Usa o comando de desligar RGB; não substitui o efeito guardado.".into());
        }
        let id=FractalTheme::matching(self).map_or(CUSTOM_METADATA_ID,FractalTheme::official_id);
        self.encode_effect_data(id)
    }

    fn upload_payloads(data: Vec<u8>) -> Result<Vec<Vec<u8>>, String> {
        let len = u16::try_from(data.len()).map_err(|_| "Efeito demasiado grande.".to_string())?;
        let [lo, hi] = len.to_le_bytes();
        let checksum = data.iter().fold(0u8, |sum, &x| sum.wrapping_add(x));
        let mut output = vec![vec![EFFECT_GROUP, 0x01, SLOT, checksum, lo, hi]];
        for chunk in data.chunks(CHUNK_BYTES) {
            let mut payload = vec![EFFECT_GROUP, 0x02, chunk.len() as u8];
            payload.extend_from_slice(chunk);
            payload.resize(3 + CHUNK_BYTES, 0);
            output.push(payload);
        }
        output.push(vec![EFFECT_GROUP, 0x03]);
        output.push(Self::encode_toggle(true));
        Ok(output)
    }

    fn encode_effect_data(&self, metadata_id: u8) -> Result<Vec<u8>, String> {
        self.validate()?;
        if !self.effect.can_save(){return Err("Efeito RGB não suportado para gravação.".into())}
        let colors = self.scaled_palette();
        let lava=if self.effect==Effect::LavaLamp{Some(self.lava_timeline(&colors))}else{None};
        let frames=lava.as_ref().map_or_else(||self.frame_count(),LavaTimeline::frame_count);
        if frames==0||HEADER_BYTES+frames*FRAME_BYTES>8192{return Err("Número de fotogramas RGB fora dos limites.".into())}
        // The Lava sampler's actual number of frames is quantized from random
        // intervals; it need not equal duration*FPS. Never pad or truncate it.
        let count = u8::try_from(frames).map_err(|_| "Demasiados fotogramas.".to_string())?;
        let mut data = vec![
            0xA5,
            0x5A,
            count,
            0xFF,
            FPS as u8,
            self.seconds() as u8,
            metadata_id,
            self.effect.mode(),
            self.effective_speed(),
        ];
        for c in &self.colors {
            data.extend(c.bytes());
        }
        match self.effect {
            Effect::WaveRipple => {
                data.extend([
                    self.wave.up,
                    self.wave.top,
                    self.wave.down,
                    100 - self.wave.frequency,
                    self.brightness,
                ]);
                // The web renderer appends the scaled second colour in this mode.
                data.extend(colors[1].bytes());
            }
            Effect::TwoColorFade => data.extend([self.effective_speed(), self.brightness]),
            _ => data.push(self.brightness),
        }
        if data.len() > HEADER_BYTES {
            return Err("Metadados de efeito demasiado grandes.".into());
        }
        data.resize(HEADER_BYTES, 0);
        data.reserve(usize::from(count) * FRAME_BYTES);
        for i in 0..usize::from(count) {
            let frame=if let Some(timeline)=lava.as_ref(){timeline.render(i)}else{self.render_frame(i,&colors)};
            for pixel in frame {data.extend(pixel.bytes());}
        }
        Ok(data)
    }
}

/// The response describes slot 1, not the current selected slot. `enabled`
/// must be observed separately from the headset state (not this response).
#[derive(Debug, Clone, PartialEq)]
pub struct LightingMetadata {
    pub preset_id: u8,
    pub frame_count: u8,
    pub frame_rate: u8,
    pub duration_seconds: u8,
    pub effect: Effect,
    pub brightness: u8,
    pub speed: u8,
    pub colors: Vec<Rgb>,
    pub wave: WaveSettings,
    raw_header: [u8; HEADER_BYTES],
}

impl LightingMetadata {
    /// Check that the stored header and metadata match the requested custom
    /// upload. This is intentionally not claimed as verification of frame data
    /// or physical LED output, nor of which slot is currently selected.
    pub fn matches_settings(&self, desired: &LightingSettings) -> bool {
        desired.enabled
            && desired
                .encode_effect_data(CUSTOM_METADATA_ID)
                .is_ok_and(|data| data[..HEADER_BYTES] == self.raw_header)
    }

    /// Compare only the documented header read by A4/05 offset zero, including
    /// the actual preset metadata ID. Never claim LED/frame readback from this.
    pub(crate) fn matches_device_settings(&self, desired: &LightingSettings) -> bool {
        desired.enabled && desired.encode_device_data()
            .is_ok_and(|data| data[..HEADER_BYTES] == self.raw_header)
    }

    pub fn to_settings(&self, enabled: bool) -> LightingSettings {
        LightingSettings {
            enabled,
            effect: self.effect,
            brightness: self.brightness,
            speed: self.speed,
            colors: self.colors.clone(),
            wave: self.wave,
        }
    }
}

/// Query only slot 1 at offset zero. This returns bytes, not a transaction.
/// The caller controls transport, permissions, report ID, and validation.
pub fn encode_get_metadata() -> Vec<u8> {
    vec![EFFECT_GROUP, 0x05, SLOT, 0, 0]
}

/// Parse a P911 A4/05 response *without* its HID report ID: group, command,
/// status, valid data length, effect header + metadata, and optional frame bytes.
/// The reported length must cover the entire verified header and metadata.
pub fn parse_metadata(payload: &[u8]) -> Result<LightingMetadata, String> {
    if !(4 + HEADER_BYTES..=63).contains(&payload.len()) {
        return Err("Resposta de iluminação incompleta ou demasiado longa.".into());
    }
    if payload[..3] != [EFFECT_GROUP, 0x05, 0] || !(48..=60).contains(&payload[3]) {
        return Err("Resposta de metadados RGB inválida ou recusada.".into());
    }
    let raw: [u8; HEADER_BYTES] = payload[4..4 + HEADER_BYTES]
        .try_into()
        .map_err(|_| "Cabeçalho RGB incompleto.".to_string())?;
    if raw[..2] != [0xA5, 0x5A]
        || raw[2] == 0
        || raw[3] != 0xff
        || raw[4] != FPS as u8
        || !(1..=10).contains(&raw[5])
    {
        return Err("Formato do efeito RGB não reconhecido.".into());
    }
    let effect = match raw[7] {
        0 => Effect::Shift,
        1 => Effect::Still,
        2 => Effect::Breathe,
        6 => Effect::LavaLamp,
        7 => Effect::WaveRipple,
        8 => Effect::TwoColorFade,
        _ => return Err("O modo RGB guardado não corresponde a um efeito compatível.".into()),
    };
    let end = 9 + 3 * effect.color_count();
    let colors = raw[9..end]
        .chunks_exact(3)
        .map(|p| Rgb::new(p[0], p[1], p[2]))
        .collect();
    let (brightness, wave) = match effect {
        Effect::WaveRipple => {
            if raw[end + 3] > 100 {
                return Err("Frequência RGB inválida.".into());
            }
            (
                raw[end + 4],
                WaveSettings {
                    up: raw[end],
                    top: raw[end + 1],
                    down: raw[end + 2],
                    frequency: 100 - raw[end + 3],
                },
            )
        }
        Effect::TwoColorFade => {
            if raw[end] != raw[8] {
                return Err("Velocidades RGB inconsistentes.".into());
            }
            (raw[end + 1], WaveSettings::default())
        }
        _ => (raw[end], WaveSettings::default()),
    };
    let result = LightingMetadata {
        preset_id: raw[6],
        frame_count: raw[2],
        frame_rate: raw[4],
        duration_seconds: raw[5],
        effect,
        brightness,
        speed: raw[8],
        colors,
        wave,
        raw_header: raw,
    };
    // This validates recovered settings without implying the active slot is on.
    result.to_settings(false).validate()?;
    if effect==Effect::LavaLamp{
        // The official generator rounds each of 14 segments independently.
        // Its random sequence need not match our local seed on old device data.
        let seconds=11-usize::from(result.speed.clamp(10,100))/10;
        if usize::from(result.duration_seconds)!=seconds||usize::from(result.frame_count)>seconds*FPS+7{
            return Err("Metadados temporais do efeito Lava inválidos.".into())
        }
    }
    Ok(result)
}
// Shift: six equally spaced colours on a 12-point ring, followed by six
// transitions in a fixed six-element cycle. Round spatial and temporal
// interpolation independently, matching the published frame representation.
fn shift_frame(i: usize, count: usize, colors: &[Rgb]) -> [Rgb; LEDS] {
    let per = count / 6;
    let transition = i / per;
    let pos = (i % per) as f64 / per as f64;
    let mut palette = [
        colors[0], colors[1], colors[2], colors[3], colors[4], colors[5],
    ];
    let permute = |c: [Rgb; 6]| [c[4], c[5], c[3], c[0], c[1], c[2]];
    for _ in 0..transition {
        palette = permute(palette);
    }
    let next = permute(palette);
    let sample = |c: [Rgb; 6], led: usize| {
        let base = led / 2;
        if led % 2 == 0 {
            c[base]
        } else {
            c[base].mix(c[(base + 1) % 6], 0.5)
        }
    };
    std::array::from_fn(|led| sample(palette, led).mix(sample(next, led), pos))
}

fn breathe_frame(i: usize, count: usize, colors: &[Rgb]) -> [Rgb; LEDS] {
    let step = count / 10;
    let a = colors[0];
    let b = colors[1];
    let local = i % (5 * step);
    let (bright, other) = if i < 5 * step { (a, b) } else { (b, a) };
    let color = match local / step {
        0..=2 => bright,
        3 => bright.mix(
            bright.dim_for_breathe(),
            (local % step) as f64 / step as f64,
        ),
        _ => other
            .dim_for_breathe()
            .mix(other, (local % step) as f64 / step as f64),
    };
    [color; LEDS]
}

fn two_color_frame(i: usize, count: usize, colors: &[Rgb]) -> [Rgb; LEDS] {
    use std::f64::consts::PI;
    let ring: [Rgb; LEDS] = std::array::from_fn(|led| {
        colors[0].mix(colors[1], (led as f64 / (LEDS - 1) as f64 * PI).sin())
    });
    let phase = (2.0 * PI / count as f64) * i as f64;
    let s = phase.sin();
    let shift = if phase < PI / 2.0 {
        3.0 * s.abs()
    } else if phase < PI {
        3.0 * (2.0 - s).abs()
    } else if phase < 3.0 * PI / 2.0 {
        6.0 + 3.0 * s.abs()
    } else {
        6.0 + 3.0 * (2.0 + s).abs()
    };
    let base = shift.floor() as usize;
    let fraction = (100.0 * shift % 100.0) / 100.0;
    std::array::from_fn(|led| {
        ring[(led + base) % LEDS].mix(ring[(led + base + 1) % LEDS], fraction)
    })
}

fn wave_frame(i: usize, count: usize, colors: &[Rgb], settings: WaveSettings) -> [Rgb; LEDS] {
    let (up, top, down) = (
        usize::from(settings.up),
        usize::from(settings.top),
        usize::from(settings.down),
    );
    let n = up + top + down;
    let background = colors[0];
    let peak = colors[1];
    // These are the official headset frame semantics: the leading ramp length
    // is down, and the trailing ramp denominator is the complete wave length.
    let band: Vec<Rgb> = (0..n)
        .map(|p| {
            if p < down {
                background.mix(peak, p as f64 / down as f64)
            } else if p < down + top {
                peak
            } else {
                background.mix(peak, 1.0 - p as f64 / n as f64)
            }
        })
        .collect();
    let percent = i as f64 / count as f64 * 100.0;
    let position = percent / 100.0 * (LEDS + 2 * n) as f64;
    let start = position.floor() as usize;
    let left_weight = (100.0 * position % 100.0).floor() as u16;
    let right_weight = 100 - left_weight;
    let at = |p: usize| -> Rgb {
        if p >= start && p - start < n {
            band[p - start]
        } else {
            background
        }
    };
    std::array::from_fn(|led| {
        let a = at(n + led);
        let b = at(n + led + 1);
        let f =
            |a: u8, b: u8| ((u16::from(a) * left_weight + u16::from(b) * right_weight) / 100) as u8;
        Rgb::new(f(a.r, b.r), f(a.g, b.g), f(a.b, b.b))
    })
}

/// Deterministic 32-bit randomness for a *single* canonical effect snapshot.
/// Uniform integer sampling emulates floor(k*Math.random()) without depending
/// on another runtime's random implementation or any persistent seed file.
struct LavaRng(u32);
impl LavaRng{
    fn sample(&mut self,limit:u32)->usize{
        let mut x=self.0;
        x^=x<<13;x^=x>>17;x^=x<<5;
        self.0=x;
        ((u64::from(x)*u64::from(limit))>>32) as usize
    }
}
const LAVA_SEGMENTS:usize=14;
struct LavaTimeline{
    keys:[[Rgb;LEDS];LAVA_SEGMENTS+1],
    segment_frames:[usize;LAVA_SEGMENTS],
    count:usize,
}
impl LavaTimeline{
    /// Independent implementation of the official 12-LED random-keyframe
    /// mode. Choose a full or half-scaled palette entry per LED; jitter each
    /// interval by -5..+4 units. The >15-LED clump branch does not apply to Scape.
    /// Close the cycle with the first keyframe, then quantize exactly as the
    /// base renderer: ceil(end / nominalFrames), round each segment / step.
    fn new(seed:u32,speed:u8,nominal_frames:usize,colors:&[Rgb])->Self{
        let mut rng=LavaRng(seed);
        let mut keys=[[Rgb::BLACK;LEDS];LAVA_SEGMENTS+1];
        let mut intervals=[0usize;LAVA_SEGMENTS];
        for i in 0..LAVA_SEGMENTS{
            for led in &mut keys[i]{
                let pick=rng.sample(12);
                let c=colors[pick%6];
                // Uint8Array assignment truncates odd half-brightness bytes.
                *led=if pick<6{c}else{Rgb::new(c.r/2,c.g/2,c.b/2)};
            }
            intervals[i]=(106i32-i32::from(speed)+rng.sample(10) as i32-5) as usize;
        }
        keys[LAVA_SEGMENTS]=keys[0];
        let end:usize=intervals.iter().sum();
        let quantum=end.div_ceil(nominal_frames);
        let segment_frames=intervals.map(|delta|(delta+quantum/2)/quantum);
        let count=segment_frames.iter().sum();
        Self{keys,segment_frames,count}
    }
    fn frame_count(&self)->usize{self.count}
    fn render(&self,index:usize)->[Rgb;LEDS]{
        if self.count==0{return self.keys[0]}
        let mut remain=index%self.count;
        for (i,&n) in self.segment_frames.iter().enumerate(){
            if remain<n{
                // Base renderer first quantizes progress to a whole percent.
                let percent=(100*remain+n/2)/n;
                let amount=percent as f64/100.0;
                let channel=|a:u8,b:u8|{
                    let value=f64::from(a)+(f64::from(b)-f64::from(a))*amount;
                    // Match RGB normalization and positive channel rounding.
                    (value.clamp(0.0,255.0)/255.0*255.0).round() as u8
                };
                return std::array::from_fn(|led|{
                    let a=self.keys[i][led];let b=self.keys[i+1][led];
                    Rgb::new(channel(a.r,b.r),channel(a.g,b.g),channel(a.b,b.b))
                })
            }
            remain-=n;
        }
        self.keys[0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractal_catalog_matches_official_scape_order_and_parameters() {
        let expected=[
            (0,"Northern lights",Effect::Shift,40,"#0074C5 #6E00FA #00FAEB #C940BD #95FDE4 #00F03C"),
            (1,"Summer sky",Effect::Shift,35,"#FFF4A8 #FA9A00 #FA1500 #B040C9 #959EFD #FFFFFF"),
            (2,"Sunset",Effect::Shift,75,"#C60000 #C60000 #E55F00 #E55F00 #C10016 #F400A3"),
            (13,"Starfall",Effect::WaveRipple,3,"#000E07 #77FF22"),
            (12,"Glistening ice",Effect::LavaLamp,15,"#28D0FF #13F3FF #00B7F4 #FFFFFF #C1F0FF #0020DB"),
            (14,"Pink sapphire",Effect::TwoColorFade,75,"#FF0059 #000000"),
            (15,"Lunar mist",Effect::TwoColorFade,75,"#9B9B9B #000000"),
            (3,"Mystic night",Effect::Shift,60,"#560055 #9A00FA #FA00CC #431447 #AC03D2 #3C0042"),
            (11,"Campfire",Effect::LavaLamp,50,"#FF0A00 #0A0500 #FF1E00 #FF3200 #FF5000 #0A0A05"),
            (5,"Radiant dawn",Effect::Shift,45,"#FFA25B #FF9123 #FF9122 #FFC35B #FFA023 #FFC35B"),
        ];
        for (theme,(id,name,effect,speed,palette)) in FractalTheme::ALL.into_iter().zip(expected){
            let settings=theme.settings();
            assert_eq!(theme.official_id(),id);
            assert_eq!(theme.name(),name);
            assert_eq!(settings.effect,effect);assert_eq!(settings.speed,speed);
            assert!(settings.enabled);assert_eq!(settings.brightness,100);
            let actual=settings.colors.iter().map(|c|c.to_hex()).collect::<Vec<_>>().join(" ");
            assert_eq!(actual,palette);
            assert_eq!(settings.colors.as_slice(),theme.colors());
            settings.validate().unwrap();
            assert_eq!(FractalTheme::matching(&settings),Some(theme));
            assert!(settings.preview(0.).is_ok());
            assert!(effect.can_save());
            let data=settings.encode_device_data().unwrap();
            assert_eq!(data[7],effect.mode());
            assert_eq!(data[6],theme.official_id());
            assert!(settings.encode_save().is_ok());
        }
        assert_eq!(FractalTheme::Starfall.settings().wave,WaveSettings{up:6,top:3,down:6,frequency:100});
    }

    #[test]
    fn physical_rgb_plan_uses_official_metadata_id_only_for_exact_cards() {
        for theme in FractalTheme::ALL {
            let settings=theme.settings();
            assert!(settings.effect.can_save(),"Every official card must have its own encoding.");
            let data=settings.encode_device_data().unwrap();
            assert_eq!(data[6],theme.official_id());
            let mut custom=settings.clone();
            custom.brightness=99;
            assert_eq!(custom.encode_device_data().unwrap()[6],CUSTOM_METADATA_ID);
            let plan=settings.encode_device_save().unwrap();
            assert_eq!(plan[0][3],data.iter().copied().fold(0u8,u8::wrapping_add));
            let mut reply=vec![EFFECT_GROUP,0x05,0,48];
            reply.extend_from_slice(&data[..48]);
            assert!(parse_metadata(&reply).unwrap().matches_device_settings(&settings));
            assert!(!parse_metadata(&reply).unwrap().matches_device_settings(&custom));
        }
    }

    #[test]
    fn fractal_matching_uses_existing_json_and_off_preserves_effect() {
        for theme in FractalTheme::ALL {
            let settings=theme.settings();
            let json=serde_json::to_value(&settings).unwrap();
            assert!(json.get("preset_id").is_none());
            let mut loaded:LightingSettings=serde_json::from_value(json).unwrap();
            assert_eq!(loaded,settings);assert_eq!(FractalTheme::matching(&loaded),Some(theme));
            loaded.enabled=false;
            assert_eq!(FractalTheme::matching(&loaded),None);
            assert_eq!(loaded.preview(0.).unwrap(),[Rgb::BLACK;12]);
            assert_eq!(loaded.encode_save().unwrap(),vec![LightingSettings::encode_toggle(false)]);
            loaded.enabled=true;
            assert_eq!(loaded,settings);
            loaded.brightness=99;
            assert_eq!(FractalTheme::matching(&loaded),None);
        }
        let mut star=FractalTheme::Starfall.settings();star.wave.frequency=99;
        assert_eq!(FractalTheme::matching(&star),None);
        let mut still=FractalTheme::NorthernLights.settings();still.wave.frequency=99;
        assert_eq!(FractalTheme::matching(&still),Some(FractalTheme::NorthernLights));
    }


    #[test]
    fn custom_still_has_expected_checksum_frames_and_tail() {
        let s = LightingSettings {
            colors: vec![Rgb::new(4, 8, 16)],
            brightness: 50,
            ..Default::default()
        };
        let p = s.encode_save().unwrap();
        assert_eq!(p.len(), 16);
        // Calculated independently: header+metadata 794; 240×(2+4+8)=3360;
        // total 4154 modulo 256 = 58, 768 bytes, 13 chunks.
        assert_eq!(p[0], [0xA4, 0x01, 1, 58, 0x00, 0x03]);
        assert_eq!(&p[1][..9], &[0xA4, 0x02, 60, 0xA5, 0x5A, 20, 0xFF, 20, 1]);
        assert_eq!(&p[1][9..16], &[64, 1, 100, 4, 8, 16, 50]);
        assert!(p[1][16..51].iter().all(|&b| b == 0));
        assert_eq!(&p[1][51..54], &[2, 4, 8]);
        assert_eq!(p[13][2], 48);
        assert!(p[13][51..].iter().all(|&b| b == 0));
        assert_eq!(p[14], [0xA4, 0x03]);
        assert_eq!(p[15], [0xA4, 0x04, 1]);
        assert_eq!(s.preview(0.0).unwrap(), [Rgb::new(2, 4, 8); 12]);
    }

    #[test]
    fn externally_observed_still_checksum() {
        // Public independent capture of this fixed official preset: A4 01 01 9F 00 03.
        let s = LightingSettings {
            colors: vec![Rgb::new(0, 116, 197)],
            brightness: 100,
            ..Default::default()
        };
        let d = s.encode_effect_data(6).unwrap();
        assert_eq!(d.len(), 768);
        assert_eq!(d.iter().copied().fold(0u8, u8::wrapping_add), 0x9f);
        assert_eq!(
            &d[0..13],
            &[0xA5, 0x5A, 20, 0xff, 20, 1, 6, 1, 100, 0, 116, 197, 100]
        );
    }

    #[test]
    fn shift_and_two_color_frame_counts_match_public_observations() {
        let mut s = LightingSettings {
            speed: 75,
            brightness: 100,
            ..Default::default()
        };
        s.set_effect(Effect::Shift);
        assert_eq!(s.frame_count(), 78);
        let d = s.encode_effect_data(64).unwrap();
        assert_eq!(d.len(), 48 + 78 * 36);
        assert_eq!(d[2], 78);
        assert_eq!(d[5], 4);
        s.set_effect(Effect::TwoColorFade);
        let d = s.encode_effect_data(64).unwrap();
        assert_eq!(d.len(), 48 + 80 * 36);
        assert_eq!(&d[6..9], &[64, 8, 75]);
        assert_eq!(&d[15..17], &[75, 100]);
    }

    #[test]
    fn wave_metadata_preserves_raw_colors_and_frequency() {
        let s = LightingSettings {
            effect: Effect::WaveRipple,
            colors: vec![Rgb::new(20, 40, 60), Rgb::new(200, 100, 50)],
            brightness: 50,
            speed: 80,
            wave: WaveSettings {
                up: 4,
                top: 2,
                down: 6,
                frequency: 35,
            },
            enabled: true,
        };
        let d = s.encode_effect_data(64).unwrap();
        assert_eq!(
            &d[6..23],
            &[
                64, 7, 80, 20, 40, 60, 200, 100, 50, 4, 2, 6, 65, 50, 100, 50, 25
            ]
        );
        assert_eq!(d.len(), 48 + 60 * 36);
    }

    #[test]
    fn breathe_holds_and_transitions_both_colors() {
        let s = LightingSettings {
            effect: Effect::Breathe,
            speed: 100,
            brightness: 100,
            colors: vec![Rgb::new(200, 0, 0), Rgb::new(0, 200, 0)],
            ..Default::default()
        };
        let c = s.scaled_palette();
        assert_eq!(s.render_frame(0, &c), [Rgb::new(200, 0, 0); 12]);
        assert_eq!(s.render_frame(7, &c), [Rgb::new(105, 0, 0); 12]);
        assert_eq!(s.render_frame(8, &c), [Rgb::new(0, 10, 0); 12]);
        assert_eq!(s.render_frame(10, &c), [Rgb::new(0, 200, 0); 12]);
        assert_eq!(s.render_frame(18, &c), [Rgb::new(10, 0, 0); 12]);
    }

    #[test]
    fn all_effects_are_local_and_black_at_zero_brightness() {
        for effect in Effect::ALL {
            let mut s = LightingSettings {
                brightness: 0,
                ..Default::default()
            };
            s.set_effect(effect);
            for speed in [0, 1, 10, 11, 75, 99, 100] {
                s.speed = speed;
                for t in [0.0, 0.049, 0.05, 0.35, 1.0, 30.0, 1_000_000.0] {
                    assert_eq!(s.preview(t).unwrap(), [Rgb::BLACK; 12]);
                }
            }
        }
    }

    #[test]
    fn off_only_selects_zero_and_does_not_replace_saved_effect() {
        let mut s = LightingSettings {
            enabled: false,
            ..Default::default()
        };
        s.set_effect(Effect::LavaLamp);
        assert_eq!(s.preview(0.2).unwrap(), [Rgb::BLACK; 12]);
        assert_eq!(s.encode_save().unwrap(), vec![vec![0xA4, 0x04, 0]]);
        assert_eq!(LightingSettings::encode_toggle(true), vec![0xA4, 0x04, 1]);
    }

    #[test]
    fn lava_seeded_keyframes_preview_and_device_payload_are_identical(){
        for theme in [FractalTheme::GlisteningIce,FractalTheme::Campfire]{
            let s=theme.settings();
            let timeline=s.lava_timeline(&s.scaled_palette());
            assert!(s.effect.can_save()&&!s.effect.has_independent_device_evidence());
            assert_eq!(timeline.keys[0],timeline.keys[LAVA_SEGMENTS]);
            let data=s.encode_device_data().unwrap();
            assert_eq!(data[6],theme.official_id());assert_eq!(data[7],6);
            assert_eq!(data.len(),HEADER_BYTES+usize::from(data[2])*FRAME_BYTES);
            assert_eq!(usize::from(data[2]),timeline.frame_count());
            assert_eq!(s.encode_device_data().unwrap(),data);
            assert!(data[HEADER_BYTES..].chunks_exact(FRAME_BYTES).any(|f|f!=&data[HEADER_BYTES..HEADER_BYTES+FRAME_BYTES]));
            let first=s.preview(0.0).unwrap();
            assert_eq!(first.into_iter().flat_map(Rgb::bytes).collect::<Vec<_>>(),data[HEADER_BYTES..HEADER_BYTES+FRAME_BYTES]);
            for i in 0..timeline.frame_count(){
                let rendered=timeline.render(i).into_iter().flat_map(Rgb::bytes).collect::<Vec<_>>();
                let offset=HEADER_BYTES+i*FRAME_BYTES;
                assert_eq!(rendered,data[offset..offset+FRAME_BYTES]);
            }
        }
    }

    #[test]
    fn lava_all_speeds_have_bounded_actual_frame_count_and_valid_metadata(){
        for theme in [FractalTheme::GlisteningIce,FractalTheme::Campfire]{
            let mut s=theme.settings();
            for speed in 0..=100{
                s.speed=speed;
                let data=s.encode_device_data().unwrap();
                assert!((1..=s.seconds()*FPS+7).contains(&usize::from(data[2])));
                assert!(data.len()<=8192);
                assert_eq!(data[7],6);
                let mut reply=vec![EFFECT_GROUP,0x05,0,48];reply.extend_from_slice(&data[..48]);
                assert!(parse_metadata(&reply).unwrap().matches_device_settings(&s));
                assert_eq!(s.encode_device_data().unwrap(),data);
            }
        }
    }

    #[test]
    fn rejects_invalid_palette_percentages_and_nonfinite_times() {
        let mut s = LightingSettings::default();
        s.colors.push(Rgb::BLACK);
        assert!(s.validate().is_err());
        s.set_effect(Effect::Still);
        s.brightness = 101;
        assert!(s.encode_save().is_err());
        s.brightness = 100;
        s.speed = 255;
        assert!(s.validate().is_err());
        s.speed = 100;
        assert!(s.preview(-1.0).is_err());
        assert!(s.preview(f32::NAN).is_err());
        assert!(s.preview(f32::INFINITY).is_err());
        s.set_effect(Effect::WaveRipple);
        s.wave.up = 26;
        assert!(s.validate().is_err());
        s.wave = WaveSettings {
            up: 0,
            down: 0,
            top: 0,
            frequency: 50,
        };
        assert!(s.validate().is_err());
    }

    #[test]
    fn all_supported_uploads_roundtrip_in_a_pure_mock() {
        for effect in Effect::ALL.into_iter().filter(|e| e.can_save()) {
            let mut s = LightingSettings::default();
            s.set_effect(effect);
            for speed in [0, 10, 55, 75, 100] {
                s.speed = speed;
                let p = s.encode_save().unwrap();
                let len = u16::from_le_bytes([p[0][4], p[0][5]]) as usize;
                let sum = p[0][3];
                assert_eq!(&p[0][..3], &[0xA4, 0x01, 1]);
                let mut reassembled = Vec::new();
                for chunk in &p[1..p.len() - 2] {
                    assert_eq!(chunk.len(), 63);
                    assert_eq!(&chunk[..2], &[0xA4, 0x02]);
                    let n = chunk[2] as usize;
                    assert!((1..=60).contains(&n));
                    assert!(chunk[3 + n..].iter().all(|b| *b == 0));
                    reassembled.extend_from_slice(&chunk[3..3 + n]);
                }
                assert_eq!(p[p.len() - 2], vec![0xA4, 0x03]);
                assert_eq!(p[p.len() - 1], vec![0xA4, 0x04, 1]);
                assert_eq!(len, reassembled.len());
                assert_eq!(reassembled.iter().copied().fold(0u8, u8::wrapping_add), sum);
                assert_eq!(reassembled.len(), 48 + usize::from(reassembled[2]) * 36);
                assert_eq!(reassembled, s.encode_effect_data(64).unwrap());
            }
        }
    }

    #[test]
    fn synthetic_readback_confirms_exact_metadata_not_led_state() {
        for effect in Effect::ALL.into_iter().filter(|e| e.can_save()) {
            let mut s = LightingSettings::default();
            s.set_effect(effect);
            let d = s.encode_effect_data(64).unwrap();
            let mut reply = vec![0xA4, 0x05, 0, 59];
            reply.extend(&d[..59]);
            assert_eq!(encode_get_metadata(), vec![0xA4, 0x05, 1, 0, 0]);
            let parsed = parse_metadata(&reply).unwrap();
            assert_eq!(parsed.effect, effect);
            assert_eq!(parsed.preset_id, 64);
            assert_eq!(parsed.brightness, s.brightness);
            assert_eq!(parsed.colors, s.colors);
            assert!(!parsed.to_settings(false).enabled);
            assert!(parsed.matches_settings(&s));
            let mut other = s.clone();
            other.brightness = (s.brightness + 1) % 101;
            assert!(!parsed.matches_settings(&other));
            let mut mismatched = reply.clone();
            mismatched[10] ^= 1;
            assert!(!parse_metadata(&mismatched).unwrap().matches_settings(&s));
            assert!(parse_metadata(&reply[..51]).is_err());
            let mut wrong = reply.clone();
            wrong[1] = 4;
            assert!(parse_metadata(&wrong).is_err());
            wrong = reply.clone();
            wrong[2] = 1;
            assert!(parse_metadata(&wrong).is_err());
            wrong = reply.clone();
            wrong[3] = 40;
            assert!(parse_metadata(&wrong).is_err());
            wrong = reply.clone();
            wrong[4] = 0;
            assert!(parse_metadata(&wrong).is_err());
            wrong = reply.clone();
            wrong[11] = 255;
            assert!(parse_metadata(&wrong).is_err());
        }
    }
    #[test]
    fn text_colors_and_backward_compatible_defaults() {
        assert_eq!(Rgb::from_hex("#0a1Bf9").unwrap().to_hex(), "#0A1BF9");
        assert!(Rgb::from_hex("#00£00").is_err());
        assert!(Rgb::from_hex("bad").is_err());
        let previous = r#"{"effect":"Still","enabled":true,"brightness":50,"speed":20,"colors":[{"r":1,"g":2,"b":3}]}"#;
        let s: LightingSettings = serde_json::from_str(previous).unwrap();
        assert_eq!(s.wave, WaveSettings::default());
        assert!(s.validate().is_ok());
    }
}
