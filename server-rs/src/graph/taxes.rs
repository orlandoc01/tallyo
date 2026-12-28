use anyhow::Result;

use super::{
    Resolver,
    ids::{local_id, local_ids},
};
use crate::{
    ids::GlobalIdType,
    schema::{
        CreateTaxDeductionInput, CreateTaxDeductionPayload, CreateTaxDividendInput, CreateTaxDividendPayload,
        CreateTaxItemInput, CreateTaxItemPayload, CreateTaxPayStubInput, CreateTaxPayStubPayload,
        DeleteTaxDeductionInput, DeleteTaxDeductionPayload, DeleteTaxDividendInput, DeleteTaxDividendPayload,
        DeleteTaxItemInput, DeleteTaxItemPayload, DeleteTaxPayStubInput, DeleteTaxPayStubPayload,
        DeleteTaxProfileInput, DeleteTaxProfilePayload, SetTaxDeductionMethodInput, SetTaxDeductionMethodPayload,
        SetTaxProfileInput, SetTaxProfilePayload, TaxEstimate, TaxEstimateInput, TaxProfileList, TaxProfilesInput,
        TaxRates, TaxRatesInput, UpdateTaxDeductionInput, UpdateTaxDeductionPayload, UpdateTaxDividendInput,
        UpdateTaxDividendPayload, UpdateTaxItemInput, UpdateTaxItemPayload, UpdateTaxPayStubInput,
        UpdateTaxPayStubPayload,
    },
    taxes,
};

impl Resolver {
    pub async fn tax_profiles(&self, input: Option<TaxProfilesInput>) -> Result<TaxProfileList> {
        let owner_ids = input
            .and_then(|input| input.owner_ids)
            .map(|ids| local_ids(Some(&ids), GlobalIdType::Owner))
            .transpose()?;
        taxes::tax_profiles(&self.pool, owner_ids.as_deref()).await
    }

    pub async fn tax_estimate(&self, input: TaxEstimateInput) -> Result<Option<TaxEstimate>> {
        let owner_id = local_id(&input.owner_id, GlobalIdType::Owner)?;
        taxes::tax_estimate(&self.pool, owner_id, input.year).await
    }

    pub async fn tax_rates(&self, input: TaxRatesInput) -> Result<TaxRates> {
        taxes::tax_rates(input)
    }

    pub async fn set_tax_profile(&self, input: SetTaxProfileInput) -> Result<SetTaxProfilePayload> {
        let owner_id = local_id(&input.owner_id, GlobalIdType::Owner)?;
        let partner_owner_id = input
            .partner_owner_id
            .as_ref()
            .map(|id| local_id(id, GlobalIdType::Owner))
            .transpose()?;
        taxes::set_tax_profile(&self.pool, owner_id, partner_owner_id, input).await
    }

    pub async fn set_tax_deduction_method(
        &self,
        input: SetTaxDeductionMethodInput,
    ) -> Result<SetTaxDeductionMethodPayload> {
        let owner_id = local_id(&input.owner_id, GlobalIdType::Owner)?;
        taxes::set_tax_deduction_method(&self.pool, owner_id, input).await
    }

    pub async fn delete_tax_profile(&self, input: DeleteTaxProfileInput) -> Result<DeleteTaxProfilePayload> {
        let id = local_id(&input.id, GlobalIdType::TaxProfile)?;
        taxes::delete_tax_profile(&self.pool, id).await
    }

    pub async fn create_tax_pay_stub(&self, input: CreateTaxPayStubInput) -> Result<CreateTaxPayStubPayload> {
        let owner_id = local_id(&input.owner_id, GlobalIdType::Owner)?;
        Ok(CreateTaxPayStubPayload {
            pay_stub: taxes::create_tax_pay_stub(&self.pool, owner_id, input).await?,
        })
    }

