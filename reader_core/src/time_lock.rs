//! Development UI, cache diagnostics, and the game-specific seed clocks.
use crate::pnp::{self, Button};
use alloc::{format, string::String};
use core::fmt::Write;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use time_lock_core::{
    clock::{Clock, Mode},
    date::{from_1900_ms, to_1900_ms, DateTime},
    gen7::Gen7Profile,
    preset::{Preset, MAX_PRESET_BYTES, TITLES},
    trace::{Event, Observation, Trace},
};

extern "C" {
    fn host_tl_platform_init() -> i32;
    fn host_tl_tick() -> u64;
    fn host_tl_real_ms() -> i64;
    fn host_tl_lock();
    fn host_tl_unlock();
    fn host_tl_load(title: u64, backup: u32, out: *mut u8, capacity: u32) -> i32;
    fn host_tl_save(title: u64, bytes: *const u8, length: u32) -> i32;
    fn host_tl_export(title: u64, session: u64, bytes: *const u8, length: u32) -> i32;
}

const TICK_HZ: u32 = 268_123_480;
const TRACE_CAPACITY: usize = 32;

struct Guard;
impl Guard {
    fn lock() -> Self {
        unsafe { host_tl_lock() };
        Self
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        unsafe { host_tl_unlock() };
    }
}

static mut TRACE: Trace<TRACE_CAPACITY> = Trace::new();
static mut SESSION: u64 = 0;
static PLATFORM_READY: AtomicBool = AtomicBool::new(false);
static mut LAST_Y_GAME_TIME_CACHE: u64 = u64::MAX;
static Y_FRAMES: YFrames = YFrames::new();
static mut Y_SEED_CLOCK: YSeedClock = YSeedClock { target_ms: None };
static mut GEN7_SEED_OVERRIDE: Option<Gen7SeedCapture> = None;
static mut LAST_GEN7_SEED: Option<Gen7SeedCapture> = None;

const Y_TITLE_ID: u64 = 0x0004000000055E00;
const Y_GAME_TIME_CACHE: u32 = 0x005D45E0;

fn tick() -> u64 {
    unsafe { host_tl_tick() }
}
fn real_ms() -> i64 {
    unsafe { host_tl_real_ms() }
}

