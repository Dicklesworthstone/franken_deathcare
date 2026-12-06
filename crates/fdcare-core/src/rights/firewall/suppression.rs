//! Bounded proof that declared release margins preserve complete protected support.
//!
//! The program interval is always 0..=9. Source-specific suppression conventions
//! must not silently remove zero. `CellKey` remains a conservative shared unknown
//! across the supplied history, while an observed offset belongs to its own
//! vintage. Callers must supply the entire relevant release history and actual
//! member relationships; this module cannot discover omitted auxiliary knowledge.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    CellKey, CountCell, CountRelease, Digest32, FirewallRefusal, G_BACK_SOLVE,
    PROTECTED_COUNT_MAX, PROTECTED_COUNT_MIN, REF_WONDER_SUPPRESSION_VIOLATION, refuse,
};

const MAX_CELLS: usize = 16_384;
const MAX_MARGINS: usize = 4_096;
const MAX_MEMBER_REFERENCES: usize = 65_536;
const MAX_VARIABLES: usize = 128;
const MAX_KEY_FIELD_BYTES: usize = 4_096;
const MAX_KEY_BYTES: usize = 2 * 1024 * 1024;
const NODE_BUDGET: u32 = 200_000;
const WORK_BUDGET: usize = 4_000_000;

const INPUT_LIMIT: &str = "release exceeds the bounded suppression-proof input limits";
const WORK_LIMIT: &str = "suppression proof exceeded its work budget; release not proven safe";
const ARITHMETIC: &str = "suppression proof arithmetic is outside its checked range";

type ProofResult<T> = Result<T, &'static str>;

#[derive(Clone, Copy, Debug)]
struct Domain {
    lo: i128,
    hi: i128,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Constraint {
    variables: Vec<usize>,
    total: i128,
}

struct Model {
    domains: Vec<Domain>,
    constraints: Vec<Constraint>,
    protected: Vec<usize>,
}

struct Budget {
    nodes: u32,
    work: usize,
}

impl Budget {
    const fn standard() -> Self {
        Self { nodes: NODE_BUDGET, work: WORK_BUDGET }
    }

    fn spend(&mut self, amount: usize) -> ProofResult<()> {
        self.work = self.work.checked_sub(amount).ok_or(WORK_LIMIT)?;
        Ok(())
    }

