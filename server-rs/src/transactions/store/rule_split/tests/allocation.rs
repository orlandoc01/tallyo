use super::*;

const FORTY_FIVE_PERCENT: [Allocation; 2] = [Allocation::Percent { basis_points: 4_500 }, Allocation::Remainder];

const HUGE: i64 = 9_000_000_000_000_000_000;

fn cents(amounts: &[i64]) -> Option<Vec<Cents>> {
    Some(amounts.iter().copied().map(Cents).collect())
}

#[test]
fn a_percent_rounds_half_up_on_the_absolute_value_and_the_remainder_takes_the_rest() {
    assert_eq!(part_amounts(Cents(1_230), &FORTY_FIVE_PERCENT), cents(&[554, 676]));
    assert_eq!(part_amounts(Cents(-1_230), &FORTY_FIVE_PERCENT), cents(&[-554, -676]));
    let two_decimals = [Allocation::Percent { basis_points: 3_333 }, Allocation::Remainder];
    assert_eq!(part_amounts(Cents(10_000), &two_decimals), cents(&[3_333, 6_667]));
    assert_eq!(part_amounts(Cents(150), &two_decimals), cents(&[50, 100]));
}

#[test]
fn fixed_lines_are_exact_and_may_mix_signs() {
    let template = [
        Allocation::Fixed(Cents(-3_100)),
        Allocation::Fixed(Cents(750)),
        Allocation::Remainder,
    ];
    assert_eq!(part_amounts(Cents(-2_000), &template), cents(&[-3_100, 750, 350]));
    assert_eq!(part_amounts(Cents(-2_350), &template), cents(&[-3_100, 750, 0]));
}

#[test]
fn fewer_than_two_non_zero_parts_do_not_split() {
    let half = [Allocation::Percent { basis_points: 5_000 }, Allocation::Remainder];
    let whole = [Allocation::Fixed(Cents(1_000)), Allocation::Remainder];
    let overflowing = [
        Allocation::Fixed(Cents(HUGE)),
        Allocation::Fixed(Cents(HUGE)),
        Allocation::Fixed(Cents(-HUGE)),
        Allocation::Fixed(Cents(-HUGE)),
        Allocation::Remainder,
    ];
    let underflowing = [Allocation::Fixed(Cents(i64::MIN + 10)), Allocation::Remainder];
    for (original, template) in [
        (1, &half[..]),
        (-1, &half[..]),
        (1, &FORTY_FIVE_PERCENT[..]),
        (0, &FORTY_FIVE_PERCENT[..]),
        (1_000, &whole[..]),
        (1_000, &overflowing[..]),
        (1_000, &underflowing[..]),
    ] {
        assert_eq!(part_amounts(Cents(original), template), None, "{original} {template:?}");
    }
    assert_eq!(part_amounts(Cents(2), &half), cents(&[1, 1]));
    assert_eq!(part_amounts(Cents(0), &whole), cents(&[1_000, -1_000]));
}

fn expected_percent_part(original: i64, basis_points: i64) -> i64 {
    original.signum() * ((original.abs() * basis_points + 5_000) / 10_000)
}

#[test]
fn parts_always_sum_to_the_original_and_percents_follow_the_formula() {
    let templates = [
        vec![Allocation::Percent { basis_points: 1 }, Allocation::Remainder],
        vec![Allocation::Percent { basis_points: 3_333 }, Allocation::Remainder],
        vec![
            Allocation::Percent { basis_points: 3_333 },
            Allocation::Percent { basis_points: 3_333 },
            Allocation::Percent { basis_points: 3_333 },
            Allocation::Remainder,
        ],
        vec![
            Allocation::Percent { basis_points: 9_998 },
            Allocation::Percent { basis_points: 1 },
            Allocation::Remainder,
        ],
        vec![
            Allocation::Fixed(Cents(-1_250)),
            Allocation::Percent { basis_points: 1_250 },
            Allocation::Fixed(Cents(1)),
            Allocation::Remainder,
        ],
    ];
    let originals = (-20_011..=20_011)
        .step_by(7)
        .chain([-3, -2, -1, 0, 1, 2, 3, 99_999_999_999, -99_999_999_999]);
    let mut split = 0;
    for original in originals {
        for template in &templates {
            let Some(amounts) = part_amounts(Cents(original), template) else {
                continue;
            };
            split += 1;
            assert_eq!(amounts.len(), template.len());
            assert_eq!(amounts.iter().copied().sum::<Cents>(), Cents(original), "{template:?}");
            for (allocation, amount) in template.iter().zip(&amounts) {
                match allocation {
                    Allocation::Fixed(fixed) => assert_eq!(amount, fixed),
                    Allocation::Percent { basis_points } => {
                        assert_eq!(amount.0, expected_percent_part(original, *basis_points), "{original}")
                    }
                    Allocation::Remainder => {}
                }
            }
        }
    }
    assert!(split > 20_000, "{split}");
}
