use super::{hook, reader::Gen6Reader};
use crate::rng::{AdvanceSearch, Rng, RngWrapper, TinyMT, MT};
use core::sync::atomic::{fence, Ordering};

const ADVANCES_PER_FRAME: u32 = 4096;

#[derive(Default)]
struct YSearch<T: Rng + Copy> {
    generation: u32,
    search: AdvanceSearch<T>,
}

impl<T: Rng + Copy> YSearch<T> {
    fn update(
        &mut self,
        rng: &mut RngWrapper<T>,
        generation: u32,
        seed: T::Seed,
        state: T::CurrentState,
    ) -> bool {
        let initialized = self.generation != generation;
        if initialized || rng.init_seed() != seed {
            self.generation = generation;
            self.search.clear();
            rng.reinit(seed);
        }
        rng.update_advances_bounded(state, &mut self.search, ADVANCES_PER_FRAME);
        initialized
    }
}

fn completed_snapshot<T>(
    read_generation: impl Fn() -> u32,
    read_state: impl FnOnce() -> T,
) -> Option<(u32, T)> {
    let generation = read_generation();
    if generation == 0 || generation & 1 != 0 {
        return None;
    }
    let state = read_state();
    // Do not accept a snapshot if an initialization crossed the memory reads.
    fence(Ordering::Acquire);
    (generation == read_generation()).then_some((generation, state))
}

#[derive(Default)]
pub struct Gen6Rng {
    seed_hash: once_cell::unsync::OnceCell<u32>,
    observed_seed: Option<u32>,
    mt: RngWrapper<MT>,
    tinymt: RngWrapper<TinyMT>,
    y_mt_search: YSearch<MT>,
    y_tinymt_search: YSearch<TinyMT>,
}

impl Gen6Rng {
    // The console hash is constant. Read it only when the RNG page needs it.
    pub fn seed_hash(&self) -> u32 {
        *self.seed_hash.get_or_init(|| {
            let hash = super::game_lib::get_seed_hash();
            hash as u32 ^ (hash >> 32) as u32
        })
    }

    pub fn update(&mut self, reader: &Gen6Reader) {
        if hook::seed_hook_installed() {
            self.update_y(reader);
            return;
        }

        let init_seed = reader.initial_seed();
        if self.observed_seed != Some(init_seed) {
            crate::time_lock::observe_seed(init_seed);
            self.observed_seed = Some(init_seed);
        }
        let mt_state = reader.mt_state();
        let tinymt_seed = reader.tinymt_seed();
        let tinymt_state = reader.tinymt_state();

        self.mt.reinit_if_needed(init_seed);
        self.tinymt.reinit_if_needed(tinymt_seed);

        self.mt.update_advances(mt_state);
        self.tinymt.update_advances(tinymt_state);
    }

    fn update_y(&mut self, reader: &Gen6Reader) {
        if let Some((generation, (seed, Some(state)))) =
            completed_snapshot(hook::y_mt_generation, || {
                (reader.initial_seed(), reader.checked_mt_state())
            })
        {
            if self.y_mt_search.update(&mut self.mt, generation, seed, state) {
                crate::time_lock::observe_seed(seed);
            }
        }
        if let Some((generation, (seed, state))) = completed_snapshot(hook::y_tinymt_generation, || {
            (reader.tinymt_seed(), reader.tinymt_state())
        }) {
            self.y_tinymt_search
                .update(&mut self.tinymt, generation, seed, state);
        }
    }

    pub fn mt(&self) -> &RngWrapper<MT> {
        &self.mt
    }

    pub fn tinymt(&self) -> &RngWrapper<TinyMT> {
        &self.tinymt
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::Cell;

    #[test]
    fn ignores_rng_tables_while_initialization_is_in_flight() {
        let generation = Cell::new(1);
        assert_eq!(
            completed_snapshot(|| generation.get(), || panic!("read during init")),
            None::<(u32, u32)>
        );
        generation.set(2);
        assert_eq!(
            completed_snapshot(
                || generation.get(),
                || {
                    generation.set(4);
                    0x1234
                }
            ),
            None
        );
        assert_eq!(
            completed_snapshot(|| generation.get(), || 0x1234),
            Some((4, 0x1234))
        );
    }

    #[test]
    fn restarts_mt_tracking_after_the_same_seed_is_initialized_again() {
        let seed = 0x82ac98ea;
        let mut game_rng = MT::new(seed);
        for _ in 0..684 {
            game_rng.next_state();
        }
        assert_eq!(game_rng.current_state(), 0x0de425cf);
        let mut overlay_rng = RngWrapper::<MT>::default();
        let mut tracking = YSearch::default();
        assert!(tracking.update(&mut overlay_rng, 2, seed, game_rng.current_state()));
        assert_eq!(overlay_rng.advances(), 684);

        game_rng = MT::new(seed);
        assert!(tracking.update(&mut overlay_rng, 4, seed, game_rng.current_state()));
        assert_eq!(overlay_rng.advances(), 0);
        for advances in 1..=33 {
            let snapshot = game_rng.next_state();
            assert!(!tracking.update(&mut overlay_rng, 4, seed, snapshot));
            assert_eq!(overlay_rng.advances(), advances);
            assert_eq!(overlay_rng.current_state(), snapshot);
        }
    }

    #[test]
    fn keeps_large_advances_across_the_per_frame_search_budget() {
        let seed = 0x3f7a6cd2;
        let mut game_rng = MT::new(seed);
        for _ in 0..(2 * ADVANCES_PER_FRAME + 5) {
            game_rng.next_state();
        }
        let snapshot = game_rng.current_state();
        let mut overlay_rng = RngWrapper::<MT>::default();
        let mut tracking = YSearch::default();
        tracking.update(&mut overlay_rng, 2, seed, snapshot);
        assert_eq!(overlay_rng.advances(), 0);

        let next_snapshot = game_rng.next_state();
        tracking.update(&mut overlay_rng, 2, seed, next_snapshot);
        assert_eq!(overlay_rng.advances(), 0);
        tracking.update(&mut overlay_rng, 2, seed, next_snapshot);
        assert_eq!(overlay_rng.advances(), 2 * ADVANCES_PER_FRAME + 5);
        tracking.update(&mut overlay_rng, 2, seed, next_snapshot);
        assert_eq!(overlay_rng.advances(), 2 * ADVANCES_PER_FRAME + 6);
    }

    #[test]
    fn restarts_tinymt_tracking_when_the_game_reinitializes_it() {
        let seed = 0;
        let mut game_rng = TinyMT::new(seed);
        for _ in 0..15 {
            game_rng.next_state();
        }
        let mut overlay_rng = RngWrapper::<TinyMT>::default();
        let mut tracking = YSearch::default();
        tracking.update(&mut overlay_rng, 2, seed, game_rng.current_state());
        assert_eq!(overlay_rng.advances(), 15);

        game_rng = TinyMT::new(seed);
        tracking.update(&mut overlay_rng, 4, seed, game_rng.next_state());
        assert_eq!(overlay_rng.advances(), 1);
    }
}
