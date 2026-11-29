mod health;

use std::{
    collections::HashMap,
    sync::{Mutex as StdMutex, MutexGuard},
};

use anyhow::{Context, Result};
use sqlx::SqlitePool;
use tokio::sync::{Mutex, RwLock, RwLockReadGuard, mpsc};
use tokio_util::sync::CancellationToken;

use health::{HealthState, Run};
pub use health::{LlmHealth, LlmHealthSnapshot};

use crate::{
    apierror::ApiError,
    transactions::{
        llm::{Confidence, LlmTransaction, OllamaCategorizer},
        store::llm_store,
    },
};

const LLM_BATCH_LIMIT: i64 = 200;

pub(super) struct LlmWorker {
    pool: SqlitePool,
    categorizer: RwLock<Option<OllamaCategorizer>>,
    state: StdMutex<HealthState>,
    trigger: mpsc::Sender<()>,
    receiver: Mutex<Option<mpsc::Receiver<()>>>,
}

impl LlmWorker {
    pub(super) fn new(pool: SqlitePool) -> Self {
        let (trigger, receiver) = mpsc::channel(1);
        Self {
            pool,
            categorizer: RwLock::new(None),
            state: StdMutex::default(),
            trigger,
            receiver: Mutex::new(Some(receiver)),
        }
    }

    pub(super) async fn set_categorizer(&self, categorizer: Option<OllamaCategorizer>) -> Result<()> {
        match categorizer {
            Some(categorizer) => self.enable(categorizer).await,
            None => self.disable().await,
        }
        Ok(())
    }

    pub(super) async fn enable(&self, categorizer: OllamaCategorizer) {
        let mut current = self.categorizer.write().await;
        *current = Some(categorizer);
        drop(current);
        self.state().start_generation(true, LlmHealth::clear_error);
        self.signal();
    }

    pub(super) async fn disable(&self) {
        let mut current = self.categorizer.write().await;
        self.state()
            .start_generation(false, |health| *health = LlmHealth::default());
        if current.take().is_none() {
            return;
        }
        if let Err(error) = llm_store::clear_staged(&self.pool, None).await {
            tracing::error!(%error, "clear staged transactions on llm disable");
        } else {
            tracing::info!("llm categorization disabled; cleared staged transactions");
        }
    }

    pub(super) async fn enabled(&self) -> bool {
        self.categorizer.read().await.is_some()
    }

    pub(super) async fn health_snapshot(&self) -> LlmHealthSnapshot {
        LlmHealthSnapshot {
            enabled: self.enabled().await,
            health: self.state().health.clone(),
        }
    }

