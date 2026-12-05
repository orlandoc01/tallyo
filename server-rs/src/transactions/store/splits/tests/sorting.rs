use super::{
    paging::{by_date, node_ids, reversed, sorted},
    *,
};
use crate::{
    schema::{DateTimeRange, SortDirection, TransactionSortField},
    transactions::decode_cursor,
};

const EARLIER_AT: &str = "2025-12-31T12:00:00Z";
const LATER_AT: &str = "2026-01-02T12:00:00Z";

struct Remaindered {
    world: World,
    parts: Vec<i64>,
    other: i64,
    remainder: i64,
}

impl Remaindered {
    fn descending_by_field(&self) -> [(TransactionSortField, [i64; 4]); 2] {
        let Self {
            parts,
            other,
            remainder,
            ..
        } = self;
        [
            (TransactionSortField::Date, [*other, *remainder, parts[1], parts[0]]),
            (TransactionSortField::Amount, [parts[0], *other, parts[1], *remainder]),
        ]
    }
}

// Date-descending order is other, remainder, parts[1], parts[0].
async fn remaindered() -> Result<Remaindered> {
    let world = world().await?;
    let parts = ids(&world.split(&[part(600, world.food), part(400, world.coffee)]).await?);
    let other = world.other().await?;
    world.follow_amount(1100).await?;
    let remainder = world.parts().await?[2].id;
    assert!(remainder > other && other > parts[1]);
    Ok(Remaindered {
        world,
        parts,
        other,
        remainder,
    })
}

#[tokio::test]
async fn a_later_remainder_line_sorts_and_pages_with_its_split() -> Result<()> {
    let Remaindered {
        world,
        parts,
        other,
        remainder,
    } = remaindered().await?;
    world
        .assert_pages_match(&[other, remainder, parts[1], parts[0]])
        .await?;

    for (first, last_id) in [(2, remainder), (3, parts[1])] {
        let page = world.page_after(SortDirection::Desc, first, None).await?;
        let cursor = decode_cursor(&page.page_info.end_cursor.expect("end cursor"))?;
        assert_eq!((cursor.group, cursor.id), (world.original, last_id));
    }
    let (_, next) = export_transaction_page(&world.pool, None, None, 2).await?;
    let next = next.expect("next export cursor");
    assert_eq!((next.group, next.id), (world.original, remainder));
    Ok(())
}

#[tokio::test]
async fn a_part_added_after_a_newer_split_stays_with_its_own_split() -> Result<()> {
    let world = world().await?;
    let older = ids(&world.split(&[part(600, world.food), part(400, world.coffee)]).await?);
    let newer_original = world.other().await?;
    split_transaction(
        &world.pool,
        newer_original,
        &[part(300, world.food), part(200, world.coffee)],
    )
    .await?;
    let newer = ids(&split_parts_by_original_ids(&world.pool, &[newer_original]).await?[&newer_original]);
    let edited = world
        .split(&[
            kept(older[0], 600, world.food),
            kept(older[1], 300, world.coffee),
            part(100, world.coffee),
        ])
        .await?;
    let added = edited[2].id;
    assert!(added > newer[1]);
    let groups = [newer[1], newer[0], added, older[1], older[0]];
    world.assert_pages_match(&groups).await?;

    let later = world.at("tagged", LATER_AT).await?;
    let earlier = world.at("food", EARLIER_AT).await?;
    let across_datetimes = [&[later][..], &groups, &[earlier]].concat();
    world.assert_pages_match(&across_datetimes).await
}

#[tokio::test]
async fn rows_that_are_not_parts_keep_their_order_and_page_boundaries() -> Result<()> {
    let world = world().await?;
    let second = world.other().await?;
    let later = world.at("tagged", LATER_AT).await?;
    let third = world.at("food", ORIGINAL_AT).await?;

    world
        .assert_pages_match(&[later, third, second, world.original])
        .await?;
    let first_page = world.page_after(SortDirection::Desc, 2, None).await?;
    assert_eq!(node_ids(&first_page), [later, third]);
    assert_eq!(
        first_page.page_info.end_cursor,
        Some(crate::transactions::encode_cursor(&crate::transactions::Cursor {
            datetime: ORIGINAL_AT.parse()?,
            group: third,
            id: third,
            amount: Cents(250),
        }))
    );
    Ok(())
}

