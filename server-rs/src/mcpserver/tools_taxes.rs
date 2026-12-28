use anyhow::{Result, bail, ensure};
use async_graphql::ID;
use schemars::JsonSchema;
use serde::Deserialize;

use super::{
    Server,
    projections::{LeanList, map_list},
    projections_taxes::{
        LeanDeleteTaxEntry, LeanTaxDividendPayload, LeanTaxEstimatePayload, LeanTaxItemPayload, LeanTaxPayStubPayload,
        LeanTaxProfile, LeanTaxProfilePayload, LeanTaxRates, map_tax_dividend, map_tax_estimate, map_tax_item,
        map_tax_pay_stub, map_tax_profile, map_tax_profile_payload, map_tax_profiles,
    },
    tools::{CONFIRM_REQUIRED, Output, dollars},
};
use crate::{
    apierror::ApiError,
    ids::{GlobalId, GlobalIdType},
    money::Cents,
    schema::{
        CreateTaxDividendInput, CreateTaxItemInput, CreateTaxPayStubInput, DeleteTaxDeductionInput,
        DeleteTaxDividendInput, DeleteTaxItemInput, DeleteTaxPayStubInput, DeleteTaxProfileInput, SetTaxProfileInput,
        SetTaxProfilePayload, TaxEstimate, TaxEstimateInput, TaxProfile, TaxProfilesInput, TaxRatesInput,
        UpdateTaxDividendInput, UpdateTaxItemInput, UpdateTaxPayStubInput,
    },
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct DeleteTaxEntryInput {
    #[schemars(with = "GlobalId")]
    pub(super) id: ID,
    pub(super) confirm: bool,
}

fn tax_estimate_summary(estimate: Option<&TaxEstimate>, owner_id: &ID, year: i32) -> String {
    let Some(estimate) = estimate else {
        return format!("No tax profile for owner {} in {year}.", owner_id.as_str());
    };
    let owner = &estimate.profile.owner.name;
    let Some(computation) = &estimate.computation else {
        return format!(
            "{owner} {year}: no rate table for {} {}; estimate unsupported.",
            estimate.profile.filing_status, estimate.profile.resident_state
        );
    };
    format!(
        "{owner} {year}: total taxes ${}, {} (federal {}, payroll {}, {} {}).",
        dollars(computation.totals.total_taxes),
        owed_or_refund(computation.totals.total_owed),
        owed_or_refund(computation.federal.owed),
        owed_or_refund(computation.payroll.owed),
        computation.state.state,
        owed_or_refund(computation.state.owed)
    )
}

fn also_changed(affected_profiles: &[TaxProfile]) -> String {
    affected_profiles
        .iter()
        .map(|profile| match &profile.partner {
            Some(partner) => format!(
                " {} {} now files {} with {}.",
                profile.owner.name, profile.year, profile.filing_status, partner.name
            ),
            None => format!(
                " Un-paired {} {}, now {}.",
                profile.owner.name, profile.year, profile.filing_status
            ),
        })
        .collect()
}

fn owed_or_refund(amount: Cents) -> String {
    if amount < Cents(0) { format!("refund ${}", dollars(-amount)) } else { format!("owed ${}", dollars(amount)) }
}

impl Server {
    pub(super) async fn tax_estimate(&self, input: TaxEstimateInput) -> Result<Output<LeanTaxEstimatePayload>> {
        let (owner_id, year) = (input.owner_id.clone(), input.year);
        let estimate = self.resolver.tax_estimate(input).await?;
        Ok(Output {
            summary: tax_estimate_summary(estimate.as_ref(), &owner_id, year),
            value: LeanTaxEstimatePayload {
                estimate: estimate.map(map_tax_estimate),
            },
        })
    }

    pub(super) async fn list_tax_profiles(&self, input: TaxProfilesInput) -> Result<Output<LeanList<LeanTaxProfile>>> {
        let list = self.resolver.tax_profiles(Some(input)).await?;
        Ok(Output {
            summary: format!("Fetched {} tax profiles.", list.items.len()),
            value: map_list(list.items, map_tax_profile),
        })
    }

    pub(super) async fn tax_rates(&self, input: TaxRatesInput) -> Result<Output<LeanTaxRates>> {
        let rates = self.resolver.tax_rates(input).await?;
        Ok(Output {
            summary: format!(
                "{} {} {} rate tables.",
                rates.year, rates.filing_status, rates.state.state
            ),
            value: rates.into(),
        })
    }

    pub(super) async fn set_tax_profile(&self, input: SetTaxProfileInput) -> Result<Output<LeanTaxProfilePayload>> {
        let SetTaxProfilePayload {
            profile,
            affected_profiles,
        } = self.resolver.set_tax_profile(input).await?;
        Ok(Output {
            summary: format!(
                "Set tax profile for {} {}: {} {}{}.{}",
                profile.owner.name,
                profile.year,
                profile.filing_status,
                profile.resident_state,
                profile
                    .partner
                    .as_ref()
                    .map(|partner| format!(" with {}", partner.name))
                    .unwrap_or_default(),
                also_changed(&affected_profiles)
            ),
            value: map_tax_profile_payload(profile, affected_profiles),
        })
    }

    pub(super) async fn create_tax_pay_stub(
        &self,
        input: CreateTaxPayStubInput,
    ) -> Result<Output<LeanTaxPayStubPayload>> {
        let stub = self.resolver.create_tax_pay_stub(input).await?.pay_stub;
        Ok(Output {
            summary: format!("Created pay stub for {}.", stub.employer),
            value: LeanTaxPayStubPayload {
                pay_stub: map_tax_pay_stub(stub),
            },
        })
    }

    pub(super) async fn update_tax_pay_stub(
        &self,
        input: UpdateTaxPayStubInput,
    ) -> Result<Output<LeanTaxPayStubPayload>> {
        let stub = self.resolver.update_tax_pay_stub(input).await?.pay_stub;
        Ok(Output {
            summary: format!("Updated pay stub for {}.", stub.employer),
            value: LeanTaxPayStubPayload {
                pay_stub: map_tax_pay_stub(stub),
            },
        })
    }

    pub(super) async fn create_tax_dividend(
        &self,
        input: CreateTaxDividendInput,
    ) -> Result<Output<LeanTaxDividendPayload>> {
        let dividend = self.resolver.create_tax_dividend(input).await?.dividend;
        Ok(Output {
            summary: format!("Created dividend for {}.", dividend.fund),
            value: LeanTaxDividendPayload {
                dividend: map_tax_dividend(dividend),
            },
        })
    }

    pub(super) async fn update_tax_dividend(
        &self,
        input: UpdateTaxDividendInput,
    ) -> Result<Output<LeanTaxDividendPayload>> {
        let dividend = self.resolver.update_tax_dividend(input).await?.dividend;
        Ok(Output {
            summary: format!("Updated dividend for {}.", dividend.fund),
            value: LeanTaxDividendPayload {
                dividend: map_tax_dividend(dividend),
            },
        })
    }

    pub(super) async fn create_tax_item(&self, input: CreateTaxItemInput) -> Result<Output<LeanTaxItemPayload>> {
        let item = self.resolver.create_tax_item(input).await?.item;
        Ok(Output {
            summary: format!("Created {} item {}.", item.group, item.name),
            value: LeanTaxItemPayload {
                item: map_tax_item(item),
            },
        })
    }

    pub(super) async fn update_tax_item(&self, input: UpdateTaxItemInput) -> Result<Output<LeanTaxItemPayload>> {
        let item = self.resolver.update_tax_item(input).await?.item;
        Ok(Output {
            summary: format!("Updated {} item {}.", item.group, item.name),
            value: LeanTaxItemPayload {
                item: map_tax_item(item),
            },
        })
    }

    pub(super) async fn delete_tax_entry(&self, input: DeleteTaxEntryInput) -> Result<Output<LeanDeleteTaxEntry>> {
        ensure!(input.confirm, ApiError::bad_input(CONFIRM_REQUIRED));
        let id = input.id;
        let typ = GlobalId::decode(id.as_str())?.typ;
        let (success, affected_profiles) = match typ {
            GlobalIdType::TaxProfile => {
                let payload = self.resolver.delete_tax_profile(DeleteTaxProfileInput { id }).await?;
                (payload.success, payload.affected_profiles)
            }
            GlobalIdType::TaxPayStub => (
                self.resolver
                    .delete_tax_pay_stub(DeleteTaxPayStubInput { id })
                    .await?
                    .success,
                Vec::new(),
            ),
            GlobalIdType::TaxDividend => (
                self.resolver
                    .delete_tax_dividend(DeleteTaxDividendInput { id })
                    .await?
                    .success,
                Vec::new(),
            ),
            GlobalIdType::TaxItem => (
                self.resolver.delete_tax_item(DeleteTaxItemInput { id }).await?.success,
                Vec::new(),
            ),
            GlobalIdType::TaxDeduction => (
                self.resolver
                    .delete_tax_deduction(DeleteTaxDeductionInput { id })
                    .await?
                    .success,
                Vec::new(),
            ),
            other => bail!(ApiError::bad_input(format!(
                "id must be a TaxProfile, TaxPayStub, TaxDividend, TaxItem or TaxDeduction, not {other}"
            ))),
        };
        Ok(Output {
            summary: format!("Deleted {typ}: {success}.{}", also_changed(&affected_profiles)),
            value: LeanDeleteTaxEntry {
                success,
                affected_profiles: map_tax_profiles(affected_profiles),
            },
        })
    }
}