    fn node(&mut self, domains: usize) -> ProofResult<()> {
        self.nodes = self.nodes.checked_sub(1).ok_or(WORK_LIMIT)?;
        self.spend(domains.checked_add(1).ok_or(ARITHMETIC)?)
    }
}

pub(super) fn check(release: &CountRelease) -> Option<FirewallRefusal> {
    prove(release, &mut Budget::standard()).err().map(|detail| {
        refuse(REF_WONDER_SUPPRESSION_VIOLATION, G_BACK_SOLVE, detail)
    })
}

fn account_key(key: &CellKey, bytes: &mut usize) -> ProofResult<()> {
    for field in [&key.geo, &key.period, &key.stratum] {
        if field.is_empty() || field.len() > MAX_KEY_FIELD_BYTES {
            return Err(INPUT_LIMIT);
        }
        *bytes = bytes.checked_add(field.len()).ok_or(INPUT_LIMIT)?;
        if *bytes > MAX_KEY_BYTES {
            return Err(INPUT_LIMIT);
        }
    }
    Ok(())
}

/// Check bounds before cloning domains or building maps/constraint vectors.
fn input_bounds(release: &CountRelease) -> ProofResult<()> {
    if release.cells.len() > MAX_CELLS || release.margins.len() > MAX_MARGINS {
        return Err(INPUT_LIMIT);
    }
    let mut bytes = 0;
    for cell in &release.cells {
        account_key(&cell.key, &mut bytes)?;
    }
    let mut members = 0_usize;
    for margin in &release.margins {
        members = members.checked_add(margin.members.len()).ok_or(INPUT_LIMIT)?;
        if members > MAX_MEMBER_REFERENCES {
            return Err(INPUT_LIMIT);
        }
        for key in &margin.members {
            account_key(key, &mut bytes)?;
        }
    }
    Ok(())
}

fn model(release: &CountRelease) -> ProofResult<Model> {
    input_bounds(release)?;
    let mut cells = BTreeMap::<(Digest32, &CellKey), CountCell>::new();
    let mut protected_keys = BTreeSet::<&CellKey>::new();
    let mut exact_keys = BTreeSet::<&CellKey>::new();
    for cell in &release.cells {
        match cell.count {
            CountCell::Observed(value) => {
                if (PROTECTED_COUNT_MIN..=PROTECTED_COUNT_MAX).contains(&value) {
                    return Err("an exact protected count was included in the release");
                }
                exact_keys.insert(&cell.key);
            }
            CountCell::Suppressed { lo, hi } => {
                if lo != 0 || hi != 9 {
                    return Err("a protected cell does not retain canonical program support [0, 9]");
                }
                protected_keys.insert(&cell.key);
            }
            CountCell::MissingShutdown => {}
        }
        if let Some(previous) = cells.insert((cell.vintage, &cell.key), cell.count)
            && previous != cell.count
        {
            return Err("one cell and vintage carry conflicting released observations");
        }
    }
    if protected_keys.iter().any(|key| exact_keys.contains(key)) {
        return Err("a protected key also has an exact released occurrence in the supplied history");
    }

    // Canonical variable ordering avoids input-order changes to proof search.
    // In particular, a revised exact neighbour is an offset in each own vintage,
    // never a reason to ignore the margin that was actually published.
    let mut unknown_keys = BTreeSet::<&CellKey>::new();
    for margin in &release.margins {
        if (PROTECTED_COUNT_MIN..=PROTECTED_COUNT_MAX).contains(&margin.total) {
            return Err("an exact protected total was included in the release");
        }
        let mut members = BTreeSet::new();
        for key in &margin.members {
            if !members.insert(key) {
                return Err("a released margin repeats a member; weighted relationships are not declared");
            }
            if !matches!(cells.get(&(margin.vintage, key)), Some(CountCell::Observed(_))) {
                unknown_keys.insert(key);
                if unknown_keys.len() > MAX_VARIABLES {
                    return Err(INPUT_LIMIT);
                }
            }
        }
    }
    let largest_total = i128::from(release.margins.iter().map(|margin| margin.total).max().unwrap_or(0));
    let mut index = BTreeMap::new();
    let mut domains = Vec::with_capacity(unknown_keys.len());
    let mut protected = Vec::new();
    for key in unknown_keys {
        let id = domains.len();
        index.insert(key, id);
        let is_protected = protected_keys.contains(key);
        domains.push(Domain { lo: 0, hi: if is_protected { 9 } else { largest_total } });
        if is_protected {
            protected.push(id);
        }
    }
    let mut constraints = Vec::with_capacity(release.margins.len());
    for margin in &release.margins {
        let mut total = i128::from(margin.total);
        let mut variables = Vec::with_capacity(margin.members.len().min(MAX_VARIABLES));
        for key in &margin.members {
            match cells.get(&(margin.vintage, key)) {
                Some(CountCell::Observed(value)) => {
                    total = total.checked_sub(i128::from(*value)).ok_or(ARITHMETIC)?;
                }
                _ => variables.push(*index.get(key).ok_or("margin member has no proof domain")?),
            }
        }
        if variables.is_empty() {
            if total != 0 {
                return Err("released margins disagree with their exact members in that vintage");
            }
        } else {
            variables.sort_unstable();
            constraints.push(Constraint { variables, total });
        }
    }
    constraints.sort_unstable();
    constraints.dedup();
    Ok(Model { domains, constraints, protected })
}

fn prove(release: &CountRelease, budget: &mut Budget) -> ProofResult<()> {
    let model = model(release)?;
    if !feasible(model.domains.clone(), &model.constraints, budget)? {
        return Err("no assignment satisfies all released margins");
    }
    for variable in model.protected {
        for value in 0_i128..=9 {
            let mut domains = model.domains.clone();
            domains[variable] = Domain { lo: value, hi: value };
            if !feasible(domains, &model.constraints, budget)? {
                return Err("released margins narrow a protected cell's program support [0, 9]");
            }
        }
    }
    Ok(())
}

/// Tighten interval bounds with every declared equality, using checked i128
/// sums. Source counts cover the entire u64 domain, including u64::MAX.
fn propagate(domains: &mut [Domain], constraints: &[Constraint], budget: &mut Budget) -> ProofResult<bool> {
    loop {
        let mut changed = false;
        for constraint in constraints {
            budget.spend(constraint.variables.len().checked_mul(2)
                .and_then(|n| n.checked_add(1)).ok_or(ARITHMETIC)?)?;
            let mut sum_lo = 0_i128;
            let mut sum_hi = 0_i128;
            for &variable in &constraint.variables {
                sum_lo = sum_lo.checked_add(domains[variable].lo).ok_or(ARITHMETIC)?;
                sum_hi = sum_hi.checked_add(domains[variable].hi).ok_or(ARITHMETIC)?;
            }
            if sum_lo > constraint.total || sum_hi < constraint.total {
                return Ok(false);
            }
            for &variable in &constraint.variables {
                let old = domains[variable];
                let other_hi = sum_hi.checked_sub(old.hi).ok_or(ARITHMETIC)?;
                let other_lo = sum_lo.checked_sub(old.lo).ok_or(ARITHMETIC)?;
                let lo = old.lo.max(constraint.total.checked_sub(other_hi).ok_or(ARITHMETIC)?);
                let hi = old.hi.min(constraint.total.checked_sub(other_lo).ok_or(ARITHMETIC)?);
                if lo > hi {
                    return Ok(false);
                }
                if lo != old.lo || hi != old.hi {
                    domains[variable] = Domain { lo, hi };
                    changed = true;
                }
            }
        }
        if !changed {
            return Ok(true);
        }
    }
}

/// Depth is at most MAX_VARIABLES: every branch fixes one additional domain.
/// A shared node/term-visit budget covers the complete proof, including the ten
/// feasibility queries for every protected variable, and exhaustion refuses.
fn feasible(mut domains: Vec<Domain>, constraints: &[Constraint], budget: &mut Budget) -> ProofResult<bool> {
    budget.node(domains.len())?;
    if !propagate(&mut domains, constraints, budget)? {
        return Ok(false);
    }
    let mut branch: Option<(i128, usize)> = None;
    for (index, domain) in domains.iter().enumerate() {
        let width = domain.hi.checked_sub(domain.lo).ok_or(ARITHMETIC)?;
        if width > 0 && branch.is_none_or(|best| (width, index) < best) {
            branch = Some((width, index));
        }
    }
    let Some((_, variable)) = branch else { return Ok(true); };
    let mut value = domains[variable].lo;
    loop {
        budget.spend(domains.len())?;
        let mut candidate = domains.clone();
        candidate[variable] = Domain { lo: value, hi: value };
        if feasible(candidate, constraints, budget)? {
            return Ok(true);
        }
        if value == domains[variable].hi {
            break;
        }
        value = value.checked_add(1).ok_or(ARITHMETIC)?;
    }
    Ok(false)
}

#[cfg(test)]
mod tests;
