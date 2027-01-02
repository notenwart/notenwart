// SPDX-License-Identifier: AGPL-3.0-or-later
//! Printed parts lent from the archive: the staff keep them, everyone sees what they borrowed themselves.

use notenwart_core::loans::Details;
use notenwart_store::{
    loans::{self, Loan, Which},
    works,
};
use uuid::Uuid;

use crate::{Caller, Here, Refusal, Result, Service, uuid};

impl Service {
    /// What is out, or everything that ever was.
    pub async fn loans(&self, caller: &Caller, work: Option<Uuid>, returned: bool) -> Result<Vec<Loan>> {
        let here = self.as_staff(caller).await?;
        if let Some(work) = work {
            works::find(&self.db, here.id, work).await?.ok_or(Refusal::UnknownWork)?;
        }
        Ok(loans::list(&self.db, here.id, Which { work, returned, ..Which::default() }).await?)
    }

    /// What whoever asks has to bring back.
    pub async fn borrowed(&self, caller: &Caller) -> Result<Vec<Loan>> {
        let here = self.here(caller).await?;
        let borrower = Some(uuid(&here.caller.account.id)?);
        Ok(loans::list(&self.db, here.id, Which { borrower, ..Which::default() }).await?)
    }

    pub async fn lend(&self, caller: &Caller, work: Uuid, details: Details) -> Result<Loan> {
        let here = self.as_staff(caller).await?;
        works::find(&self.db, here.id, work).await?.ok_or(Refusal::UnknownWork)?;
        let details = details.clean()?;
        let name = self.borrower(&here, &details, None).await?;
        let id = loans::insert(&self.db, here.id, work, &details, &name).await?;
        self.loan(&here, id).await
    }

    pub async fn change_loan(&self, caller: &Caller, id: Uuid, details: Details) -> Result<Loan> {
        let here = self.as_staff(caller).await?;
        let before = self.loan(&here, id).await?;
        let details = details.clean()?;
        let name = self.borrower(&here, &details, Some(&before)).await?;
        loans::update(&self.db, id, &details, &name).await?;
        self.loan(&here, id).await
    }

    /// Takes a loan out of the list, as if it had never been.
    pub async fn remove_loan(&self, caller: &Caller, id: Uuid) -> Result<()> {
        let here = self.as_staff(caller).await?;
        self.loan(&here, id).await?;
        loans::remove(&self.db, id).await?;
        Ok(())
    }

    async fn loan(&self, here: &Here, id: Uuid) -> Result<Loan> {
        let which = Which { id: Some(id), returned: true, ..Which::default() };
        Ok(loans::list(&self.db, here.id, which).await?.pop().ok_or(Refusal::UnknownLoan)?)
    }

    /// The name of whoever borrows: someone in the library, or the one who had it already.
    async fn borrower(&self, here: &Here, details: &Details, before: Option<&Loan>) -> Result<String> {
        let Some(account) = details.borrower else { return Ok(details.borrower_name.clone().unwrap_or_default()) };
        if let Some(before) = before.filter(|before| before.borrower == Some(account)) {
            return Ok(before.borrower_name.clone());
        }
        if !self.roles(here).await?.contains_key(&account) {
            return Err(Refusal::Borrower.into());
        }
        Ok(self.names(here).await?.remove(&account).ok_or(Refusal::Borrower)?)
    }
}
