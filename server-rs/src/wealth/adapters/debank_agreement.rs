use std::{collections::HashMap, time::Duration};

use anyhow::{Result, bail, ensure};
use strum_macros::Display;
use tokio_util::sync::CancellationToken;

use crate::clients::debank::{Project, TokenBalance};

use super::debank::{NEW_ASSET_DUST_THRESHOLD_USD, WALLET_SYNC_CANCELED, project_item_key, token_value_usd};

pub(super) const MAX_FETCHES_PER_REQUEST: usize = 8;
// DeBank repeats one wrong answer for up to 32 seconds; a shorter pause fetches the same wrong answer twice.
pub(super) const FETCH_RETRY_PAUSE: Duration = Duration::from_secs(35);
pub(super) const NO_AGREEMENT: &str = "DeBank responses did not agree";
const MEASURE_RELATIVE_TOLERANCE: f64 = 0.02;
const AGREEMENTS_FOR_SIGNIFICANT_RESPONSE: usize = 1;
const AGREEMENTS_FOR_CONTENTLESS_RESPONSE: usize = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Position {
    measure: f64,
    value_usd: f64,
}

impl Position {
    fn is_significant(&self) -> bool {
        self.value_usd.is_nan() || self.value_usd.abs() >= NEW_ASSET_DUST_THRESHOLD_USD
    }

    fn matches(&self, other: &Self) -> bool {
        !self.value_usd.is_nan()
            && (self.measure - other.measure).abs()
                <= MEASURE_RELATIVE_TOLERANCE * self.measure.abs().max(other.measure.abs())
    }
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Positions(HashMap<String, Position>);

impl FromIterator<(String, Position)> for Positions {
    fn from_iter<I: IntoIterator<Item = (String, Position)>>(positions: I) -> Self {
        Self(
            positions
                .into_iter()
                .fold(HashMap::new(), |mut positions_by_key, (key, position)| {
                    let total: &mut Position = positions_by_key.entry(key).or_default();
                    total.measure += position.measure;
                    total.value_usd += position.value_usd;
                    positions_by_key
                }),
        )
    }
}

impl Positions {
    fn required_agreements(&self) -> usize {
        if self.0.values().any(Position::is_significant) {
            AGREEMENTS_FOR_SIGNIFICANT_RESPONSE
        } else {
            AGREEMENTS_FOR_CONTENTLESS_RESPONSE
        }
    }

    fn agrees_with(&self, other: &Self) -> bool {
        self.significant_positions_match(other) && other.significant_positions_match(self)
    }

    fn significant_positions_match(&self, other: &Self) -> bool {
        self.0
            .iter()
            .filter(|(_, position)| position.is_significant())
            .all(|(key, position)| {
                other
                    .0
                    .get(key)
                    .is_some_and(|other_position| position.matches(other_position))
            })
    }
}

pub(super) fn token_positions(tokens: &[TokenBalance]) -> Positions {
    tokens
        .iter()
        .filter(|token| !token.id.is_empty())
        .map(|token| {
            (
                token.id.clone(),
                Position {
                    measure: token.amount,
                    value_usd: token_value_usd(token),
                },
            )
        })
        .collect()
}

pub(super) fn project_positions(projects: &[Project]) -> Positions {
    projects
        .iter()
        .flat_map(|project| {
            project.portfolio_items.iter().filter_map(move |item| {
                let net_usd_value = item.stats.net_usd_value;
                Some((
                    project_item_key(project, item)?.identifier(),
                    Position {
                        measure: net_usd_value,
                        value_usd: net_usd_value,
                    },
                ))
            })
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Display)]
pub(super) enum DebankRequest<'a> {
    #[strum(to_string = "token list on chain {chain_id}")]
    TokenList { chain_id: &'a str },
    #[strum(to_string = "project list")]
    ProjectList,
}

pub(super) struct AgreedFetch<'a> {
    pub(super) address: &'a str,
    pub(super) request: DebankRequest<'a>,
    pub(super) cancellation: &'a CancellationToken,
    pub(super) retry_pause: Duration,
}

impl AgreedFetch<'_> {
    pub(super) async fn fetch_until_agreed<T, Fetch, Fut>(
        &self,
        mut fetch: Fetch,
        positions: impl Fn(&T) -> Positions,
    ) -> Result<T>
    where
        Fetch: FnMut() -> Fut,
        Fut: Future<Output = Result<T>>,
    {
        let mut earlier_positions = Vec::<Positions>::with_capacity(MAX_FETCHES_PER_REQUEST);
        for attempt in 1..=MAX_FETCHES_PER_REQUEST {
            if attempt > 1 {
                self.pause_before_retry().await?;
            }
            ensure!(!self.cancellation.is_cancelled(), WALLET_SYNC_CANCELED);
            let response = fetch().await?;
            let response_positions = positions(&response);
            let agreements = earlier_positions
                .iter()
                .filter(|earlier| earlier.agrees_with(&response_positions))
                .count();
            if agreements >= response_positions.required_agreements() {
                return Ok(response);
            }
            if attempt > 1 && agreements == 0 {
                tracing::warn!(
                    address = self.address,
                    request = %self.request,
                    attempt,
                    "evmchain: debank response agrees with no earlier response"
                );
            }
            earlier_positions.push(response_positions);
        }
        bail!(
            "{NO_AGREEMENT}: {} for {} after {MAX_FETCHES_PER_REQUEST} fetches",
            self.request,
            self.address
        )
    }