#[tokio::test]
async fn filtered_pages_resume_from_a_part_whose_sibling_is_filtered_out() -> Result<()> {
    let Remaindered {
        world,
        parts,
        other,
        remainder,
    } = remaindered().await?;
    world.at("tagged", LATER_AT).await?;
    world.at("food", EARLIER_AT).await?;
    let filters = [
        (
            TransactionsFilter {
                category_ids: Some(vec![
                    gid(GlobalIdType::Category, world.food),
                    gid(GlobalIdType::Category, 0),
                ]),
                search: None,
                ..search("")
            },
            vec![other, remainder, parts[0]],
        ),
        (
            TransactionsFilter {
                datetime_range: Some(DateTimeRange {
                    from: Some("2026-01-01T00:00:00Z".parse()?),
                    to: Some("2026-01-02T00:00:00Z".parse()?),
                }),
                search: None,
                ..search("")
            },
            vec![other, remainder, parts[1], parts[0]],
        ),
    ];
    for (filter, descending) in filters {
        for (direction, expected) in [
            (SortDirection::Desc, descending.clone()),
            (SortDirection::Asc, reversed(&descending)),
        ] {
            let query = TransactionQuery {
                filter: Some(filter.clone()),
                ..by_date(direction)
            };
            world.assert_query_pages(query, &expected).await?;
        }
    }
    Ok(())
}

#[tokio::test]
async fn last_returns_the_tail_of_a_list_that_ends_inside_a_split() -> Result<()> {
    let Remaindered {
        world,
        parts,
        other,
        remainder,
    } = remaindered().await?;
    let descending = [other, remainder, parts[1], parts[0]];
    for (direction, expected) in [
        (SortDirection::Desc, descending.to_vec()),
        (SortDirection::Asc, reversed(&descending)),
    ] {
        for last in [2, 3] {
            let tail = world
                .listed(TransactionQuery {
                    last: Some(last as i32),
                    ..by_date(direction)
                })
                .await?;
            assert_eq!(tail, expected[expected.len() - last..]);
        }
    }
    Ok(())
}