    pub async fn update_tax_pay_stub(&self, input: UpdateTaxPayStubInput) -> Result<UpdateTaxPayStubPayload> {
        let id = local_id(&input.id, GlobalIdType::TaxPayStub)?;
        Ok(UpdateTaxPayStubPayload {
            pay_stub: taxes::update_tax_pay_stub(&self.pool, id, input).await?,
        })
    }

    pub async fn delete_tax_pay_stub(&self, input: DeleteTaxPayStubInput) -> Result<DeleteTaxPayStubPayload> {
        let id = local_id(&input.id, GlobalIdType::TaxPayStub)?;
        Ok(DeleteTaxPayStubPayload {
            success: taxes::delete_tax_pay_stub(&self.pool, id).await?,
        })
    }

    pub async fn create_tax_dividend(&self, input: CreateTaxDividendInput) -> Result<CreateTaxDividendPayload> {
        let owner_id = local_id(&input.owner_id, GlobalIdType::Owner)?;
        Ok(CreateTaxDividendPayload {
            dividend: taxes::create_tax_dividend(&self.pool, owner_id, input).await?,
        })
    }

    pub async fn update_tax_dividend(&self, input: UpdateTaxDividendInput) -> Result<UpdateTaxDividendPayload> {
        let id = local_id(&input.id, GlobalIdType::TaxDividend)?;
        Ok(UpdateTaxDividendPayload {
            dividend: taxes::update_tax_dividend(&self.pool, id, input).await?,
        })
    }

    pub async fn delete_tax_dividend(&self, input: DeleteTaxDividendInput) -> Result<DeleteTaxDividendPayload> {
        let id = local_id(&input.id, GlobalIdType::TaxDividend)?;
        Ok(DeleteTaxDividendPayload {
            success: taxes::delete_tax_dividend(&self.pool, id).await?,
        })
    }

    pub async fn create_tax_item(&self, input: CreateTaxItemInput) -> Result<CreateTaxItemPayload> {
        let owner_id = local_id(&input.owner_id, GlobalIdType::Owner)?;
        Ok(CreateTaxItemPayload {
            item: taxes::create_tax_item(&self.pool, owner_id, input).await?,
        })
    }

    pub async fn update_tax_item(&self, input: UpdateTaxItemInput) -> Result<UpdateTaxItemPayload> {
        let id = local_id(&input.id, GlobalIdType::TaxItem)?;
        Ok(UpdateTaxItemPayload {
            item: taxes::update_tax_item(&self.pool, id, input).await?,
        })
    }

    pub async fn delete_tax_item(&self, input: DeleteTaxItemInput) -> Result<DeleteTaxItemPayload> {
        let id = local_id(&input.id, GlobalIdType::TaxItem)?;
        Ok(DeleteTaxItemPayload {
            success: taxes::delete_tax_item(&self.pool, id).await?,
        })
    }

    pub async fn create_tax_deduction(&self, input: CreateTaxDeductionInput) -> Result<CreateTaxDeductionPayload> {
        let owner_id = local_id(&input.owner_id, GlobalIdType::Owner)?;
        Ok(CreateTaxDeductionPayload {
            deduction: taxes::create_tax_deduction(&self.pool, owner_id, input).await?,
        })
    }

    pub async fn update_tax_deduction(&self, input: UpdateTaxDeductionInput) -> Result<UpdateTaxDeductionPayload> {
        let id = local_id(&input.id, GlobalIdType::TaxDeduction)?;
        Ok(UpdateTaxDeductionPayload {
            deduction: taxes::update_tax_deduction(&self.pool, id, input).await?,
        })
    }

    pub async fn delete_tax_deduction(&self, input: DeleteTaxDeductionInput) -> Result<DeleteTaxDeductionPayload> {
        let id = local_id(&input.id, GlobalIdType::TaxDeduction)?;
        Ok(DeleteTaxDeductionPayload {
            success: taxes::delete_tax_deduction(&self.pool, id).await?,
        })
    }
}
