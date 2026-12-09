//! Panel run splitting (ported from the owner's `Palen-Suite` repo's `core/split.ts`).
//!
//! The shop rule:
//!
//!   run = wall length - corner legs - door module
//!   n   = floor(run / module)
//!   bal = run - n * module
//!   if bal is a sliver (< minPanelWidth), drop one full module and split the
//!   resulting balance into equal pieces
//!
//! This is what produces the recurring 635+635 / 613+613 / 563+563 pairs seen in the source
//! sheets instead of a full module plus a useless 90mm offcut.

use super::types::Mm;

const EPS: f64 = 1e-6;

#[derive(Clone, Copy, Debug)]
pub struct SplitOptions {
    pub module: Mm,
    pub min_panel_width: Mm,
    /// Upper bound when the engine works out how many pieces the balance needs.
    pub max_split_pieces: u32,
    /// Force the balance into exactly this many equal pieces — overrides auto.
    pub balance_pieces: Option<u32>,
}

/// Caps a hostile/zero module from ever causing an unbounded or divide-by-zero loop.
const MAX_PIECES: usize = 100_000;

pub fn split_run(run: Mm, opts: SplitOptions) -> Vec<Mm> {
    let module = if opts.module.is_finite() && opts.module > EPS { opts.module } else { return Vec::new() };
    if !run.is_finite() || run <= 0.5 {
        return Vec::new();
    }
    if run <= module + EPS {
        return vec![run.round()];
    }

    let mut n = (run / module + EPS).floor().max(0.0);
    let mut bal = run - n * module;

    // Sliver balance: give back a module and split what is left.
    if bal > 0.5 && bal < opts.min_panel_width {
        n -= 1.0;
        bal = run - n * module;
    }

    let n = (n.max(0.0) as usize).min(MAX_PIECES);
    let mut out: Vec<Mm> = std::iter::repeat_n(module, n).collect();

    if bal > 0.5 {
        let needed = ((bal / module - EPS).ceil().max(1.0)) as u32;
        let max_split = opts.max_split_pieces.max(1);
        let pieces = match opts.balance_pieces {
            Some(b) if b > 0 => b.max(needed),
            _ => max_split.min(needed),
        };
        let pieces = pieces.min(MAX_PIECES as u32).max(1);
        let each = (bal / f64::from(pieces)).round();
        out.extend(std::iter::repeat_n(each, pieces as usize));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(module: Mm, min_panel_width: Mm) -> SplitOptions {
        SplitOptions { module, min_panel_width, max_split_pieces: 2, balance_pieces: None }
    }

    #[test]
    fn run_shorter_than_module_is_one_piece() {
        assert_eq!(split_run(900.0, opts(1180.0, 150.0)), vec![900.0]);
    }

    #[test]
    fn exact_multiple_of_module_has_no_balance() {
        assert_eq!(split_run(2360.0, opts(1180.0, 150.0)), vec![1180.0, 1180.0]);
    }

    /// 2930 / 1180 = 2 modules + 570 balance; 570 is not a sliver (>= 150), so it stays whole
    /// as a third piece — matches the source's own "auto mode never needs more than two pieces
    /// after giving a module back" claim being about the *balance*, not every output.
    #[test]
    fn non_sliver_balance_is_its_own_piece() {
        assert_eq!(split_run(2930.0, opts(1180.0, 150.0)), vec![1180.0, 1180.0, 570.0]);
    }

    /// 1270 / 1180 = 1 module + 90 balance; 90 < 150 (a sliver), so one module is given back and
    /// the 1270 balance splits into two 635s — the exact HI-15191 wall-panel case.
    #[test]
    fn sliver_balance_gives_back_a_module_and_splits_evenly() {
        assert_eq!(split_run(1270.0, opts(1180.0, 150.0)), vec![635.0, 635.0]);
    }

    #[test]
    fn zero_or_negative_run_is_empty() {
        assert_eq!(split_run(0.0, opts(1180.0, 150.0)), Vec::<Mm>::new());
        assert_eq!(split_run(-5.0, opts(1180.0, 150.0)), Vec::<Mm>::new());
    }

    #[test]
    fn hostile_module_never_panics_or_loops() {
        assert_eq!(split_run(1_000_000.0, opts(0.0, 150.0)), Vec::<Mm>::new());
        assert_eq!(split_run(f64::INFINITY, opts(1180.0, 150.0)), Vec::<Mm>::new());
        assert_eq!(split_run(1_000_000.0, opts(f64::NAN, 150.0)), Vec::<Mm>::new());
        let out = split_run(1_000_000_000.0, opts(1.0, 0.5));
        assert!(out.len() <= MAX_PIECES + 2);
    }

    #[test]
    fn forced_balance_pieces_overrides_the_auto_count() {
        let o = SplitOptions { module: 1180.0, min_panel_width: 150.0, max_split_pieces: 2, balance_pieces: Some(3) };
        assert_eq!(split_run(2930.0, o), vec![1180.0, 1180.0, 190.0, 190.0, 190.0]);
    }
}
