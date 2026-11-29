use std::borrow::Cow;

use anyhow::{Result, ensure};
use rmcp::model::{JsonObject, Tool};
use serde_json::Value;

use super::{
    Server,
    projections::{LeanAccount, map_hydrated_account},
    tools::ToolSpec,
};
use crate::{
    admin::{ExperimentalConfig, ExperimentalFeature},
    apierror::ApiError,
    graph::HydratedAccount,
};

pub(super) const CREDIT_CARD_REQUIRES_FEATURE: &str =
    "creditCard requires the credit_cards_extended experimental feature";

impl Server {
    pub(super) fn experimental(&self) -> ExperimentalConfig {
        self.resolver.admin.manager.sections().experimental.fields
    }

    pub(super) fn account_mapper(&self) -> impl Fn(HydratedAccount) -> LeanAccount {
        let card_details = self.experimental().allows(ExperimentalFeature::CreditCardsExtended);
        move |hydrated| {
            map_hydrated_account(HydratedAccount {
                credit_card: hydrated.credit_card.filter(|_| card_details),
                ..hydrated
            })
        }
    }

    // Checked on the raw arguments so a malformed creditCard gets this error, not a bind error.
    pub(super) fn ensure_card_details_allowed(&self, spec: &ToolSpec, arguments: &JsonObject) -> Result<()> {
        let withheld = spec.card_details.is_some()
            && arguments.get("creditCard").is_some_and(|value| !value.is_null())
            && !self.experimental().allows(ExperimentalFeature::CreditCardsExtended);
        ensure!(!withheld, ApiError::bad_input(CREDIT_CARD_REQUIRES_FEATURE));
        Ok(())
    }
}

impl ToolSpec {
    pub(super) fn allowed(&self, flags: ExperimentalConfig) -> bool {
        self.feature.is_none_or(|feature| flags.allows(feature))
    }

    pub(super) fn definition(&self, flags: ExperimentalConfig) -> Tool {
        let mut input_schema = (self.input_schema)();
        let description = match self.card_details {
            Some(suffix) if flags.allows(ExperimentalFeature::CreditCardsExtended) => {
                Cow::Owned(format!("{} {suffix}", self.description))
            }
            Some(_) => {
                if let Some(properties) = input_schema.get_mut("properties").and_then(Value::as_object_mut) {
                    properties.remove("creditCard");
                }
                Cow::Borrowed(self.description)
            }
            None => Cow::Borrowed(self.description),
        };
        Tool::new(self.name, description, input_schema).with_annotations(self.kind.annotations())
    }
}
