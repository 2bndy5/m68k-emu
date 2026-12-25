//! Checks that the single-step fixtures are read completely.

mod common;

use common::fixture::{Activity, all_file_stems, load};

#[test]
fn every_case_loads_and_its_activity_adds_up() {
    let mut cases = 0;
    for stem in all_file_stems() {
        for case in load(&stem) {
            let clocks: u32 = case
                .activity
                .iter()
                .map(|activity| match activity {
                    Activity::Idle(clocks) => *clocks,
                    _ => 4,
                })
                .sum();
            assert_eq!(clocks, case.clocks, "{}", case.name);
            cases += 1;
        }
    }
    assert_eq!(cases, 317_500);
}

#[test]
fn first_add_w_case_has_known_values() {
    let case = &load("ADD.w")[0];
    assert_eq!(case.name, "000 ADD.w 1, D4 5244");
    assert_eq!(case.initial.prefetch, [21060, 16198]);
    assert_eq!(case.initial.prefetch_address, 7_435_090);
    assert!(matches!(
        case.activity[..],
        [Activity::Access {
            write: false,
            address: 7_435_090,
            function_code: 6,
            upper: true,
            lower: true,
            data: 58974
        }]
    ));
}