#[tokio::test]
async fn last_after_a_cursor_returns_the_tail_of_the_rows_behind_it() -> Result<()> {
    let remaindered = remaindered().await?;
    let world = &remaindered.world;
    for (field, descending) in remaindered.descending_by_field() {
        for (direction, expected) in [
            (SortDirection::Desc, descending.to_vec()),
            (SortDirection::Asc, reversed(&descending)),
        ] {
            let query = sorted(field, direction);
            for first in 1..=3 {
                let after = world.head(&query, first as i32, None).await?.page_info.end_cursor;
                let behind = &expected[first..];
                for last in 1..=2 {
                    let tail = transactions(
                        &world.pool,
                        TransactionQuery {
                            last: Some(last as i32),
                            after: after.clone(),
                            ..query.clone()
                        },
                    )
                    .await?;
                    assert_eq!(node_ids(&tail), behind[behind.len().saturating_sub(last)..]);
                    assert_eq!(
                        (tail.page_info.has_previous_page, tail.page_info.has_next_page),
                        (behind.len() > last, false)
                    );
                }
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn last_before_a_cursor_walks_three_pages_back_through_a_split() -> Result<()> {
    let Remaindered {
        world,
        parts,
        other,
        remainder,
    } = remaindered().await?;
    let later = world.at("tagged", LATER_AT).await?;
    let earlier = world.at("food", EARLIER_AT).await?;
    let descending = [later, other, remainder, parts[1], parts[0], earlier];
    for (direction, expected) in [
        (SortDirection::Desc, descending.to_vec()),
        (SortDirection::Asc, reversed(&descending)),
    ] {
        let query = by_date(direction);
        let mut before = None;
        for (page_start, has_previous_page) in [(4, true), (2, true), (0, false)] {
            let page = world.page_before(&query, 2, before.clone()).await?;
            assert_eq!(node_ids(&page), expected[page_start..page_start + 2]);
            assert_eq!(
                (page.page_info.has_previous_page, page.page_info.has_next_page),
                (has_previous_page, before.is_some())
            );
            assert_eq!(
                (page.page_info.start_cursor.as_ref(), page.page_info.end_cursor.as_ref()),
                (Some(&page.edges[0].cursor), Some(&page.edges[1].cursor))
            );
            before = page.page_info.start_cursor;
        }
    }
    Ok(())
}

#[tokio::test]
async fn first_before_a_cursor_returns_the_head_of_the_rows_ahead_of_it() -> Result<()> {
    let remaindered = remaindered().await?;
    let world = &remaindered.world;
    for (field, descending) in remaindered.descending_by_field() {
        for (direction, expected) in [
            (SortDirection::Desc, descending.to_vec()),
            (SortDirection::Asc, reversed(&descending)),
        ] {
            let query = sorted(field, direction);
            let before = world.head(&query, 3, None).await?.page_info.end_cursor;
            for (first, has_next_page) in [(1, true), (2, false), (3, false)] {
                let head = world.head(&query, first as i32, before.clone()).await?;
                assert_eq!(node_ids(&head), expected[..first.min(2)]);
                assert_eq!(
                    (head.page_info.has_previous_page, head.page_info.has_next_page),
                    (false, has_next_page)
                );
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn amount_sort_pages_through_rows_that_tie_on_amount() -> Result<()> {
    let Remaindered {
        world,
        parts,
        other,
        remainder,
    } = remaindered().await?;
    let later = world.at("tagged", LATER_AT).await?;
    let earlier = world.at("food", EARLIER_AT).await?;
    let same_day = world.at("salary", ORIGINAL_AT).await?;
    let descending = [parts[0], other, parts[1], same_day, earlier, later, remainder];
    world
        .assert_query_pages(sorted(TransactionSortField::Amount, SortDirection::Desc), &descending)
        .await?;
    world
        .assert_query_pages(
            sorted(TransactionSortField::Amount, SortDirection::Asc),
            &reversed(&descending),
        )
        .await
}

#[tokio::test]
async fn paging_continues_past_a_cursor_whose_row_was_deleted() -> Result<()> {
    let Remaindered {
        world,
        parts,
        other,
        remainder,
    } = remaindered().await?;
    let ascending = world.page_after(SortDirection::Asc, 2, None).await?;
    assert_eq!(node_ids(&ascending), [parts[0], parts[1]]);
    delete_row(&world, parts[1]).await?;
    let rest = world
        .page_after(SortDirection::Asc, 10, ascending.page_info.end_cursor)
        .await?;
    assert_eq!(node_ids(&rest), [remainder, other]);

    let descending = world.page_after(SortDirection::Desc, 2, None).await?;
    assert_eq!(node_ids(&descending), [other, remainder]);
    delete_row(&world, remainder).await?;
    let rest = world
        .page_after(SortDirection::Desc, 10, descending.page_info.end_cursor)
        .await?;
    assert_eq!(node_ids(&rest), [parts[0]]);
    Ok(())
}

#[tokio::test]
async fn backward_paging_continues_past_a_cursor_whose_row_was_deleted() -> Result<()> {
    let Remaindered {
        world,
        parts,
        other,
        remainder,
    } = remaindered().await?;
    let descending = by_date(SortDirection::Desc);
    let tail = world.page_before(&descending, 2, None).await?;
    assert_eq!(node_ids(&tail), [parts[1], parts[0]]);
    delete_row(&world, parts[1]).await?;
    let rest = world.page_before(&descending, 10, tail.page_info.start_cursor).await?;
    assert_eq!(node_ids(&rest), [other, remainder]);

    let ascending = by_date(SortDirection::Asc);
    let tail = world.page_before(&ascending, 1, None).await?;
    assert_eq!(node_ids(&tail), [other]);
    delete_row(&world, other).await?;
    let rest = world.page_before(&ascending, 10, tail.page_info.start_cursor).await?;
    assert_eq!(node_ids(&rest), [parts[0], remainder]);
    Ok(())
}

async fn delete_row(world: &World, id: i64) -> Result<()> {
    sqlx::query("DELETE FROM transactions WHERE id = ?")
        .bind(id)
        .execute(&world.pool)
        .await?;
    Ok(())
}

#[tokio::test]
async fn amount_sort_pages_resume_from_a_part() -> Result<()> {
    let Remaindered {
        world,
        parts,
        other,
        remainder,
    } = remaindered().await?;
    let descending = [parts[0], other, parts[1], remainder];
    world
        .assert_query_pages(sorted(TransactionSortField::Amount, SortDirection::Desc), &descending)
        .await?;
    world
        .assert_query_pages(
            sorted(TransactionSortField::Amount, SortDirection::Asc),
            &reversed(&descending),
        )
        .await
}
