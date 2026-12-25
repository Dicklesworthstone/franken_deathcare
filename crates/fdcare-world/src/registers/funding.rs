//! Provenance for observed Sim principal. The register can verify a source
//! and its terms. The governing funding kernel computes the statutory amount.

use super::{
    DcInstant, Digest32, PositiveMoney, ProjectedTrust, RegisterCellKind, RegisterRefusal,
    TrustEvent, TrustKindTag, TrustPostingKind, WorldRegisterProjection, enc_instant, enc_money,
    encode_trust_event,
};

impl TrustEvent {
    /// Encode an observed, pre-existing Sim care balance as the account's
    /// first posting. The canonical establishment, balance and observation
    /// instant travel together through the existing deposit wire format.
    /// This conveys no trustee authority or statutory computation.
    pub fn opening_care_principal(
        &self,
        amount: PositiveMoney,
        at: DcInstant,
    ) -> Result<Self, RegisterRefusal> {
        let Self::EstablishTrust {
            trust,
            kind,
            edition,
            currency,
            at: established,
            ..
        } = self
        else {
            return Err(RegisterRefusal::InvalidInput {
                cell: RegisterCellKind::Trust,
                detail: "an opening balance requires an establishment".to_owned(),
            });
        };
        if *kind != TrustKindTag::PerpetualCare || at < *established || amount.unit() != currency {
            return Err(RegisterRefusal::TrustDepositShort {
                trust: *trust,
                detail: "opening principal disagrees with care account terms".to_owned(),
            });
        }
        let mut bytes = b"FDCARE-SIM-CARE-OPENING-V1\0".to_vec();
        encode_trust_event(self, &mut bytes);
        enc_money(amount.as_money(), &mut bytes);
        enc_instant(at, &mut bytes);
        Ok(Self::RecordDeposit {
            trust: *trust,
            source_contract: None,
            source_right: None,
            amount,
            edition: edition.clone(),
            computed_digest: Digest32::blake3(&bytes),
            at,
        })
    }
}

impl ProjectedTrust {
    fn opening(&self, amount: PositiveMoney, at: DcInstant) -> Result<TrustEvent, RegisterRefusal> {
        TrustEvent::EstablishTrust {
            trust: self.trust,
            kind: self.kind,
            site: self.site,
            edition: self.edition.clone(),
            trustee_role: self.trustee_role.clone(),
            currency: self.currency.clone(),
            at: self.established_at,
        }
        .opening_care_principal(amount, at)
    }
}

impl WorldRegisterProjection {
    pub(super) fn record_deposit(
        &mut self,
        event: &TrustEvent,
    ) -> Result<&'static str, RegisterRefusal> {
        use TrustKindTag::{
            PerpetualCare, PreConstruction, PreneedCemeteryMerchServices, PreneedFuneral,
        };
        let TrustEvent::RecordDeposit {
            trust,
            source_contract,
            source_right,
            amount,
            edition,
            computed_digest,
            at,
        } = event
        else {
            return Err(RegisterRefusal::InvalidInput {
                cell: RegisterCellKind::Trust,
                detail: "expected a principal deposit".to_owned(),
            });
        };
        let refuse = |detail: &str| RegisterRefusal::TrustDepositShort {
            trust: *trust,
            detail: detail.to_owned(),
        };
        let account = self
            .trusts
            .get_mut(trust)
            .ok_or_else(|| refuse("unknown deposit account"))?;
        if *at < account.established_at
            || amount.unit() != &account.currency
            || edition != &account.edition
            || computed_digest.as_bytes() == &[0; 32]
        {
            return Err(refuse(
                "invalid deposit instant, currency, edition or evidence",
            ));
        }

        // Both refs, when supplied, have to describe one sale. A right
        // carrying a contract can never evade its terms by omitting the id.
        let right = if let Some(id) = source_right {
            let r = self
                .rights
                .get(id)
                .ok_or_else(|| refuse("unknown deposit right"))?;
            if !r.effective_at(*at) || r.space.site() != account.site {
                return Err(refuse("right is ineffective or belongs to another site"));
            }
            if source_contract.is_some() && r.contract != *source_contract {
                return Err(refuse("deposit right does not cite this contract"));
            }
            Some(r)
        } else {
            None
        };
        let project = match (account.kind, source_contract, right) {
            (PreneedFuneral, Some(_), None)
            | (PreneedCemeteryMerchServices, Some(_), _)
            | (PerpetualCare, _, Some(_)) => None,
            (PerpetualCare, None, None) => {
                if account.has_postings || account.opening(amount.clone(), *at)? != *event {
                    return Err(refuse("expected a single evidenced opening care balance"));
                }
                None
            }
            (PreConstruction, _, Some(r)) => {
                let project = self
                    .spaces
                    .get(&r.space)
                    .ok_or_else(|| refuse("unknown development for deposit right"))?
                    .project_id;
                if account
                    .construction_project
                    .is_some_and(|bound| bound != project)
                {
                    return Err(refuse("construction deposit crosses projects"));
                }
                Some(project)
            }
            _ => return Err(refuse("deposit source incompatible with account kind")),
        };
        let contract = source_contract.or_else(|| right.and_then(|r| r.contract));
        if let Some(id) = contract {
            let c = self
                .contracts
                .get(&id)
                .ok_or_else(|| refuse("unknown deposit contract"))?;
            if c.executed_at > *at
                || (c.status.terminal() && c.status_at <= *at)
                || &c.edition != edition
                || c.contract_total.unit() != amount.unit()
                || amount.mantissa() > c.contract_total.mantissa()
                || right.is_some_and(|r| r.holder != c.purchaser || r.issued_at < c.executed_at)
            {
                return Err(refuse(
                    "deposit disagrees with effective contract, purchaser or terms",
                ));
            }
        }

        account.principal_minor = account
            .principal_minor
            .checked_add(amount.mantissa())
            .ok_or_else(|| refuse("trust principal overflow"))?;
        account.post(*at, TrustPostingKind::Principal, amount.mantissa());
        account.has_postings = true;
        account.construction_project = project;
        if let Some(id) = contract {
            account
                .latest_contract_deposit
                .entry(id)
                .and_modify(|last| *last = (*last).max(*at))
                .or_insert(*at);
        }
        if let Some(id) = source_right {
            account
                .latest_right_deposit
                .entry(*id)
                .and_modify(|last| *last = (*last).max(*at))
                .or_insert(*at);
        }
        Ok("trust_deposit_recorded")
    }
}