    async fn pause_before_retry(&self) -> Result<()> {
        tokio::select! {
            _ = self.cancellation.cancelled() => bail!(WALLET_SYNC_CANCELED),
            _ = tokio::time::sleep(self.retry_pause) => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use anyhow::{Result, anyhow};
    use tokio::time::Instant;
    use tokio_util::sync::CancellationToken;

    use super::{
        AgreedFetch, DebankRequest, FETCH_RETRY_PAUSE, MAX_FETCHES_PER_REQUEST, NO_AGREEMENT, Position, Positions,
        project_positions, token_positions,
    };
    use crate::{
        clients::debank::{Project, ProjectItem, ProjectPool, ProjectStats, TokenBalance},
        wealth::adapters::debank::WALLET_SYNC_CANCELED,
    };

    const ADDRESS: &str = "0x1111111111111111111111111111111111111111";
    const FETCH_FAILED: &str = "debank request failed";

    fn positions<const N: usize>(entries: [(&str, f64, f64); N]) -> Positions {
        entries
            .into_iter()
            .map(|(key, measure, value_usd)| (key.to_owned(), Position { measure, value_usd }))
            .collect()
    }

    fn assert_agreement<const A: usize, const B: usize>(
        left: [(&str, f64, f64); A],
        right: [(&str, f64, f64); B],
        expected: bool,
    ) {
        let (left, right) = (positions(left), positions(right));
        assert_eq!(left.agrees_with(&right), expected, "{left:?} vs {right:?}");
        assert_eq!(right.agrees_with(&left), expected, "{right:?} vs {left:?}");
    }

    #[test]
    fn identical_and_empty_positions_agree() {
        assert_agreement([("0xtoken", 2.0, 2.0)], [("0xtoken", 2.0, 2.0)], true);
        assert_agreement([], [], true);
    }

    #[test]
    fn measures_agree_up_to_the_relative_tolerance() {
        assert_agreement([("0xtoken", 100.0, 100.0)], [("0xtoken", 98.0, 98.0)], true);
        assert_agreement([("0xtoken", 2.0, 2.0)], [("0xtoken", 2.0, 4.0)], true);
        assert_agreement([("0xtoken", 100.0, 100.0)], [("0xtoken", 97.9, 97.9)], false);
    }

    #[test]
    fn missing_or_extra_significant_positions_disagree() {
        assert_agreement([("0xtoken", 2.0, 2.0)], [], false);
        assert_agreement(
            [("0xtoken", 2.0, 2.0)],
            [("0xtoken", 2.0, 2.0), ("0xother", 3.0, 3.0)],
            false,
        );
    }

    #[test]
    fn differences_confined_to_dust_are_ignored() {
        assert_agreement(
            [("0xtoken", 2.0, 2.0), ("0xdust", 4.0, 0.04)],
            [("0xtoken", 2.0, 2.0), ("0xdust", 1.0, 0.01), ("0xotherdust", 3.0, 0.03)],
            true,
        );
        assert_agreement([("0xdust", 4.0, 0.04)], [], true);
    }

    #[test]
    fn a_position_significant_on_one_side_must_match_the_other() {
        assert_agreement([("0xtoken", 5.0, 0.05)], [], false);
        assert_agreement([("0xtoken", 5.0, 0.05)], [("0xtoken", 4.0, 0.04)], false);
        assert_agreement([("0xtoken", 5.0, 0.05)], [("0xtoken", 4.95, 0.0495)], true);
    }

    #[test]
    fn negative_values_are_significant_by_magnitude() {
        assert_agreement([("0xdebt", -5.0, -5.0)], [], false);
        assert_agreement([("0xdebt", -5.0, -5.0)], [("0xdebt", -4.0, -4.0)], false);
        assert_agreement([("0xdebt", -5.0, -5.0)], [("0xdebt", -4.95, -4.95)], true);
    }

    #[test]
    fn nan_in_either_field_on_either_side_disagrees() {
        assert_agreement([("0xtoken", f64::NAN, 2.0)], [("0xtoken", 2.0, 2.0)], false);
        assert_agreement([("0xtoken", 2.0, 2.0)], [("0xtoken", f64::NAN, 2.0)], false);
        assert_agreement([("0xtoken", 2.0, f64::NAN)], [("0xtoken", 2.0, 2.0)], false);
        assert_agreement([("0xtoken", 2.0, 2.0)], [("0xtoken", 2.0, f64::NAN)], false);
        assert_agreement([("0xtoken", 2.0, f64::NAN)], [("0xtoken", 2.0, f64::NAN)], false);
        assert_agreement([("0xtoken", 2.0, f64::NAN)], [("0xtoken", 2.0, 0.01)], false);
        assert_agreement([("0xtoken", 2.0, 0.01)], [("0xtoken", 2.0, f64::NAN)], false);
        assert_agreement([("0xtoken", f64::NAN, f64::NAN)], [], false);
    }

    fn token(id: &str, amount: f64) -> TokenBalance {
        TokenBalance {
            id: id.to_owned(),
            amount,
            price: 1.0,
            ..Default::default()
        }
    }

    #[test]
    fn token_positions_value_tokens_like_holdings_and_sum_duplicate_ids() {
        assert_eq!(
            token_positions(&[
                TokenBalance {
                    price: 0.5,
                    ..token("0xtoken", 2.0)
                },
                TokenBalance {
                    usd_value: 3.0,
                    usd_value_present: true,
                    ..token("0xtoken", 4.0)
                },
                TokenBalance {
                    usd_value_present: true,
                    ..token("0xother", 5.0)
                },
            ]),
            positions([("0xtoken", 6.0, 4.0), ("0xother", 5.0, 0.0)])
        );
    }

    fn project_item(pool: ProjectPool, net_usd_value: f64) -> ProjectItem {
        ProjectItem {
            pool,
            stats: ProjectStats {
                net_usd_value,
                net_usd_value_present: true,
            },
            ..Default::default()
        }
    }

    fn pool(id: &str, chain: &str) -> ProjectPool {
        ProjectPool {
            id: id.to_owned(),
            chain: chain.to_owned(),
            ..Default::default()
        }
    }

    #[test]
    fn project_positions_share_holding_keys_sum_duplicates_and_skip_unkeyed_items() {
        let projects = [
            Project {
                chain: "eth".to_owned(),
                portfolio_items: vec![
                    project_item(pool("pool", ""), 3.0),
                    project_item(
                        ProjectPool {
                            controller: "0xcontroller".to_owned(),
                            ..Default::default()
                        },
                        4.0,
                    ),
                    project_item(ProjectPool::default(), 5.0),
                ],
                ..Default::default()
            },
            Project {
                portfolio_items: vec![
                    project_item(pool("pool", "eth"), 2.0),
                    project_item(pool("pool", ""), 6.0),
                ],
                ..Default::default()
            },
        ];
        assert_eq!(
            project_positions(&projects),
            positions([("eth:pool", 5.0, 5.0), ("eth:0xcontroller", 4.0, 4.0)])
        );
    }

    #[test]
    fn project_positions_compare_items_on_every_chain() {
        let projects_with_base_item = |net_usd_value| {
            [Project {
                portfolio_items: vec![
                    project_item(pool("pool", "eth"), 3.0),
                    project_item(pool("pool", "base"), net_usd_value),
                ],
                ..Default::default()
            }]
        };
        assert_eq!(
            project_positions(&projects_with_base_item(4.0)),
            positions([("eth:pool", 3.0, 3.0), ("base:pool", 4.0, 4.0)])
        );
        assert!(
            !project_positions(&projects_with_base_item(4.0))
                .agrees_with(&project_positions(&projects_with_base_item(8.0)))
        );
    }

    struct FetchRun {
        result: Result<Vec<TokenBalance>>,
        fetches: usize,
    }

    async fn fetch_run(responses: Vec<Result<Vec<TokenBalance>>>, cancellation: &CancellationToken) -> FetchRun {
        fetch_run_with_pause(responses, cancellation, Duration::ZERO).await
    }

    async fn fetch_run_with_pause(
        responses: Vec<Result<Vec<TokenBalance>>>,
        cancellation: &CancellationToken,
        retry_pause: Duration,
    ) -> FetchRun {
        let mut responses = responses.into_iter();
        let mut fetches = 0;
        let result = AgreedFetch {
            address: ADDRESS,
            request: DebankRequest::TokenList { chain_id: "eth" },
            cancellation,
            retry_pause,
        }
        .fetch_until_agreed(
            || {
                fetches += 1;
                let response = responses.next().expect("no further fetch expected");
                async move { response }
            },
            |tokens: &Vec<TokenBalance>| token_positions(tokens),
        )
        .await;
        FetchRun { result, fetches }
    }

    fn right() -> Result<Vec<TokenBalance>> {
        Ok(vec![TokenBalance {
            symbol: "USDC".to_owned(),
            ..token("0xtoken", 2.0)
        }])
    }

    fn wrong(amount: f64) -> Result<Vec<TokenBalance>> {
        Ok(vec![token("0xforeign", amount)])
    }

    fn empty() -> Result<Vec<TokenBalance>> {
        Ok(Vec::new())
    }

    fn empty_id_only() -> Result<Vec<TokenBalance>> {
        Ok(vec![token("", 5.0)])
    }

    fn dust_only() -> Result<Vec<TokenBalance>> {
        Ok(vec![TokenBalance {
            price: 0.0,
            ..token("0xforeign", 1.0)
        }])
    }

    #[tokio::test]
    async fn accepts_the_latest_response_once_two_agree() {
        let latest = || {
            Ok(vec![TokenBalance {
                symbol: "latest".to_owned(),
                ..token("0xtoken", 2.0)
            }])
        };
        for (responses, expected_fetches) in [
            (vec![right(), latest()], 2),
            (vec![wrong(1.0), right(), latest()], 3),
            (vec![wrong(1.0), right(), wrong(5.0), latest()], 4),
            (vec![empty(), dust_only(), right(), latest()], 4),
        ] {
            let run = fetch_run(responses, &CancellationToken::new()).await;
            assert_eq!(run.fetches, expected_fetches);
            assert_eq!(run.result.unwrap(), latest().unwrap());
        }
    }

    #[tokio::test]
    async fn accepts_a_contentless_response_only_as_the_third_agreeing_one() {
        let run = fetch_run(vec![empty(), empty(), empty()], &CancellationToken::new()).await;
        assert_eq!(run.fetches, 3);
        assert_eq!(run.result.unwrap(), Vec::new());

        let run = fetch_run(
            vec![empty(), empty(), Err(anyhow!(FETCH_FAILED))],
            &CancellationToken::new(),
        )
        .await;
        assert_eq!(run.fetches, 3);
        assert_eq!(run.result.unwrap_err().to_string(), FETCH_FAILED);
    }

    #[tokio::test]
    async fn a_response_whose_only_significant_token_has_no_id_is_contentless() {
        assert_eq!(token_positions(&empty_id_only().unwrap()), positions([]));

        let run = fetch_run(
            vec![empty_id_only(), empty_id_only(), Err(anyhow!(FETCH_FAILED))],
            &CancellationToken::new(),
        )
        .await;
        assert_eq!(run.fetches, 3);
        assert_eq!(run.result.unwrap_err().to_string(), FETCH_FAILED);
    }

    #[tokio::test]
    async fn fails_at_the_cap_when_two_contentless_responses_agree_but_no_third_does() {
        let responses = [empty(), empty()]
            .into_iter()
            .chain((1..=MAX_FETCHES_PER_REQUEST).map(|index| wrong(2.0_f64.powi(index as i32))))
            .collect();
        let run = fetch_run(responses, &CancellationToken::new()).await;
        assert_eq!(run.fetches, MAX_FETCHES_PER_REQUEST);
        assert_eq!(
            run.result.unwrap_err().to_string(),
            format!("{NO_AGREEMENT}: token list on chain eth for {ADDRESS} after {MAX_FETCHES_PER_REQUEST} fetches")
        );
    }

    #[tokio::test]
    async fn fails_when_no_two_responses_agree() {
        let responses = (1..=MAX_FETCHES_PER_REQUEST + 1)
            .map(|index| wrong(2.0_f64.powi(index as i32)))
            .collect();
        let run = fetch_run(responses, &CancellationToken::new()).await;
        assert_eq!(run.fetches, MAX_FETCHES_PER_REQUEST);
        assert_eq!(
            run.result.unwrap_err().to_string(),
            format!("{NO_AGREEMENT}: token list on chain eth for {ADDRESS} after {MAX_FETCHES_PER_REQUEST} fetches")
        );
    }

    #[tokio::test]
    async fn names_the_project_list_request() {
        let result = AgreedFetch {
            address: ADDRESS,
            request: DebankRequest::ProjectList,
            cancellation: &CancellationToken::new(),
            retry_pause: Duration::ZERO,
        }
        .fetch_until_agreed(
            {
                let mut net_usd_value = 1.0;
                move || {
                    net_usd_value *= 2.0;
                    let projects = vec![Project {
                        portfolio_items: vec![project_item(pool("pool", "eth"), net_usd_value)],
                        ..Default::default()
                    }];
                    async move { Ok((projects, String::new())) }
                }
            },
            |(projects, _): &(Vec<Project>, String)| project_positions(projects),
        )
        .await;
        assert_eq!(
            result.unwrap_err().to_string(),
            format!("{NO_AGREEMENT}: project list for {ADDRESS} after {MAX_FETCHES_PER_REQUEST} fetches")
        );
    }

    #[tokio::test]
    async fn a_fetch_error_propagates_without_further_fetches() {
        let run = fetch_run(
            vec![wrong(1.0), Err(anyhow!(FETCH_FAILED)), right(), right()],
            &CancellationToken::new(),
        )
        .await;
        assert_eq!(run.fetches, 2);
        assert_eq!(run.result.unwrap_err().to_string(), FETCH_FAILED);
    }

    #[tokio::test]
    async fn a_cancelled_token_fails_without_fetching() {
        let cancellation = CancellationToken::new();
        cancellation.cancel();
        let run = fetch_run(vec![right(), right()], &cancellation).await;
        assert_eq!(run.fetches, 0);
        assert_eq!(run.result.unwrap_err().to_string(), WALLET_SYNC_CANCELED);
    }

    #[tokio::test]
    async fn cancellation_between_attempts_stops_further_fetches() {
        let cancellation = CancellationToken::new();
        let mut fetches = 0;
        let result = AgreedFetch {
            address: ADDRESS,
            request: DebankRequest::TokenList { chain_id: "eth" },
            cancellation: &cancellation,
            retry_pause: Duration::ZERO,
        }
        .fetch_until_agreed(
            || {
                fetches += 1;
                cancellation.cancel();
                async { right() }
            },
            |tokens: &Vec<TokenBalance>| token_positions(tokens),
        )
        .await;
        assert_eq!(fetches, 1);
        assert_eq!(result.unwrap_err().to_string(), WALLET_SYNC_CANCELED);
    }

    #[tokio::test(start_paused = true)]
    async fn pauses_only_between_attempts() {
        for (responses, expected_fetches, expected_pauses) in [
            (vec![right(), right()], 2, 1),
            (vec![wrong(1.0), right(), right()], 3, 2),
            (vec![Err(anyhow!(FETCH_FAILED))], 1, 0),
        ] {
            let started = Instant::now();
            let run = fetch_run_with_pause(responses, &CancellationToken::new(), FETCH_RETRY_PAUSE).await;
            assert_eq!(run.fetches, expected_fetches);
            assert_eq!(started.elapsed(), FETCH_RETRY_PAUSE * expected_pauses);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn does_not_pause_after_the_final_attempt() {
        let responses = (1..=MAX_FETCHES_PER_REQUEST)
            .map(|index| wrong(2.0_f64.powi(index as i32)))
            .collect();
        let started = Instant::now();
        let run = fetch_run_with_pause(responses, &CancellationToken::new(), FETCH_RETRY_PAUSE).await;
        assert_eq!(run.fetches, MAX_FETCHES_PER_REQUEST);
        assert!(run.result.is_err());
        assert_eq!(
            started.elapsed(),
            FETCH_RETRY_PAUSE * (MAX_FETCHES_PER_REQUEST as u32 - 1)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn cancellation_during_the_pause_returns_without_another_fetch() {
        let cancellation = CancellationToken::new();
        let cancel_after = Duration::from_secs(2);
        let started = Instant::now();
        let (run, ()) = tokio::join!(
            fetch_run_with_pause(vec![right(), right()], &cancellation, FETCH_RETRY_PAUSE),
            async {
                tokio::time::sleep(cancel_after).await;
                cancellation.cancel();
            }
        );
        assert_eq!(run.fetches, 1);
        assert_eq!(run.result.unwrap_err().to_string(), WALLET_SYNC_CANCELED);
        assert_eq!(started.elapsed(), cancel_after);
    }
}
