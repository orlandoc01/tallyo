use anyhow::Result;

use super::{
    Server,
    projections_tax_deductions::{LeanTaxDeductionPayload, map_tax_deduction},
    projections_taxes::{LeanTaxProfilePayload, map_tax_profile_payload},
    tools::Output,
};
use crate::schema::{
    CreateTaxDeductionInput, SetTaxDeductionMethodInput, SetTaxDeductionMethodPayload, UpdateTaxDeductionInput,
};

impl Server {
    pub(super) async fn set_tax_deduction_method(
        &self,
        input: SetTaxDeductionMethodInput,
    ) -> Result<Output<LeanTaxProfilePayload>> {
        let SetTaxDeductionMethodPayload {
            profile,
            affected_profiles,
        } = self.resolver.set_tax_deduction_method(input).await?;
        Ok(Output {
            summary: format!(
                "Set deduction method for {} {}: {}.{}",
                profile.owner.name,
                profile.year,
                profile.deduction_method,
                affected_profiles
                    .iter()
                    .map(|partner| format!(" {} {} follows.", partner.owner.name, partner.year))
                    .collect::<String>()
            ),
            value: map_tax_profile_payload(profile, affected_profiles),
        })
    }

    pub(super) async fn create_tax_deduction(
        &self,
        input: CreateTaxDeductionInput,
    ) -> Result<Output<LeanTaxDeductionPayload>> {
        let deduction = self.resolver.create_tax_deduction(input).await?.deduction;
        Ok(Output {
            summary: format!("Created {} deduction {}.", deduction.group, deduction.name),
            value: LeanTaxDeductionPayload {
                deduction: map_tax_deduction(deduction),
            },
        })
    }

    pub(super) async fn update_tax_deduction(
        &self,
        input: UpdateTaxDeductionInput,
    ) -> Result<Output<LeanTaxDeductionPayload>> {
        let deduction = self.resolver.update_tax_deduction(input).await?.deduction;
        Ok(Output {
            summary: format!("Updated {} deduction {}.", deduction.group, deduction.name),
            value: LeanTaxDeductionPayload {
                deduction: map_tax_deduction(deduction),
            },
        })
    }
}
