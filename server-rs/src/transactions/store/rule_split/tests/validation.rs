use super::{
    super::super::rule_values::{RULE_ACTION_REQUIRED, RuleValues},
    *,
};

fn rejection(split: Vec<RuleSplitLineInput>) -> String {
    template_from_input(Some(&split))
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default()
}

fn allocations(split: Vec<RuleSplitLineInput>) -> Vec<Allocation> {
    template_from_input(Some(&split))
        .expect("valid template")
        .iter()
        .map(|line| line.allocation)
        .collect()
}

#[test]
fn no_template_is_sent_as_null_omitted_or_empty() -> Result<()> {
    assert!(template_from_input(None)?.is_empty());
    assert!(template_from_input(Some(&[]))?.is_empty());
    Ok(())
}

#[test]
fn a_template_is_validated_line_by_line_and_as_a_whole() {
    let with_both = RuleSplitLineInput {
        amount: Some(Cents(100)),
        percent: Some(10.0),
        ..line(RuleSplitAllocation::Fixed, 1)
    };
    let cases = [
        (vec![rest(1)], RULE_SPLIT_TOO_FEW_LINES),
        (vec![percent(50.0, 1), percent(10.0, 2)], RULE_SPLIT_REMAINDER),
        (vec![rest(1), percent(50.0, 2)], RULE_SPLIT_REMAINDER),
        (vec![rest(1), rest(2)], RULE_SPLIT_REMAINDER),
        (
            vec![percent(50.0, 1), rest(2), percent(10.0, 1), rest(2)],
            RULE_SPLIT_REMAINDER,
        ),
        (vec![fixed(0, 1), rest(2)], RULE_SPLIT_FIXED),
        (vec![line(RuleSplitAllocation::Fixed, 1), rest(2)], RULE_SPLIT_FIXED),
        (vec![with_both.clone(), rest(2)], RULE_SPLIT_FIXED),
        (vec![line(RuleSplitAllocation::Percent, 1), rest(2)], RULE_SPLIT_PERCENT),
        (
            vec![
                RuleSplitLineInput {
                    allocation: RuleSplitAllocation::Percent,
                    ..with_both.clone()
                },
                rest(2),
            ],
            RULE_SPLIT_PERCENT,
        ),
        (vec![percent(0.0, 1), rest(2)], RULE_SPLIT_PERCENT),
        (vec![percent(0.004, 1), rest(2)], RULE_SPLIT_PERCENT),
        (vec![percent(-5.0, 1), rest(2)], RULE_SPLIT_PERCENT),
        (vec![percent(99.995, 1), rest(2)], RULE_SPLIT_PERCENT),
        (vec![percent(f64::NAN, 1), rest(2)], RULE_SPLIT_PERCENT),
        (
            vec![percent(50.0, 1), percent(50.0, 2), rest(1)],
            RULE_SPLIT_PERCENT_TOTAL,
        ),
        (
            vec![
                percent(50.0, 1),
                RuleSplitLineInput {
                    amount: Some(Cents(100)),
                    ..rest(2)
                },
            ],
            RULE_SPLIT_REMAINDER_VALUE,
        ),
        (
            vec![
                percent(50.0, 1),
                RuleSplitLineInput {
                    percent: Some(10.0),
                    ..rest(2)
                },
            ],
            RULE_SPLIT_REMAINDER_VALUE,
        ),
        (vec![percent(50.0, 0), rest(2)], RULE_SPLIT_UNCATEGORIZED),
        (vec![percent(50.0, 1), rest(0)], RULE_SPLIT_UNCATEGORIZED),
    ];
    for (split, message) in cases {
        assert_eq!(rejection(split.clone()), message, "{split:?}");
    }
}

#[test]
fn a_percent_is_rounded_to_basis_points_and_bounded_after_rounding() {
    assert_eq!(
        allocations(vec![percent(12.346, 1), percent(0.005, 1), fixed(-250, 1), rest(2)]),
        [
            Allocation::Percent { basis_points: 1_235 },
            Allocation::Percent { basis_points: 1 },
            Allocation::Fixed(Cents(-250)),
            Allocation::Remainder,
        ]
    );
    assert_eq!(
        allocations(vec![percent(99.99, 1), rest(2)]),
        [Allocation::Percent { basis_points: 9_999 }, Allocation::Remainder]
    );
    assert_eq!(
        allocations(vec![percent(50.004, 1), percent(49.99, 1), rest(2)]).len(),
        3
    );
}

fn rule_rejection(input: CreateRuleInput) -> String {
    RuleValues::from_create(input)
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default()
}

#[test]
fn a_split_rule_takes_no_category_and_needs_no_other_change() {
    let split = || vec![percent(50.0, 1), rest(2)];
    assert_eq!(rule_rejection(rule_input(split())), "");
    assert_eq!(
        rule_rejection(CreateRuleInput {
            changes: TransactionUpdates {
                category_id: Some(gid(GlobalIdType::Category, 1)),
                ..updates()
            },
            ..rule_input(split())
        }),
        RULE_SPLIT_WITH_CATEGORY
    );
    assert_eq!(
        rule_rejection(CreateRuleInput {
            apply_retroactively: Some(true),
            ..rule_input(split())
        }),
        RULE_SPLIT_RETROACTIVE
    );
    assert_eq!(
        rule_rejection(CreateRuleInput {
            apply_retroactively: Some(false),
            ..rule_input(split())
        }),
        ""
    );
    assert_eq!(rule_rejection(rule_input(Vec::new())), RULE_ACTION_REQUIRED);
}
