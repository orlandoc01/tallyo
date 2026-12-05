use super::*;

async fn count(world: &World, table: &str) -> Result<i64> {
    sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table}"))
        .fetch_one(&world.pool)
        .await
        .map_err(Into::into)
}

#[tokio::test]
async fn a_template_is_saved_and_loaded_in_order_with_each_lines_own_values() -> Result<()> {
    let world = world().await?;
    let tag = create_tag(&world.pool, "Morning", "#AABBCC").await?;
    let rule_tag = create_tag(&world.pool, "Household", "#AABBCC").await?;
    let (rule, updated) = create_rule(
        &world.pool,
        CreateRuleInput {
            changes: TransactionUpdates {
                merchant_name: Some("Grocer".into()),
                tag_ids: Some(vec![gid(GlobalIdType::Tag, rule_tag.id)]),
                is_hidden: Some(true),
                ..updates()
            },
            ..rule_input(vec![
                RuleSplitLineInput {
                    merchant_name: Some(" Cafe ".into()),
                    notes: Some("beans".into()),
                    tag_ids: Some(vec![gid(GlobalIdType::Tag, tag.id)]),
                    is_hidden: Some(true),
                    ..percent(12.346, world.coffee)
                },
                fixed(-250, world.food),
                rest(world.food),
            ])
        },
    )
    .await?;
    assert_eq!((updated, rule.category.as_ref()), (0, None));
    let lines = world.template(rule.id).await?;
    assert_eq!(
        lines
            .iter()
            .map(|line| (line.allocation, line.amount, line.percent, line.category.id))
            .collect::<Vec<_>>(),
        [
            (RuleSplitAllocation::Percent, None, Some(12.35), world.coffee),
            (RuleSplitAllocation::Fixed, Some(Cents(-250)), None, world.food),
            (RuleSplitAllocation::Remainder, None, None, world.food),
        ]
    );
    assert_eq!(
        (
            lines[0].merchant_name.as_deref(),
            lines[0].notes.as_deref(),
            lines[0].tags.iter().map(|tag| tag.id).collect::<Vec<_>>(),
            lines[0].is_hidden,
        ),
        (Some("Cafe"), Some("beans"), vec![tag.id], true)
    );
    assert_eq!(
        (
            lines[2].merchant_name.as_deref(),
            lines[2].notes.as_deref(),
            lines[2].tags.len(),
            lines[2].is_hidden,
        ),
        (None, None, 0, false)
    );
    assert!(rule_splits_by_rule_ids(&world.pool, &[]).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn an_update_replaces_the_template_and_no_split_removes_it() -> Result<()> {
    let world = world().await?;
    let rule = world.rule(vec![percent(40.0, world.coffee), rest(world.food)]).await?;
    update_rule(
        &world.pool,
        rule_update(
            rule.id,
            updates(),
            Some(vec![fixed(300, world.food), fixed(200, world.food), rest(world.coffee)]),
        ),
    )
    .await?;
    assert_eq!(
        world
            .template(rule.id)
            .await?
            .iter()
            .map(|line| (line.allocation, line.category.id))
            .collect::<Vec<_>>(),
        [
            (RuleSplitAllocation::Fixed, world.food),
            (RuleSplitAllocation::Fixed, world.food),
            (RuleSplitAllocation::Remainder, world.coffee),
        ]
    );
    let to_category = TransactionUpdates {
        category_id: Some(gid(GlobalIdType::Category, world.coffee)),
        ..updates()
    };
    for split in [None, Some(Vec::new())] {
        let (updated, _) = update_rule(&world.pool, rule_update(rule.id, to_category.clone(), split)).await?;
        assert_eq!(updated.category.map(|category| category.id), Some(world.coffee));
        assert!(world.template(rule.id).await?.is_empty());
        assert_eq!(count(&world, "rule_split_lines").await?, 0);
        let (split_again, _) = update_rule(
            &world.pool,
            rule_update(
                rule.id,
                updates(),
                Some(vec![percent(40.0, world.coffee), rest(world.food)]),
            ),
        )
        .await?;
        assert_eq!(split_again.category, None);
        assert_eq!(world.template(rule.id).await?.len(), 2);
    }
    Ok(())
}

#[tokio::test]
async fn a_rejected_template_saves_nothing() -> Result<()> {
    let world = world().await?;
    let error = create_rule(&world.pool, rule_input(vec![percent(40.0, 999), rest(world.food)]))
        .await
        .unwrap_err();
    assert_eq!(error.to_string(), "category 999 not found");
    assert_eq!(count(&world, "rules").await?, 0);

    let rule = world.rule(vec![percent(40.0, world.coffee), rest(world.food)]).await?;
    let error = update_rule(
        &world.pool,
        rule_update(rule.id, updates(), Some(vec![percent(40.0, world.coffee)])),
    )
    .await
    .unwrap_err();
    assert_eq!(error.to_string(), RULE_SPLIT_TOO_FEW_LINES);
    assert_eq!(world.template(rule.id).await?.len(), 2);
    Ok(())
}

#[tokio::test]
async fn deleting_a_lines_category_deletes_the_rule_and_deleting_a_tag_only_unlinks_it() -> Result<()> {
    let world = world().await?;
    let tag = create_tag(&world.pool, "Morning", "#AABBCC").await?;
    let rule = world
        .rule(vec![
            RuleSplitLineInput {
                tag_ids: Some(vec![gid(GlobalIdType::Tag, tag.id)]),
                ..percent(40.0, world.coffee)
            },
            rest(world.food),
        ])
        .await?;
    let other = world.rule(vec![percent(40.0, world.food), rest(world.food)]).await?;
    assert_eq!(count(&world, "rule_split_line_tags").await?, 1);
    assert!(delete_tag(&world.pool, tag.id).await?);
    assert_eq!(count(&world, "rule_split_line_tags").await?, 0);
    assert_eq!(world.template(rule.id).await?.len(), 2);

    assert!(delete_category(&world.pool, world.coffee).await?);
    assert_eq!(rule_by_id(&world.pool, rule.id).await?, None);
    assert!(rule_by_id(&world.pool, other.id).await?.is_some());
    assert_eq!(count(&world, "rule_split_lines").await?, 2);

    assert!(delete_rule(&world.pool, other.id).await?);
    assert_eq!(count(&world, "rule_split_lines").await?, 0);
    Ok(())
}