    fn state(&self) -> MutexGuard<'_, HealthState> {
        self.state.lock().expect("llm health lock poisoned")
    }

    pub(super) async fn staging_guard(&self) -> RwLockReadGuard<'_, Option<OllamaCategorizer>> {
        self.categorizer.read().await
    }

    pub(super) fn signal(&self) {
        let _ = self.trigger.try_send(());
    }

    pub(super) async fn prepare_startup(&self) -> Result<()> {
        if self.enabled().await {
            self.signal();
            return Ok(());
        }
        llm_store::clear_staged(&self.pool, None).await
    }

    pub(super) async fn reprocess_uncategorized(&self) -> Result<u64> {
        let categorizer = self.staging_guard().await;
        if categorizer.is_none() {
            return Err(ApiError::bad_input("LLM categorization is not enabled").into());
        }
        let staged = llm_store::stage_uncategorized(&self.pool).await?;
        drop(categorizer);
        self.signal();
        Ok(staged)
    }

    pub(super) async fn run(&self, cancel: CancellationToken) {
        let Some(mut receiver) = self.receiver.lock().await.take() else {
            tracing::warn!("llm worker already running");
            return;
        };
        loop {
            tokio::select! {
                _ = cancel.cancelled() => return,
                trigger = receiver.recv() => match trigger {
                    Some(()) => {
                        if self.enabled().await {
                            self.drain().await;
                        }
                    }
                    None => return,
                },
            }
        }
    }

    async fn drain(&self) {
        loop {
            let generation = self.state().generation;
            let outcome = match self.categorize().await {
                Ok(Run::Idle) if self.state().unverified => self.probe().await,
                outcome => outcome,
            };
            if !self.state().record(generation, &outcome) {
                if let Err(error) = outcome {
                    tracing::warn!(%error, "ignoring llm categorization result from a previous configuration");
                }
                if self.enabled().await {
                    continue;
                }
                return;
            }
            match outcome {
                Ok(Run::Categorized) => {}
                Ok(_) => return,
                Err(error) => {
                    tracing::error!(%error, "llm categorization failed");
                    self.release_staged().await;
                    return;
                }
            }
        }
    }

    async fn release_staged(&self) {
        match llm_store::clear_staged(&self.pool, None).await {
            Ok(()) => tracing::warn!("llm categorization failed; released staged transactions uncategorized"),
            Err(error) => tracing::error!(%error, "release staged transactions after llm failure"),
        }
    }

    async fn probe(&self) -> Result<Run> {
        let Some(categorizer) = self.categorizer.read().await.as_ref().cloned() else {
            return Ok(Run::Idle);
        };
        categorizer.probe().await.context("llm connection check")?;
        tracing::info!("llm connection check passed");
        Ok(Run::Probed)
    }

    async fn categorize(&self) -> Result<Run> {
        let transactions = llm_store::uncategorized_for_llm(&self.pool, LLM_BATCH_LIMIT).await?;
        if transactions.is_empty() {
            return Ok(Run::Idle);
        }
        let global_examples = llm_store::top_merchant_examples(&self.pool, 20)
            .await
            .unwrap_or_else(|error| {
                tracing::error!(%error, "fetch global llm examples");
                Vec::new()
            });
        let transactions = self.annotate_similar_examples(transactions).await;
        let Some(categorizer) = self.categorizer.read().await.as_ref().cloned() else {
            return Ok(Run::Idle);
        };
        let pfc2_matches = transactions
            .iter()
            .map(|transaction| (transaction.id, transaction.has_pfc2_match))
            .collect::<HashMap<_, _>>();
        let total = transactions.len();
        let batches = total.div_ceil(categorizer.batch_size());
        let mut applied = 0;
        tracing::info!(
            uncategorized = total,
            global_examples = global_examples.len(),
            "running llm categorization"
        );
        let system_prompt = categorizer.system_prompt(&global_examples);
        for (index, batch) in transactions.chunks(categorizer.batch_size()).enumerate() {
            let results = categorizer.categorize_batch(&system_prompt, batch).await?;
            applied += self.apply_results(results, &pfc2_matches).await?;
            llm_store::clear_staged(
                &self.pool,
                Some(&batch.iter().map(|transaction| transaction.id).collect::<Vec<_>>()),
            )
            .await?;
            tracing::info!(
                batch = index + 1,
                batches,
                processed = ((index + 1) * categorizer.batch_size()).min(total),
                total,
                categorized = applied,
                "llm categorization progress"
            );
        }
        tracing::info!(submitted = total, categorized = applied, "llm categorization complete");
        Ok(Run::Categorized)
    }

    async fn annotate_similar_examples(&self, mut transactions: Vec<LlmTransaction>) -> Vec<LlmTransaction> {
        let keys = transactions
            .iter()
            .map(|transaction| llm_store::similar_merchant_key(transaction.display_name()))
            .collect::<Vec<_>>();
        let examples_by_key = llm_store::similar_examples_by_key(&self.pool, &keys)
            .await
            .unwrap_or_else(|error| {
                tracing::error!(%error, "fetch similar llm examples");
                HashMap::new()
            });
        for (transaction, key) in transactions.iter_mut().zip(&keys) {
            transaction.similar_examples = examples_by_key.get(key).cloned().unwrap_or_default();
        }
        transactions
    }

    async fn apply_results(
        &self,
        results: Vec<crate::transactions::llm::LlmResult>,
        pfc2_matches: &HashMap<i64, bool>,
    ) -> Result<usize> {
        let mut applied = 0;
        for result in results {
            if pfc2_matches.get(&result.transaction_id).copied().unwrap_or_default()
                && result.confidence != Confidence::High
            {
                continue;
            }
            llm_store::apply_category(&self.pool, result.transaction_id, result.category_id).await?;
            applied += 1;
            tracing::info!(
                transaction_id = result.transaction_id,
                category = result.category_name,
                confidence = ?result.confidence,
                "llm categorized transaction"
            );
        }
        Ok(applied)
    }
}

#[cfg(test)]
mod generation_tests;
#[cfg(test)]
mod health_tests;
#[cfg(test)]
mod tests;
