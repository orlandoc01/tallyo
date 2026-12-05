use super::*;
use crate::schema::{SortDirection, TransactionSort, TransactionSortField};

pub(super) fn sorted(field: TransactionSortField, direction: SortDirection) -> TransactionQuery {
    TransactionQuery {
        sort: Some(TransactionSort { field, direction }),
        ..TransactionQuery::default()
    }
}

pub(super) fn by_date(direction: SortDirection) -> TransactionQuery {
    sorted(TransactionSortField::Date, direction)
}

pub(super) fn node_ids(connection: &TransactionConnection) -> Vec<i64> {
    connection.edges.iter().map(|edge| edge.node.id).collect()
}

pub(super) fn reversed(ids: &[i64]) -> Vec<i64> {
    ids.iter().rev().copied().collect()
}

impl World {
    pub(super) async fn listed(&self, query: TransactionQuery) -> Result<Vec<i64>> {
        Ok(node_ids(&transactions(&self.pool, query).await?))
    }

    pub(super) async fn paged(&self, query: &TransactionQuery, size: i32, expected_len: usize) -> Result<Vec<i64>> {
        let mut ids = Vec::new();
        let mut after = None;
        loop {
            let page = transactions(
                &self.pool,
                TransactionQuery {
                    first: Some(size),
                    after,
                    ..query.clone()
                },
            )
            .await?;
            ids.extend(node_ids(&page));
            anyhow::ensure!(ids.len() <= expected_len, "paging repeats rows: {ids:?}");
            if !page.page_info.has_next_page {
                return Ok(ids);
            }
            after = page.page_info.end_cursor;
        }
    }

    pub(super) async fn head(
        &self,
        query: &TransactionQuery,
        first: i32,
        before: Option<String>,
    ) -> Result<TransactionConnection> {
        transactions(
            &self.pool,
            TransactionQuery {
                first: Some(first),
                before,
                ..query.clone()
            },
        )
        .await
    }

    pub(super) async fn page_before(
        &self,
        query: &TransactionQuery,
        last: i32,
        before: Option<String>,
    ) -> Result<TransactionConnection> {
        transactions(
            &self.pool,
            TransactionQuery {
                last: Some(last),
                before,
                ..query.clone()
            },
        )
        .await
    }

    pub(super) async fn paged_backward(
        &self,
        query: &TransactionQuery,
        size: i32,
        expected_len: usize,
    ) -> Result<Vec<i64>> {
        let mut ids = Vec::new();
        let mut before = None;
        loop {
            let page = self.page_before(query, size, before).await?;
            ids.splice(0..0, node_ids(&page));
            anyhow::ensure!(ids.len() <= expected_len, "paging repeats rows: {ids:?}");
            if !page.page_info.has_previous_page {
                return Ok(ids);
            }
            before = page.page_info.start_cursor;
        }
    }

    pub(super) async fn exported(&self, size: usize, expected_len: usize) -> Result<Vec<i64>> {
        let mut ids = Vec::new();
        let mut cursor = None;
        loop {
            let (page, next) = export_transaction_page(&self.pool, None, cursor, size).await?;
            ids.extend(page.iter().map(|row| row.transaction.id));
            anyhow::ensure!(ids.len() <= expected_len, "paging repeats rows: {ids:?}");
            if next.is_none() {
                return Ok(ids);
            }
            cursor = next;
        }
    }

    pub(super) async fn assert_query_pages(&self, query: TransactionQuery, expected: &[i64]) -> Result<()> {
        assert_eq!(self.listed(query.clone()).await?, expected);
        for size in [1, 2] {
            assert_eq!(self.paged(&query, size, expected.len()).await?, expected);
            assert_eq!(self.paged_backward(&query, size, expected.len()).await?, expected);
        }
        Ok(())
    }

    pub(super) async fn assert_pages_match(&self, expected_descending: &[i64]) -> Result<()> {
        self.assert_query_pages(by_date(SortDirection::Desc), expected_descending)
            .await?;
        self.assert_query_pages(by_date(SortDirection::Asc), &reversed(expected_descending))
            .await?;
        for size in [1, 2] {
            assert_eq!(
                self.exported(size, expected_descending.len()).await?,
                expected_descending
            );
        }
        Ok(())
    }

    pub(super) async fn at(&self, external_id: &str, datetime: &str) -> Result<i64> {
        transaction(
            &self.pool,
            external_id,
            self.account_id,
            self.coffee,
            Cents(250),
            datetime.parse()?,
        )
        .await
    }

    pub(super) async fn page_after(
        &self,
        direction: SortDirection,
        first: i32,
        after: Option<String>,
    ) -> Result<TransactionConnection> {
        transactions(
            &self.pool,
            TransactionQuery {
                first: Some(first),
                after,
                ..by_date(direction)
            },
        )
        .await
    }
}
