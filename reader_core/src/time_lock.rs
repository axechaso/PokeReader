//! Seed RNG editor, cache diagnostics, and the game-specific seed clocks.
use crate::pnp;
use alloc::{format, string::String};
use core::fmt::Write;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use time_lock_core::{
    clock::Mode,
    date::{from_1900_ms, to_1900_ms, DateField, DateTime},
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
        let preset = load_preset(title).preset;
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
    last_press: AtomicU32,
}

impl YFrames {
    const fn new() -> Self {
        Self {
            current: AtomicU32::new(0),
            selected: AtomicU32::new(NO_FRAME),
            last_confirm: AtomicU32::new(NO_FRAME),
            last_press: AtomicU32::new(NO_FRAME),
        }
    }

    fn advance(&self, confirm: bool) {
        let frame = self.current.fetch_add(1, Ordering::Relaxed);
        if confirm {
            // A paused A press can confirm on resume or with a ZR step.
            self.selected.store(frame, Ordering::Release);
        }
    }

    fn step_timer_only(&self) -> u32 {
        self.current.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
    }

    fn take_seed_frame(&self, is_boot: bool) -> u32 {
        let selected = self.selected.swap(NO_FRAME, Ordering::AcqRel);
        self.last_confirm.store(NO_FRAME, Ordering::Relaxed);
        // Display-only: preserve the selected input even if it fell outside the
        // existing confirmation window. Do not change the frame used by RNG.
        self.last_press.store(if is_boot { NO_FRAME } else { selected }, Ordering::Relaxed);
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

// Title-only manual timer selection. This updates the existing Seed clock
// counter without permitting a game update or touching either RNG.
#[no_mangle]
pub extern "C" fn y_step_seed_timer() -> u32 {
    Y_FRAMES.step_timer_only()
}

pub fn last_y_press_frame() -> Option<u32> {
    let frame = Y_FRAMES.last_press.load(Ordering::Relaxed);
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

pub(crate) fn ensure_platform_ready() -> bool {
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
        let preset = load_preset(pnp::title_id()).preset;
        if preset.reuse {
            set_y_seed_preset(&preset);
        }
    }
}

fn write_y_seed_time(regs: &mut [u32], frame: u32) -> Option<i64> {
    if !PLATFORM_READY.load(Ordering::Acquire) {
        return None;
    }
    let (game_ms, os_ms) = {
        let _guard = Guard::lock();
        unsafe { Y_SEED_CLOCK.seed_time(frame)? }
    };
    // The game's CFG calendar correction follows this native r0:r1 return.
    regs[0] = os_ms as u32;
    regs[1] = (os_ms >> 32) as u32;
    Some(game_ms)
}

pub fn override_y_tinymt_time_call(regs: &mut [u32]) -> bool {
    // TinyMT starts before MT. Do not consume a confirmation or reset the MT timer.
    write_y_seed_time(regs, 0).is_some()
}

pub fn override_y_os_time_call(regs: &mut [u32], is_boot: bool, input_frame: u32) -> bool {
    // A cold boot may precede the first safe SD read. Still reset the frame origin.
    let frame = Y_FRAMES.take_seed_frame(is_boot);
    // Input diagnostics only: the last observed rising edge is read separately
    // from the selected frame and has no effect on the existing seed clock.
    if !is_boot && input_frame != NO_FRAME {
        Y_FRAMES.last_press.store(input_frame, Ordering::Relaxed);
    }
    let Some(game_ms) = write_y_seed_time(regs, frame) else {
        return false;
    };
    if !is_boot {
        Y_FRAMES.last_confirm.store(frame, Ordering::Relaxed);
    }
    observe(Event::SeedTimeHook, game_ms, u64::from(frame));
    true
}

pub(crate) fn y_seed_clock_active() -> bool {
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

struct LoadedPreset {
    preset: Preset,
    saved: bool,
    message: &'static str,
}

fn parse_plugin_preset(bytes: &[u8], title: u64) -> Option<Preset> {
    let mut preset = Preset::parse(bytes, title).ok()?;
    // Keep accepting previous INIs while using the same precision as the game editor.
    preset.target = preset.target.whole_second();
    Some(preset)
}

fn load_preset(title: u64) -> LoadedPreset {
    let mut buffer = [0u8; MAX_PRESET_BYTES];
    let mut had_error = false;
    for backup in 0..=1 {
        let count = unsafe { host_tl_load(title, backup, buffer.as_mut_ptr(), buffer.len() as u32) };
        if count > 0 && count as usize <= buffer.len() {
            if let Some(preset) = parse_plugin_preset(&buffer[..count as usize], title) {
                return LoadedPreset {
                    preset,
                    saved: true,
                    message: if backup == 0 {
                        ""
                    } else {
                        "已读取备份，保存后修复预设"
                    },
                };
            }
            had_error = true;
        } else if count < 0 {
            had_error = true;
        }
    }
    let mut preset = Preset::new(title);
    if let Ok(now) = from_1900_ms(real_ms()).and_then(DateTime::from_epoch_ms) {
        preset.target = now.whole_second();
    }
    LoadedPreset {
        preset,
        saved: false,
        message: if had_error { "预设无效或无法读取" } else { "" },
    }
}

fn save_preset(preset: Preset) -> bool {
    if preset.validate().is_err() {
        return false;
    }
    let bytes = format!("{}", preset);
    unsafe { host_tl_save(preset.title_id, bytes.as_ptr(), bytes.len() as u32) == 0 }
}

pub(crate) fn export_trace() -> bool {
    if !ensure_platform_ready() {
        return false;
    }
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

const DATE_FIELDS: [DateField; 6] = [
    DateField::Year,
    DateField::Month,
    DateField::Day,
    DateField::Hour,
    DateField::Minute,
    DateField::Second,
];

pub(crate) enum SeedTimeAction {
    Begin,
    Cancel,
    PreviousField,
    NextField,
    Adjust(i16),
    Save,
    Unlock,
    Capture(DateTime, Gen7Profile),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SeedTimeResult {
    Saved,
    Unlocked,
    Captured,
    CaptureRequired,
    SaveFailed,
}

pub(crate) struct SeedTimeView {
    pub target: DateTime,
    pub field: DateField,
    pub enabled: bool,
    pub editing: bool,
    pub dirty: bool,
    pub message: &'static str,
    pub profile: Option<Gen7Profile>,
}

struct SeedTimeEditor {
    preset: Preset,
    saved: bool,
    draft: Option<DateTime>,
    field: usize,
    message: &'static str,
}

impl SeedTimeEditor {
    fn new(loaded: LoadedPreset) -> Self {
        Self {
            preset: loaded.preset,
            saved: loaded.saved,
            draft: None,
            field: 0,
            message: loaded.message,
        }
    }

    fn enabled(&self) -> bool {
        self.preset.enabled && self.preset.reuse && self.preset.initial_mode == Mode::Frozen
    }

    fn profile(&self) -> Option<Gen7Profile> {
        if self.saved { self.preset.gen7 } else { None }
    }

    fn view(&self) -> SeedTimeView {
        let target = self.draft.unwrap_or(self.preset.target);
        SeedTimeView {
            target,
            field: DATE_FIELDS[self.field],
            enabled: self.enabled(),
            editing: self.draft.is_some(),
            dirty: target != self.preset.target,
            message: self.message,
            profile: self.profile(),
        }
    }

    fn locked_preset(&self, target: DateTime, profile: Option<Gen7Profile>) -> Preset {
        Preset {
            target: target.whole_second(),
            gen7: profile,
            enabled: true,
            initial_mode: Mode::Frozen,
            reuse: true,
            ..self.preset
        }
    }

    fn persist(&mut self, preset: Preset, success: SeedTimeResult, message: &'static str) -> SeedTimeResult {
        if !save_preset(preset) {
            self.message = "保存失败，请重试";
            return SeedTimeResult::SaveFailed;
        }
        self.preset = preset;
        self.saved = true;
        self.draft = None;
        self.message = message;
        set_y_seed_preset(&preset);
        if crate::gen7::seed_hook_installed() {
            let _guard = Guard::lock();
            unsafe { GEN7_SEED_OVERRIDE = gen7_preset_inputs(&preset, false) };
        }
        success
    }

    fn save_time(&mut self, target: DateTime) -> SeedTimeResult {
        let profile = if self.preset.gen7.is_some() {
            let Some(profile) = self.profile().or_else(sampled_gen7_profile) else {
                self.message = "等待读取 Tick 和 Offset";
                return SeedTimeResult::CaptureRequired;
            };
            Some(profile)
        } else {
            None
        };
        self.persist(self.locked_preset(target, profile), SeedTimeResult::Saved, "时间已锁定，下次生成 Seed 时生效")
    }

    fn unlock(&mut self) -> SeedTimeResult {
        if !self.preset.enabled {
            self.draft = None;
            self.message = "已取消时间锁定";
            return SeedTimeResult::Unlocked;
        }
        let disabled = Preset { enabled: false, ..self.preset };
        self.persist(disabled, SeedTimeResult::Unlocked, "已取消时间锁定")
    }

    fn capture(&mut self, start: DateTime, profile: Gen7Profile) -> SeedTimeResult {
        let same_pair = self.profile() == Some(profile);
        let message = "已锁定 Tick 和 Offset";
        if same_pair && self.enabled() {
            self.message = message;
            return SeedTimeResult::Captured;
        }
        let target = if same_pair { self.preset.target } else { start };
        self.persist(
            self.locked_preset(target, Some(profile)),
            SeedTimeResult::Captured,
            message,
        )
    }

    fn update(&mut self, action: SeedTimeAction) -> Option<SeedTimeResult> {
        match action {
            SeedTimeAction::Begin if self.draft.is_none() => {
                self.draft = Some(self.preset.target);
                self.field = 0;
                self.message = "";
            }
            SeedTimeAction::Cancel => {
                self.draft = None;
                self.message = "";
            }
            SeedTimeAction::PreviousField if self.draft.is_some() => {
                self.field = (self.field + DATE_FIELDS.len() - 1) % DATE_FIELDS.len();
            }
            SeedTimeAction::NextField if self.draft.is_some() => {
                self.field = (self.field + 1) % DATE_FIELDS.len();
            }
            SeedTimeAction::Adjust(delta) => {
                if let Some(draft) = self.draft {
                    if let Ok(target) = draft.edit_whole_second(DATE_FIELDS[self.field], delta) {
                        self.draft = Some(target);
                        self.message = "";
                    }
                }
            }
            SeedTimeAction::Save => return self.draft.map(|target| self.save_time(target)),
            SeedTimeAction::Unlock => return Some(self.unlock()),
            SeedTimeAction::Capture(start, profile) => return Some(self.capture(start, profile)),
            _ => {}
        }
        None
    }
}

fn sampled_gen7_profile() -> Option<Gen7Profile> {
    let capture = last_gen7_seed_capture()?;
    if capture.locked_offset_ms.is_some() {
        return None;
    }
    capture.profile(pnp::game_start_ms()).map(|(_, profile)| profile)
}

// Only the frame thread may access the editor. Seed hooks use the guarded snapshots.
fn with_seed_time_editor<T>(action: impl FnOnce(&mut SeedTimeEditor) -> T) -> T {
    static mut EDITOR: Option<SeedTimeEditor> = None;
    action(unsafe { EDITOR.get_or_insert_with(|| SeedTimeEditor::new(load_preset(pnp::title_id()))) })
}

pub(crate) fn seed_time_editor(action: Option<SeedTimeAction>) -> SeedTimeView {
    with_seed_time_editor(|editor| {
        if let Some(action) = action {
            editor.update(action);
        }
        editor.view()
    })
}

pub(crate) fn seed_time_editing() -> bool {
    PLATFORM_READY.load(Ordering::Acquire) && with_seed_time_editor(|editor| editor.draft.is_some())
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
        assert_eq!(frames.last_press.load(Ordering::Relaxed), 0);
        frames.advance(true);
        assert_eq!(frames.take_seed_frame(true), 0);
        assert_eq!(frames.last_press.load(Ordering::Relaxed), NO_FRAME);
        frames.advance(false);
        assert_eq!(frames.take_seed_frame(false), 1);
    }

    #[test]
    fn title_manual_step_selects_adjacent_seed_clock_values() {
        let frames = YFrames::new();
        let clock = YSeedClock { target_ms: Some(822_340_000) };
        for _ in 0..535 { frames.advance(false); }
        assert_eq!(frames.step_timer_only(), 536);
        assert_eq!(frames.step_timer_only(), 537);
        frames.advance(true);
        let chosen = frames.take_seed_frame(false);
        assert_eq!(chosen, 537);
        assert_eq!(clock.seed_time(chosen).unwrap().0, 822_348_950);
        assert_eq!(frames.take_seed_frame(true), 0);
    }

    #[test]
    fn oras_late_seed_keeps_press_as_diagnostic_only() {
        let frames = YFrames::new();
        for _ in 0..535 { frames.advance(false); }
        frames.advance(true);
        for _ in 536..770 { frames.advance(false); }
        assert_eq!(frames.take_seed_frame(false), 770);
        assert_eq!(frames.last_press.load(Ordering::Relaxed), 535);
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
    fn legacy_milliseconds_are_normalized_only_when_loaded_by_the_plugin() {
        for (title, _, _) in TITLES {
            let mut preset = Preset::new(title);
            preset.target = DateTime::parse("2024-02-29T23:59:59.950").unwrap();
            preset.enabled = true;
            let original = format!("{}", preset);
            assert_eq!(Preset::parse(original.as_bytes(), title), Ok(preset));
            let loaded = parse_plugin_preset(original.as_bytes(), title).unwrap();
            assert_eq!(loaded.target, DateTime::parse("2024-02-29T23:59:59").unwrap());
            assert_eq!(loaded.gen7, preset.gen7);
            if let Some(profile) = loaded.gen7 {
                let capture = gen7_preset_inputs(&loaded, true).unwrap();
                assert_eq!(
                    capture.used.calendar_ms,
                    loaded.target.to_epoch_ms().unwrap() as u64 + u64::from(profile.offset_ms),
                );
            } else {
                let mut clock = YSeedClock { target_ms: None };
                clock.set_preset(&loaded);
                assert_eq!(clock.seed_time(0).unwrap().0, loaded.target.to_epoch_ms().unwrap());
            }
        }
    }

    fn test_editor(preset: Preset, saved: bool) -> SeedTimeEditor {
        SeedTimeEditor::new(LoadedPreset { preset, saved, message: "" })
    }

    #[test]
    fn editing_wraps_fields_and_cancel_discards_the_draft() {
        let mut preset = Preset::new(Y_TITLE_ID);
        preset.target = DateTime::parse("2024-03-01T23:59:59").unwrap();
        let mut editor = test_editor(preset, true);
        assert!(!editor.view().editing);
        assert_eq!(editor.update(SeedTimeAction::Begin), None);
        assert_eq!(editor.view().field, DateField::Year);
        editor.update(SeedTimeAction::PreviousField);
        assert_eq!(editor.view().field, DateField::Second);
        editor.update(SeedTimeAction::Adjust(1));
        assert!(editor.view().dirty);
        assert_eq!(editor.view().target.second, 0);
        assert_eq!(editor.view().target.minute, 59);
        editor.update(SeedTimeAction::NextField);
        assert_eq!(editor.view().field, DateField::Year);
        editor.update(SeedTimeAction::Cancel);
        assert!(!editor.view().editing);
        assert_eq!(editor.view().target, preset.target);
    }

    #[test]
    fn saved_profile_and_same_pair_capture_keep_the_selected_date() {
        let mut preset = Preset::new(0x00040000001B5000);
        preset.target = DateTime::parse("2024-03-01T00:00:00").unwrap();
        let profile = Gen7Profile { tick: 0x0038_EAC2, offset_ms: 2247 };
        preset.gen7 = Some(profile);
        preset.enabled = true;
        let mut editor = test_editor(preset, true);
        assert_eq!(editor.view().profile, Some(profile));
        assert_eq!(
            editor.update(SeedTimeAction::Capture(DateTime::EPOCH, profile)),
            Some(SeedTimeResult::Captured),
        );
        assert_eq!(editor.preset, preset);
        let candidate = editor.locked_preset(DateTime::EPOCH, editor.profile());
        assert!(candidate.enabled && candidate.reuse);
        assert_eq!(candidate.initial_mode, Mode::Frozen);
        assert_eq!(candidate.gen7, Some(profile));
    }

    #[test]
    #[cfg(feature = "test_stubs")]
    fn failed_persistence_keeps_the_saved_preset_and_draft() {
        let mut preset = Preset::new(0x00040000001B5000);
        preset.enabled = true;
        let mut editor = test_editor(preset, true);
        editor.update(SeedTimeAction::Begin);
        editor.update(SeedTimeAction::Adjust(1));
        let draft = editor.view().target;
        let profile = Gen7Profile { tick: 0x0038_EAC2, offset_ms: 2247 };
        for action in [
            SeedTimeAction::Save,
            SeedTimeAction::Unlock,
            SeedTimeAction::Capture(DateTime::EPOCH, profile),
        ] {
            assert_eq!(editor.update(action), Some(SeedTimeResult::SaveFailed));
            let view = editor.view();
            assert!(view.editing && view.dirty && view.enabled);
            assert_eq!(view.target, draft);
            assert_eq!(editor.preset, preset);
        }
    }

    #[test]
    #[cfg(feature = "test_stubs")]
    fn an_unsaved_gen7_preset_does_not_use_time_finder_defaults() {
        let preset = Preset::new(0x00040000001B5000);
        let mut editor = test_editor(preset, false);
        assert_eq!(editor.view().profile, None);
        editor.update(SeedTimeAction::Begin);
        assert_eq!(editor.update(SeedTimeAction::Save), Some(SeedTimeResult::CaptureRequired));
        assert!(!editor.view().enabled);
        assert!(editor.view().editing);
        assert_eq!(editor.preset, preset);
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
