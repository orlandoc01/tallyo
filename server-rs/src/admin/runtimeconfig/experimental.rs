use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(default)]
pub struct ExperimentalConfig {
    pub taxes: bool,
    pub credit_cards_extended: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExperimentalFeature {
    Taxes,
    CreditCardsExtended,
}

impl ExperimentalConfig {
    pub fn allows(self, feature: ExperimentalFeature) -> bool {
        match feature {
            ExperimentalFeature::Taxes => self.taxes,
            ExperimentalFeature::CreditCardsExtended => self.credit_cards_extended,
        }
    }
}
