"""Pair two complete journey rules on the very same Census centers and listing IDs."""
from collections import Counter, defaultdict
from dataclasses import dataclass

import us_journey_model as model
from us_journey_model import HOME, END, require, site

OUTCOMES = ("neither", "reference_only", "current_only", "same_pair", "switched_common", "no_common_pair")
METRICS = ("residents", "centers", "reference", "current", "both", "shorter", "longer", "same_length",
           "changed_first", "changed_second", "reference_resident_metres", "current_resident_metres")
METHOD = dict(schema=1, reference="Default rule with explicit overrides. Both rules use the same scope and scale.",
              reach="Post-disruption journeys in each rule, before capacity limits.",
              common="At least one identical pair of listing IDs qualifies under both rules. "
                     "Distance may change with center entry. Different listings can describe the same site.",
              distance="Distance comparisons and resident-metres refer only to centers covered in both views.")


def reference_rule(current, text):
    """Use an allowlisted JSON object. Never silently carry an old scope or override an unknown key."""
    require(isinstance(text, str) and len(text) <= 65536, "invalid reference rule")
    fields = site.decode(text)
    allowed = model.Rule.__dataclass_fields__.keys()-{"area", "level", "year"}
    require(isinstance(fields, dict) and fields.keys() <= allowed, "unknown or fixed reference field")
    if "remove" in fields:
        require(isinstance(fields["remove"], list), "removals must be an array")
        fields["remove"] = tuple(fields["remove"])
    return model.Rule(area=current.area, level=current.level, year=current.year, **fields)


@dataclass
class Side:
    study: model.Study
    rule: model.Rule
    selected: dict
    removed: dict
    options: dict
    live: dict
    airline: dict
    first: int
    budget: int

    @classmethod
    def create(cls, study, rule):
        selected, removed, _ = model._scenario(study, rule)
        first, _, budget = rule.limits
        return cls(study, rule, selected, removed, *model._transfers(study, rule, selected, removed), first, budget)

    def evaluate(self, i, state):
        entries = list(model._entries(self.study, self.rule, self.selected, i, state, self.first))
        row, _ = model._evaluate(entries, self.options, self.live, self.removed[HOME],
                                 self.airline, self.budget, self.rule.priority)
        return entries, row.after


def _common_ends(a, b):
    """For a shared first listing, only its shortest shared transfer is needed for feasibility."""
    common = {}
    for h in a.live.keys() & b.live.keys():
        if h in a.removed[HOME] or h in b.removed[HOME]:
            continue
        possible = {j for j, _ in b.options[h] if j not in b.removed[END]}
        for j, m in a.options[h]:
            if j in possible and j not in a.removed[END]:
                common[h] = (j, m)
                break
    return common


def _intersection(common, left, right, first_budget, second_budget):
    """Both approaches may change. Keep the two first-leg costs distinct even for the same pair."""
    candidates = dict(right)
    for h, d in left:
        if h not in candidates or h not in common:
            continue
        j, m = common[h]
        if d+m <= first_budget and candidates[h]+m <= second_budget:
            return (h, d, j, m), (h, candidates[h], j, m)
    return None


def _empty():
    return Counter(dict.fromkeys((*OUTCOMES, *METRICS), 0))


def _balance(acc):
    require(acc["residents"] == sum(acc[k] for k in OUTCOMES)
            and acc["reference"] == acc["reference_only"]+acc["both"]
            and acc["current"] == acc["current_only"]+acc["both"]
            and acc["both"] == acc["same_pair"]+acc["switched_common"]+acc["no_common_pair"]
            and acc["both"] == acc["shorter"]+acc["longer"]+acc["same_length"]
            and max(acc["changed_first"], acc["changed_second"]) <= acc["both"]-acc["same_pair"]
            <= acc["changed_first"]+acc["changed_second"], "unbalanced paired comparison")


def compare(reference, before, study, current, origin=None):
    """Evaluate a pair of rules on one measurement edition without aggregating away switches."""
    require(before.area == current.area and before.level == current.level
            and reference.first is study.first and reference.second is study.second
            and reference.homes == study.homes and reference.ends == study.ends
            and reference.points == study.points and reference.bridge == study.bridge
            and reference.offset == study.offset and reference.links == study.links
            and reference.alternates == study.alternates, "comparison requires identical evidence and origins")
    a, b = Side.create(reference, before), Side.create(study, current)
    common = _common_ends(a, b)
    counties, totals, samples, detail = defaultdict(_empty), _empty(), {}, None
    for i, county, state in study.scope(current):
        code, n = study.points[i][:2]
        acc = counties[county]
        acc["centers"] += 1
        acc["residents"] += n
        left, p = a.evaluate(i, state)
        right, q = b.evaluate(i, state)
        witness = None
        if p:
            acc["reference"] += n
        if q:
            acc["current"] += n
        if p and q:
            acc["both"] += n
            acc["changed_first"] += n*(p[0] != q[0])
            acc["changed_second"] += n*(p[2] != q[2])
            u, v = p[1]+p[3], q[1]+q[3]
            acc["reference_resident_metres"] += n*u
            acc["current_resident_metres"] += n*v
            acc["shorter" if v < u else "longer" if v > u else "same_length"] += n
            if p[::2] == q[::2]:
                key, witness = "same_pair", (p, q)
            else:
                witness = _intersection(common, left, right, a.budget, b.budget)
                key = "switched_common" if witness else "no_common_pair"
        else:
            key = "reference_only" if p else "current_only" if q else "neither"
        acc[key] += n
        if key not in samples or n > samples[key]["residents"]:
            samples[key] = dict(code=code, county=county, residents=n)
        if origin == code:
            detail = dict(code=code, residents=n, county=county, outcome=key,
                          reference=model._path(study, p), current=model._path(study, q),
                          common=[model._path(study, x) for x in witness] if witness else None)
    require(counties and (origin is None or detail is not None), "unknown center or outside scope")
    for acc in counties.values():
        _balance(acc)
        totals.update(acc)
    _balance(totals)
    return dict(reference=vars(before), settings=vars(current), comparison=METHOD, totals=dict(totals),
                counties=dict(counties), examples=samples, origin=detail)