fn observe(event: Event, game_ms: i64, value: u64) {
    // Read OS time outside the short state lock. Never allocate or write SD here.
    let tick = tick();
    let real_ms = real_ms();
    let _guard = Guard::lock();
    unsafe {
        if SESSION == 0 {
            SESSION = tick;
        }
        TRACE.push(Observation {
            event,
            session: SESSION as u32,
            tick,
            real_ms,
            game_ms,
            value,
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Gen7SeedInputs {
    pub calendar_ms: u64,
    pub ticks: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Gen7SeedCapture {
    pub used: Gen7SeedInputs,
    // Snapshot the offset at seeding. A later edit is for the next launch.
    pub locked_offset_ms: Option<u32>,
}

impl Gen7SeedCapture {
    pub(crate) fn profile(self, game_start_ms: u64) -> Option<(DateTime, Gen7Profile)> {
        let (start_ms, offset_ms) = if let Some(offset) = self.locked_offset_ms {
            (self.used.calendar_ms.checked_sub(u64::from(offset))?, offset)
        } else {
            // Use the original Citra page's whole-second launch estimate, including
            // the 3GX flash delay. Never wrap an offset too large for TimeFinder.
            let start = (game_start_ms / 1000 * 1000).saturating_sub(1000);
            let offset = self.used.calendar_ms.checked_sub(start)?;
            (start, u32::try_from(offset).ok()?)
        };
        let start = DateTime::from_epoch_ms(start_ms.try_into().ok()?).ok()?;
        // Both PokeReader's original display and Profile7 use the low word.
        Some((start, Gen7Profile { tick: self.used.ticks as u32, offset_ms }))
    }
}

fn gen7_preset_inputs(preset: &Preset, at_launch: bool) -> Option<Gen7SeedCapture> {
    if !preset.enabled || preset.initial_mode != Mode::Frozen || (at_launch && !preset.reuse) {
        return None;
    }
    let profile = preset.gen7?;
    Some(Gen7SeedCapture {
        used: Gen7SeedInputs {
            calendar_ms: profile.calendar_ms(preset.target).ok()?,
            ticks: u64::from(profile.tick),
        },
        locked_offset_ms: Some(profile.offset_ms),
    })
}

pub(crate) fn prepare_gen7_seed_preset(title: u64) {
    if ensure_platform_ready() {
        let (preset, _) = load_preset(title);
        let _guard = Guard::lock();
        unsafe { GEN7_SEED_OVERRIDE = gen7_preset_inputs(&preset, true) };
    }
}

pub(crate) fn observe_gen7_seed_inputs(native: Gen7SeedInputs) -> Option<Gen7SeedInputs> {
    if !PLATFORM_READY.load(Ordering::Acquire) {
        return None;
    }
    let override_inputs = {
        let _guard = Guard::lock();
        unsafe {
            let override_inputs = GEN7_SEED_OVERRIDE;
            LAST_GEN7_SEED = Some(override_inputs.unwrap_or(Gen7SeedCapture {
                used: native,
                locked_offset_ms: None,
            }));
            override_inputs.map(|capture| capture.used)
        }
    };
    observe(Event::SeedInput, i64::try_from(native.calendar_ms).unwrap_or(-1), native.ticks);
    if let Some(inputs) = override_inputs {
        observe(Event::Gen7SeedOverride, inputs.calendar_ms as i64, inputs.ticks);
    }
    override_inputs
}

pub(crate) fn last_gen7_seed_capture() -> Option<Gen7SeedCapture> {
    if !PLATFORM_READY.load(Ordering::Acquire) {
        return None;
    }
    let _guard = Guard::lock();
    unsafe { LAST_GEN7_SEED }
}

fn gen7_seed_clock_active() -> bool {
    if !crate::gen7::seed_hook_installed() || !PLATFORM_READY.load(Ordering::Acquire) {
        return false;
    }
    let _guard = Guard::lock();
    unsafe { GEN7_SEED_OVERRIDE.is_some() }
}

pub fn observe_seed(seed: u32) {
    observe(Event::SeedObserved, -1, u64::from(seed));
}

fn y_title_loaded() -> bool {
    pnp::title_id() == Y_TITLE_ID && matches!(crate::title::loaded_title(), Ok(crate::title::LoadedTitle::Y))
}

const NO_FRAME: u32 = u32::MAX;
const LOGIC_HZ: i64 = 60;
// Discard an A press that skipped an intro or was ignored at the title.
const CONFIRM_WINDOW: u32 = 3 * LOGIC_HZ as u32;

struct YFrames {
    current: AtomicU32,
    selected: AtomicU32,
    last_confirm: AtomicU32,
}

impl YFrames {
    const fn new() -> Self {
        Self {
            current: AtomicU32::new(0),
            selected: AtomicU32::new(NO_FRAME),
            last_confirm: AtomicU32::new(NO_FRAME),
        }
    }

    fn advance(&self, confirm: bool) {
        let frame = self.current.fetch_add(1, Ordering::Relaxed);
        if confirm {
            // Only an explicit paused A+R or A+L selects an input frame.
            self.selected.store(frame, Ordering::Release);
        }
    }

    fn take_seed_frame(&self, is_boot: bool) -> u32 {
        let selected = self.selected.swap(NO_FRAME, Ordering::AcqRel);
        self.last_confirm.store(NO_FRAME, Ordering::Relaxed);
        if is_boot {
            self.current.store(0, Ordering::Relaxed);
            return 0;
        }
        let now = self.current.load(Ordering::Relaxed);
        if selected != NO_FRAME && now.wrapping_sub(selected) <= CONFIRM_WINDOW {
            selected
        } else {
            now
        }
    }
}

pub fn y_seed_frame() -> u32 {
    Y_FRAMES.current.load(Ordering::Relaxed)
}

pub fn advance_y_seed_frame(confirm: bool) {
    Y_FRAMES.advance(confirm);
}

pub fn last_y_confirm_frame() -> Option<u32> {
    let frame = Y_FRAMES.last_confirm.load(Ordering::Relaxed);
    (frame != NO_FRAME).then_some(frame)
}

struct YSeedClock {
    target_ms: Option<i64>,
}

impl YSeedClock {
    fn set_preset(&mut self, preset: &Preset) {
        self.target_ms = if preset.enabled && preset.initial_mode == Mode::Frozen {
            preset.target.to_epoch_ms().ok()
        } else {
            None
        };
    }

    fn seed_time(&self, frame: u32) -> Option<(i64, u64)> {
        // Convert the entire count once so fractional milliseconds never drift.
        let game_ms = self.target_ms?.checked_add(i64::from(frame) * 1000 / LOGIC_HZ)?;
        Some((game_ms, to_1900_ms(game_ms).ok()? as u64))
    }
}

fn ensure_platform_ready() -> bool {
    // Setup, like preset IO, is owned by the frame thread.
    if !PLATFORM_READY.load(Ordering::Acquire) && unsafe { host_tl_platform_init() } == 0 {
        PLATFORM_READY.store(true, Ordering::Release);
    }
    PLATFORM_READY.load(Ordering::Acquire)
}

fn set_y_seed_preset(preset: &Preset) {
    if crate::gen6::seed_hook_installed() && PLATFORM_READY.load(Ordering::Acquire) {
        let _guard = Guard::lock();
        unsafe { Y_SEED_CLOCK.set_preset(preset) };
    }
}

pub fn load_gen6_seed_preset_on_frame() {
    static mut LOADED: bool = false;
    if crate::gen6::seed_hook_installed() && !unsafe { LOADED } && ensure_platform_ready() {
        unsafe { LOADED = true };
        let (preset, _) = load_preset(pnp::title_id());
        if preset.reuse {
            set_y_seed_preset(&preset);
        }
    }
}

pub fn override_y_os_time_call(regs: &mut [u32], is_boot: bool) -> bool {
    // A cold boot may precede the first safe SD read. Still reset the frame origin.
    let frame = Y_FRAMES.take_seed_frame(is_boot);
    if !PLATFORM_READY.load(Ordering::Acquire) {
        return false;
    }
    let time = {
        let _guard = Guard::lock();
        unsafe { Y_SEED_CLOCK.seed_time(frame) }
    };
    let Some((game_ms, os_ms)) = time else {
        return false;
    };
    // The game's CFG calendar correction follows this native r0:r1 return.
    regs[0] = os_ms as u32;
    regs[1] = (os_ms >> 32) as u32;
    if !is_boot {
        Y_FRAMES.last_confirm.store(frame, Ordering::Relaxed);
    }
    observe(Event::SeedTimeHook, game_ms, u64::from(frame));
    true
}

fn y_seed_clock_active() -> bool {
    if !crate::gen6::seed_hook_installed() || !PLATFORM_READY.load(Ordering::Acquire) {
        return false;
    }
    let _guard = Guard::lock();
    unsafe { Y_SEED_CLOCK.target_ms.is_some() }
}

/// Read-only diagnostic for the Pokémon Y update-5 calendar cache.
/// The address and value are recorded only when the cache changes; no game
/// memory is written and no adapter is installed.
pub fn observe_y_game_time_cache() {
    if pnp::title_id() != Y_TITLE_ID
        || !y_title_loaded()
        || !pnp::is_memory_mapped(Y_GAME_TIME_CACHE)
        || !pnp::is_memory_mapped(Y_GAME_TIME_CACHE + 7)
    {
        return;
    }
    let bytes = pnp::read_array::<8>(Y_GAME_TIME_CACHE);
    let value = u64::from_le_bytes(bytes);
    unsafe {
        if LAST_Y_GAME_TIME_CACHE == value {
            return;
        }
        LAST_Y_GAME_TIME_CACHE = value;
    }
    observe(Event::GameTimeCache, i64::try_from(value).unwrap_or(-1), value);
}

fn load_preset(title: u64) -> (Preset, &'static str) {
    let mut buffer = [0u8; MAX_PRESET_BYTES];
    let mut had_error = false;
    for backup in 0..=1 {
        let count = unsafe { host_tl_load(title, backup, buffer.as_mut_ptr(), buffer.len() as u32) };
        if count > 0 && count as usize <= buffer.len() {
            if let Ok(preset) = Preset::parse(&buffer[..count as usize], title) {
                return (
                    preset,
                    if backup == 0 {
                        "Preset loaded"
                    } else {
                        "Recovered backup; save to repair"
                    },
                );
            }
            had_error = true;
        } else if count < 0 {
            had_error = true;
        }
    }
    let mut preset = Preset::new(title);
    if let Ok(now) = from_1900_ms(real_ms()).and_then(DateTime::from_epoch_ms) {
        preset.target = now;
        preset.target.millisecond = 0;
    }
    (
        preset,
        if had_error {
            "Preset invalid/read failed; disabled"
        } else {
            "New preset (not saved)"
        },
    )
}

fn save_preset(preset: Preset) -> bool {
    if preset.validate().is_err() {
        return false;
    }
    let bytes = format!("{}", preset);
    unsafe { host_tl_save(preset.title_id, bytes.as_ptr(), bytes.len() as u32) == 0 }
}

fn export_trace() -> bool {
    let (trace, session) = {
        let _guard = Guard::lock();
        unsafe {
            if SESSION == 0 {
                SESSION = tick();
            }
            (TRACE, SESSION)
        }
    };
    let clock_mode = if y_seed_clock_active() {
        if pnp::title_id() == Y_TITLE_ID { "y-seed-frames" } else { "gen6-seed-frames" }
    } else if gen7_seed_clock_active() {
        "gen7-time-finder"
    } else {
        "original"
    };
    let mut text = format!("# PokeReader {} {}\n# title={:016X},remaster={},session={}\n# game_clock={},adapter=unverified,dropped={}\n# real_ms_epoch=1900,game_ms_epoch=2000,unknown_game_ms=-1\nevent,session,tick,real_ms,game_ms,value\n",
        crate::VERSION, crate::GIT_HASH, pnp::title_id(), pnp::update_version(), session, clock_mode, trace.dropped());
    for entry in trace.entries() {
        let _ = writeln!(
            text,
            "{:?},{},{},{},{},{}",
            entry.event, entry.session, entry.tick, entry.real_ms, entry.game_ms, entry.value
        );
    }
    unsafe { host_tl_export(pnp::title_id(), session, text.as_ptr(), text.len() as u32) == 0 }
}

const FIELDS: [&str; 11] = [
    "Year",
    "Month",
    "Day",
    "Hour",
    "Minute",
    "Second",
    "Millisecond",
    "Enable seed clock",
    "Initial mode",
    "Reuse on full boot",
    "Preview step (ms)",
];
const STEPS: [i64; 6] = [-60_000, -1000, -1, 1, 1000, 60_000];
const GEN7_TICK_FIELD: usize = FIELDS.len();
const GEN7_OFFSET_FIELD: usize = GEN7_TICK_FIELD + 1;

fn adjust_digit(value: u32, digit: u32, radix: u32, delta: i16) -> Option<u32> {
    let place = radix.pow(digit);
    let previous = (value / place) % radix;
    let next = (previous as i32 + i32::from(delta)).rem_euclid(radix as i32) as u32;
    (value - previous * place).checked_add(next.checked_mul(place)?)
}

struct Editor {
    preset: Preset,
    preview: Clock,
    field: usize,
    step: usize,
    message: &'static str,
    dirty: bool,
    fault: bool,
    profile_digit: u32,
    capture_failed: bool,
}

impl Editor {
    fn new() -> Self {
        let (preset, message) = load_preset(pnp::title_id());
        let mut preview = Clock::new(TICK_HZ).unwrap();
        let _ = preview.start_session(
            preset.target.to_epoch_ms().unwrap_or(0),
            preset.initial_mode,
            tick(),
        );
        Self {
            preset,
            preview,
            field: 0,
            step: 3,
            message,
            dirty: false,
            fault: false,
            profile_digit: 0,
            capture_failed: false,
        }
    }

    fn profile_radix(&self) -> Option<(u32, u32)> {
        match self.field {
            GEN7_TICK_FIELD => Some((16, 8)),
            GEN7_OFFSET_FIELD => Some((10, 10)),
            _ => None,
        }
    }

    fn move_field(&mut self, delta: isize) {
        let count = FIELDS.len() + if self.preset.gen7.is_some() { 2 } else { 0 };
        self.field = (self.field as isize + delta).rem_euclid(count as isize) as usize;
        self.profile_digit = 0;
    }

    fn edit(&mut self, delta: i16) {
        if let Some((radix, _)) = self.profile_radix() {
            let profile = self.preset.gen7.as_mut().unwrap();
            let value = if self.field == GEN7_TICK_FIELD { &mut profile.tick } else { &mut profile.offset_ms };
            let Some(edited) = adjust_digit(*value, self.profile_digit, radix, delta) else {
                self.message = "Offset exceeds 4294967295 ms";
                return;
            };
            *value = edited;
        } else if self.field < 7 {
            match self.preset.target.edit(self.field, delta) {
                Ok(target) => self.preset.target = target,
                Err(_) => {
                    self.message = "Invalid date/range; unchanged";
                    return;
                }
            }
        } else {
            match self.field {
                7 => self.preset.enabled = !self.preset.enabled,
                8 => {
                    self.preset.initial_mode = if self.preset.initial_mode == Mode::Frozen {
                        Mode::Running
                    } else {
                        Mode::Frozen
                    }
                }
                9 => self.preset.reuse = !self.preset.reuse,
                _ => {
                    self.step = (self.step as i16 + delta).rem_euclid(STEPS.len() as i16) as usize;
                    return;
                }
            }
        }
        self.dirty = true;
        self.message = "Edited; A saves preset";
    }

    fn save(&mut self, preset: Preset) -> bool {
        if !save_preset(preset) {
            self.message = "Save failed; previous preset kept";
            return false;
        }
        self.preset = preset;
        self.dirty = false;
        self.capture_failed = false;
        self.message = "Preset saved";
        set_y_seed_preset(&preset);
        if crate::gen7::seed_hook_installed() {
            let _guard = Guard::lock();
            unsafe { GEN7_SEED_OVERRIDE = gen7_preset_inputs(&preset, false) };
        }
        true
    }

    fn update_capture(&mut self, start: DateTime, profile: Gen7Profile, save: bool) -> &'static str {
        const SAVED: &str = "Pair saved. Set time in Time control.";
        // Repeated taps must not reset a search result already entered for this pair.
        if !self.dirty
            && self.preset.gen7 == Some(profile)
            && gen7_preset_inputs(&self.preset, true).is_some()
        {
            return SAVED;
        }
        if save {
            let preset = Preset {
                target: start,
                gen7: Some(profile),
                enabled: true,
                initial_mode: Mode::Frozen,
                reuse: true,
                ..self.preset
            };
            if self.save(preset) {
                self.field = 0;
                self.profile_digit = 0;
                self.reset_preview();
                return SAVED;
            }
            self.capture_failed = true;
        }
        if self.capture_failed {
            "Save failed. A to retry."
        } else {
            "A: Lock pair and save launch time"
        }
    }

    fn reset_preview(&mut self) {
        let result = self.preview.start_session(
            self.preset.target.to_epoch_ms().unwrap_or(0),
            self.preset.initial_mode,
            tick(),
        );
        self.fault = result.is_err();
    }

    fn update(&mut self) {
        if pnp::is_just_pressed(Button::L) {
            self.move_field(-1);
        } else if pnp::is_just_pressed(Button::R) {
            self.move_field(1);
        } else if pnp::is_just_pressed(Button::Dup) {
            self.edit(1);
        } else if pnp::is_just_pressed(Button::Ddown) {
            self.edit(-1);
        } else if pnp::is_just_pressed(Button::A) {
            self.save(self.preset);
        } else if pnp::is_just_pressed(Button::X) {
            let result = if self.fault {
                Err(time_lock_core::clock::ClockError::TickRegression)
            } else if self.preview.mode() == Mode::Frozen {
                self.preview.release(tick())
            } else {
                self.preview.freeze(tick())
            };
            self.message = if result.is_ok() {
                "Preview only; game unchanged"
            } else {
                "Clock fault; SELECT resets preview"
            };
            observe(Event::PreviewCommand, -1, 0);
        } else if pnp::is_just_pressed(Button::B) {
            if let Some((_, digits)) = self.profile_radix() {
                self.profile_digit = (self.profile_digit + 1) % digits;
                return;
            }
            self.message = if self.preview.step(STEPS[self.step]).is_ok() {
                "Preview step applied"
            } else {
                "Step rejected; freeze preview first"
            };
        } else if pnp::is_just_pressed(Button::Select) {
            self.reset_preview();
            self.message = "Preview reset; game unchanged";
        } else if pnp::is_just_pressed(Button::Y) {
            self.message = if export_trace() {
                "Log exported to time-lock/logs"
            } else {
                "Log export failed"
            };
        }
    }

    fn draw(&mut self, is_locked: bool) {
        pnp::set_print_max_len(40);
        pnp::println!("Time control - DEVELOPMENT");
        pnp::println!(
            "Seed clock: {}",
            if y_seed_clock_active() {
                "START TIME + FRAMES"
            } else if gen7_seed_clock_active() {
                "3DSTIMEFINDER"
            } else {
                "ORIGINAL"
            }
        );
        pnp::println!(
            "Start time{}: {}",
            if self.dirty { "*" } else { "" },
            self.preset.target
        );
        pnp::println!(
            "Request:{}  {:?}  Reuse:{}",
            self.preset.enabled,
            self.preset.initial_mode,
            self.preset.reuse
        );
        let now = self.preview.read(tick());
        match now.and_then(|ms| DateTime::from_epoch_ms(ms).map_err(Into::into)) {
            Ok(date) if !self.fault => pnp::println!("Preview {:?}: {}", self.preview.mode(), date),
            _ => {
                self.fault = true;
                pnp::println!("Preview clock fault: SELECT to reset");
            }
        }
        if let Some(profile) = self.preset.gen7 {
            pnp::println!("Tick {:08X}   Offset {} ms", profile.tick, profile.offset_ms);
            if let Ok(seed) = profile.initial_seed(self.preset.target) {
                pnp::println!("Expected seed: {:08X}", seed);
            }
            if !crate::gen7::seed_hook_installed() {
                pnp::println!("Gen7 seed hook unavailable");
            } else {
                pnp::println!("Soft reset needs Reuse:true");
            }
        }
        if self.profile_radix().is_some() {
            let field = if self.field == GEN7_TICK_FIELD { "Tick" } else { "Offset" };
            pnp::println!("Field: {} digit {} from right", field, self.profile_digit + 1);
        } else {
            pnp::println!("Field: {}", FIELDS[self.field]);
        }
        pnp::println!("Step: {:+} ms (preview)", STEPS[self.step]);
        pnp::println!("L/R field; Up/Down edit");
        pnp::println!("A save; X preview freeze/run");
        if self.profile_radix().is_some() {
            pnp::println!("B next digit; SELECT reset; Y log");
        } else {
            pnp::println!("B step; SELECT reset; Y export log");
        }
        if crate::gen6::seed_hook_installed() {
            pnp::println!("Seed clock needs Request + Frozen");
        }
        pnp::println!("{}", self.message);
        if is_locked {
            pnp::println!("Inputs locked (X+Y to unlock)");
        }
    }
}

// Both menus run on the frame thread. Keep one editor so visiting Time control
// before capturing a pair cannot later restore stale profile values.
fn with_editor<T>(action: impl FnOnce(&mut Editor) -> T) -> T {
    static mut EDITOR: Option<Editor> = None;
    action(unsafe { EDITOR.get_or_insert_with(Editor::new) })
}

pub(crate) fn update_gen7_capture(start: DateTime, profile: Gen7Profile, save: bool) -> &'static str {
    with_editor(|editor| editor.update_capture(start, profile, save))
}

pub fn update_and_draw(is_locked: bool) {
    ensure_platform_ready();
    with_editor(|editor| {
        if !is_locked {
            editor.update();
        }
        editor.draw(is_locked);
    });
}

/// Shared preset editor ABI for the native 3DS configurator. Returns byte count or -1.
/// field=-1 validates/reformats, 0..6 edits date fields, 7..9 toggles settings.
#[no_mangle]
pub unsafe extern "C" fn tl_preset_edit(
    title: u64,
    input: *const u8,
    length: u32,
    field: i32,
    delta: i32,
    output: *mut u8,
    capacity: u32,
) -> i32 {
    if input.is_null() || output.is_null() || length as usize > MAX_PRESET_BYTES {
        return -1;
    }
    let bytes = core::slice::from_raw_parts(input, length as usize);
    let mut preset = match Preset::parse(bytes, title) {
        Ok(p) => p,
        Err(_) => return -1,
    };
    if (0..=6).contains(&field) {
        let delta = match i16::try_from(delta) {
            Ok(n) => n,
            Err(_) => return -1,
        };
        preset.target = match preset.target.edit(field as usize, delta) {
            Ok(d) => d,
            Err(_) => return -1,
        };
    } else {
        match field {
            -1 => {}
            7 => preset.enabled = !preset.enabled,
            8 => {
                preset.initial_mode = if preset.initial_mode == Mode::Frozen {
                    Mode::Running
                } else {
                    Mode::Frozen
                }
            }
            9 => preset.reuse = !preset.reuse,
            _ => return -1,
        }
    }
    copy_preset(preset, output, capacity)
}

unsafe fn copy_preset(preset: Preset, output: *mut u8, capacity: u32) -> i32 {
    if preset.validate().is_err() || output.is_null() {
        return -1;
    }
    let text: String = format!("{}", preset);
    if text.len() > capacity as usize {
        return -1;
    }
    core::ptr::copy_nonoverlapping(text.as_ptr(), output, text.len());
    text.len() as i32
}

#[no_mangle]
pub unsafe extern "C" fn tl_preset_default(
    title: u64,
    now_1900_ms: i64,
    output: *mut u8,
    capacity: u32,
) -> i32 {
    if !TITLES.iter().any(|(id, _, _)| *id == title) {
        return -1;
    }
    let mut preset = Preset::new(title);
    if let Ok(date) = from_1900_ms(now_1900_ms).and_then(DateTime::from_epoch_ms) {
        preset.target = date;
        preset.target.millisecond = 0;
    }
    copy_preset(preset, output, capacity)
}

#[cfg(feature = "test_stubs")]
mod stubs {
    #[no_mangle]
    extern "C" fn host_tl_platform_init() -> i32 {
        0
    }
    #[no_mangle]
    extern "C" fn host_tl_tick() -> u64 {
        0
    }
    #[no_mangle]
    extern "C" fn host_tl_real_ms() -> i64 {
        0
    }
    #[no_mangle]
    extern "C" fn host_tl_lock() {}
    #[no_mangle]
    extern "C" fn host_tl_unlock() {}
    #[no_mangle]
    extern "C" fn host_tl_load(_: u64, _: u32, _: *mut u8, _: u32) -> i32 {
        0
    }
    #[no_mangle]
    extern "C" fn host_tl_save(_: u64, _: *const u8, _: u32) -> i32 {
        -1
    }
    #[no_mangle]
    extern "C" fn host_tl_export(_: u64, _: u64, _: *const u8, _: u32) -> i32 {
        -1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_clock_uses_native_epoch_and_total_frame_count() {
        let mut clock = YSeedClock { target_ms: None };
        let mut preset = Preset::new(Y_TITLE_ID);
        preset.enabled = true;
        preset.target = DateTime::parse("2000-01-10T12:25:40.000").unwrap();
        assert_eq!(clock.seed_time(395), None);
        clock.set_preset(&preset);
        for (frame, delta) in [
            (0, 0),
            (1, 16),
            (60, 1000),
            (394, 6566),
            (395, 6583),
            (396, 6600),
            (216_000, 3_600_000),
        ] {
            assert_eq!(
                clock.seed_time(frame),
                Some((822_340_000 + delta, 3_156_495_940_000 + delta as u64))
            );
        }
        preset.initial_mode = Mode::Running;
        clock.set_preset(&preset);
        assert_eq!(clock.seed_time(395), None);
        preset.initial_mode = Mode::Frozen;
        preset.enabled = false;
        clock.set_preset(&preset);
        assert_eq!(clock.seed_time(395), None);
        preset.enabled = true;
        preset.target = DateTime::parse("2099-12-31T23:59:59.999").unwrap();
        clock.set_preset(&preset);
        assert_eq!(clock.seed_time(1), None);
    }

    #[test]
    fn frame_395_repeats_after_boot_despite_different_transition_lengths() {
        let frames = YFrames::new();
        let clock = YSeedClock {
            target_ms: Some(822_340_000),
        };
        for delay in [0, 1, 7, 17, 90] {
            assert_eq!(frames.take_seed_frame(true), 0);
            for _ in 0..395 {
                frames.advance(false);
            }
            frames.advance(true);
            for _ in 0..delay {
                frames.advance(false);
            }
            let selected = frames.take_seed_frame(false);
            assert_eq!(selected, 395);
            assert_eq!(clock.seed_time(selected).unwrap().0, 822_346_583);
            // B to title continues the live clock; no stale selection on re-entry.
            frames.advance(false);
            assert_eq!(frames.take_seed_frame(false), 397 + delay);
        }
    }

    #[test]
    fn expired_selection_and_soft_reset_cannot_replay_an_old_frame() {
        let frames = YFrames::new();
        frames.advance(true);
        for _ in 0..CONFIRM_WINDOW {
            frames.advance(false);
        }
        assert_eq!(frames.take_seed_frame(false), CONFIRM_WINDOW + 1);
        frames.advance(true);
        assert_eq!(frames.take_seed_frame(true), 0);
        frames.advance(false);
        assert_eq!(frames.take_seed_frame(false), 1);
    }

    #[test]
    fn gen7_startup_requires_enabled_frozen_and_reuse() {
        let mut preset = Preset::new(0x00040000001B5000);
        preset.target = DateTime::parse("2000-01-10T12:25:40.000").unwrap();
        assert_eq!(gen7_preset_inputs(&preset, true), None);
        preset.enabled = true;
        assert_eq!(
            gen7_preset_inputs(&preset, true),
            Some(Gen7SeedCapture {
                used: Gen7SeedInputs { calendar_ms: 822_340_055, ticks: 0x041D9CB9 },
                locked_offset_ms: Some(55),
            })
        );
        preset.reuse = false;
        assert_eq!(gen7_preset_inputs(&preset, true), None);
        assert!(gen7_preset_inputs(&preset, false).is_some());
        preset.initial_mode = Mode::Running;
        assert_eq!(gen7_preset_inputs(&preset, false), None);
    }

    #[test]
    fn gen7_capture_matches_the_original_display_and_survives_a_new_launch() {
        let native = Gen7SeedCapture {
            used: Gen7SeedInputs { calendar_ms: 822_342_247, ticks: 0xA1B2_C3D4_0038_EAC2 },
            locked_offset_ms: None,
        };
        let (start, profile) = native.profile(822_341_739).unwrap();
        assert_eq!(start, DateTime::parse("2000-01-10T12:25:40.000").unwrap());
        assert_eq!(profile, Gen7Profile { tick: 0x0038_EAC2, offset_ms: 2247 });
        assert_eq!(profile.calendar_ms(start), Ok(native.used.calendar_ms));
        // 3DSTimeFinder v1.1.0 SHA256::hash with the high word cleared.
        assert_eq!(profile.initial_seed(start), Ok(0x80E1_7FB4));
        for (title, _, _) in TITLES.into_iter().skip(4) {
            let mut preset = Preset::new(title);
            preset.target = start;
            preset.gen7 = Some(profile);
            preset.enabled = true;
            let saved = format!("{}", preset);
            let mut loaded = Preset::parse(saved.as_bytes(), title).unwrap();
            let applied = gen7_preset_inputs(&loaded, true).unwrap();
            assert_eq!(applied.used.ticks, 0x0038_EAC2);
            assert_eq!(applied.used.calendar_ms, native.used.calendar_ms);
            assert_eq!(applied.profile(1_234_567_890), Some((start, profile)));
            loaded.target = start.edit(5, 1).unwrap();
            let next = gen7_preset_inputs(&loaded, true).unwrap();
            assert_eq!(next.used.calendar_ms, native.used.calendar_ms + 1000);
            assert_eq!(next.profile(0), Some((loaded.target, profile)));
            assert_eq!(applied.profile(0), Some((start, profile)));
        }
    }

    #[test]
    fn gen7_capture_checks_boundaries_without_wrapping_the_offset() {
        let mut sample = Gen7SeedCapture {
            used: Gen7SeedInputs { calendar_ms: 55, ticks: 0x0038_EAC2 },
            locked_offset_ms: None,
        };
        let (start, profile) = sample.profile(700).unwrap();
        assert_eq!(start, DateTime::EPOCH);
        assert_eq!(profile.offset_ms, 55);
        assert_eq!(profile.tick as u64, sample.used.ticks);
        assert_eq!(sample.profile(2000), None);
        sample.used.calendar_ms = u64::from(u32::MAX) + 1;
        assert_eq!(sample.profile(0), None);
        sample.used.calendar_ms = 86_400_005;
        let (start, profile) = sample.profile(86_400_002).unwrap();
        assert_eq!(start, DateTime::parse("2000-01-01T23:59:59.000").unwrap());
        assert_eq!(profile.offset_ms, 1005);
        assert_eq!(profile.calendar_ms(start), Ok(86_400_005));
    }

    #[test]
    #[cfg(feature = "test_stubs")]
    fn gen7_capture_failed_save_keeps_the_editor_and_draft() {
        let mut editor = Editor::new();
        editor.preset = Preset::new(0x00040000001B5000);
        editor.edit(1);
        let draft = editor.preset;
        let preview = editor.preview;
        let profile = Gen7Profile { tick: 0x0038_EAC2, offset_ms: 2247 };
        let message = editor.update_capture(DateTime::EPOCH, profile, true);
        assert!(message.contains("failed"));
        assert_eq!(editor.preset, draft);
        assert_eq!(editor.preview, preview);
        assert!(editor.dirty);
        assert!(editor.update_capture(DateTime::EPOCH, profile, false).contains("failed"));
    }

    #[test]
    fn changes_one_profile_digit_and_rejects_offset_overflow() {
        assert_eq!(adjust_digit(0x041D9CB9, 0, 16, 1), Some(0x041D9CBA));
        assert_eq!(adjust_digit(0x041D9CB9, 7, 16, -1), Some(0xF41D9CB9));
        assert_eq!(adjust_digit(55, 0, 10, 1), Some(56));
        assert_eq!(adjust_digit(u32::MAX, 9, 10, 1), None);
    }

    #[test]
    fn configurator_uses_the_same_strict_parser() {
        for (title, _, _) in TITLES {
            let mut input = [0u8; MAX_PRESET_BYTES];
            let mut output = [0u8; MAX_PRESET_BYTES];
            let count = unsafe { tl_preset_default(title, 3_155_673_600_000, input.as_mut_ptr(), 512) };
            assert!(count > 0);
            let old = Preset::parse(&input[..count as usize], title).unwrap();
            assert!(!old.enabled);
            let edited = unsafe {
                tl_preset_edit(
                    title,
                    input.as_ptr(),
                    count as u32,
                    0,
                    1,
                    output.as_mut_ptr(),
                    512,
                )
            };
            assert!(edited > 0);
            assert_eq!(
                Preset::parse(&output[..edited as usize], title)
                    .unwrap()
                    .target
                    .year,
                2001
            );
            assert_eq!(Preset::parse(&input[..count as usize], title), Ok(old));
            assert_eq!(
                unsafe {
                    tl_preset_edit(
                        title,
                        input.as_ptr(),
                        count as u32,
                        0,
                        -1,
                        output.as_mut_ptr(),
                        512,
                    )
                },
                -1
            );
        }
    }

    #[test]
    fn ffi_rejects_invalid_buffers_and_presets_without_writing_output() {
        let mut output = [0xabu8; MAX_PRESET_BYTES];
        let input = b"schema_version=1\nenabled=true\n";
        assert_eq!(
            unsafe {
                tl_preset_edit(
                    TITLES[0].0,
                    input.as_ptr(),
                    input.len() as u32,
                    -1,
                    0,
                    output.as_mut_ptr(),
                    512,
                )
            },
            -1
        );
        assert_eq!(
            unsafe { tl_preset_edit(TITLES[0].0, core::ptr::null(), 0, -1, 0, output.as_mut_ptr(), 512) },
            -1
        );
        assert_eq!(
            unsafe { tl_preset_default(TITLES[0].0, 0, output.as_mut_ptr(), 1) },
            -1
        );
        assert_eq!(unsafe { tl_preset_default(0, 0, output.as_mut_ptr(), 512) }, -1);
        assert_eq!(output, [0xab; MAX_PRESET_BYTES]);
    }
}
