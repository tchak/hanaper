use std::collections::HashSet;
use std::ops::Range;

use app::models::{Numbered, ShortId};
use laravel::testing::prelude::*;

fn with_another_key() -> Application {
    app::testing::configure().with_env("SHORT_ID_KEY", "another").create()
}

fn ids(numbered: Numbered, sequences: Range<u64>) -> Vec<String> {
    sequences
        .map(|sequence| {
            ShortId::nth(numbered, sequence)
                .expect("there are ids left")
                .to_string()
        })
        .collect()
}

// The ids of a key never change: another order would hand out some that are taken.
#[laravel::test]
async fn repositories_and_applications_each_have_an_order_of_their_own(_app: Application) {
    assert_eq!(ids(Numbered::Repositories, 0..3), ["nggq", "vhs4", "x2xr"]);
    assert_eq!(ids(Numbered::Applications, 0..3), ["srv9", "bv81", "dtnq"]);
}

#[laravel::test(app = with_another_key)]
async fn another_key_gives_another_order(_app: Application) {
    assert_eq!(ids(Numbered::Applications, 0..3), ["g2xc", "tjqr", "xxf3"]);
}

#[laravel::test]
async fn short_ids_never_repeat(_app: Application) {
    let handed_out = ids(Numbered::Applications, 0..10_000);

    assert_eq!(handed_out.iter().collect::<HashSet<_>>().len(), handed_out.len());
}

#[laravel::test]
async fn short_ids_get_longer_as_they_run_out(_app: Application) {
    assert_eq!(ids(Numbered::Applications, 539_999..540_001), ["wd3w", "dnbvj"]);
    // There are fifteen billion of them.
    assert_eq!(ShortId::nth(Numbered::Applications, 15_082_740_000), None);
}
