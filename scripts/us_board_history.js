"use strict";

const $ = id => document.getElementById(id);
const number = n => n == null ? "Unknown" : n.toLocaleString("en-US");
const norm = s => (s || "").normalize("NFKC").toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ").trim();
const labels = {
  past_expiration: "Past listed expiration", conditional: "Conditions or probation",
  no_license_number: "No credential number", incomplete_dates: "Missing dates",
  future_date: "Date after capture", date_order_conflict: "Dates out of order",
  not_active_marker: "No active marker", status_date_conflict: "Status and date conflict",
  repeated_term: "Multiple rows for one term", multiple_versions: "Multiple versions",
  conflicting_versions: "Conflicting versions", multiple_names: "Multiple business names",
  address_review: "Shared street and city", label_review: "Shared label and city",
  trade_name: "Trade name on file", name_changed: "Different names across captures",
  later_term: "Later term dates", expiration_moved_earlier: "Earlier expiration",
  changed_fields: "Changed fields", prior_only: "Earlier capture only", current_only: "Later capture only",
  expanded_scope: "Class added to query", date_screen_changed: "Date screen changed",
  full_exemption: "Full exemption category", partial_exemption: "Partial exemption category",
  ownership_marker: "Ownership change reported", crematory_marker: "Crematory marker",
  mausoleum_marker: "Community mausoleum marker", takeover_reference: "Takeover reference",
  no_listed_location: "No location listed", multiple_locations: "Multiple listed locations",
  other_corporation_status: "Other corporation status", missing_name: "No name reported",
  no_inspection_date: "No last date", date_with_zero_window: "Date with zero recent count",
  count_without_date: "Count with no date", program_count_difference: "Program totals differ",
  agency_date_difference: "Agency dates differ", animal_term: "Possible animal service",
  action_reported: "Action listed", distinct_action_fields: "Different action entries",
  action_end_reported: "Action end date listed", undated_action: "No action start date",
  action_marker_conflict: "Action marker conflict", missing_action_label: "Action label missing",
  action_date_conflict: "Action dates out of order", future_action: "Action starts after capture",
  prior_discipline_marker: "Prior discipline marker", error_marker: "Filing marked in error",
  term_ranges_apart: "Separate date ranges", term_ranges_overlap: "Overlapping date ranges",
  term_ranges_touch: "One date in common", term_ranges_unknown: "Unresolved date comparison",
  missing_specialty: "Specialty not reported", different_specialties: "Different specialty lists"
};

function add(parent, tag, text, cls) {
  const el = document.createElement(tag);
  if (text != null) el.textContent = text;
  if (cls) el.className = cls;
  parent.append(el);
  return el;
}

function button(parent, text, click, cls) {
  const el = add(parent, "button", text, cls);
  el.addEventListener("click", click);
  return el;
}

function putOption(parent, label, value) {
  const option = add(parent, "option", label);
  option.value = value;
}

function fields(parent, entries) {
  const list = add(parent, "dl");
  for (const [label, value] of entries) {
    add(list, "dt", label);
    add(list, "dd", value === "" || value == null ? "Not reported" : value);
  }
}

function disclosure(parent, label, obj) {
  const d = add(parent, "details");
  add(d, "summary", label);
  add(d, "pre", JSON.stringify(obj, null, 2));
}

function block(parent, title, cls = "box") {
  const el = add(parent, "section", null, cls);
  add(el, "h3", title);
  return el;
}

function tags(parent, flags) {
  if (!flags.length) return;
  const list = add(parent, "div", null, "chips");
  for (const f of flags) {
    const warn = /conflict|expiration|future|conditional|missing|incomplete|no_license|animal|prior_only/.test(f);
    add(list, "span", labels[f] || f, warn ? "tag" : "tag neutral");
  }
}

function metric(value, caption) {
  const el = add($("metrics"), "div", null, "metric");
  add(el, "span", number(value), "number");
  add(el, "span", caption, "small");
}

function showAnnotations(parent, state, refs) {
  const contexts = refs.filter(p => p.context);
  if (!contexts.length) return;
  if (state === "CT") {
    for (const {context: c} of contexts) {
      fields(parent, [["Status reason", c.status_reason], ["Record refreshed", c.refreshed]]);
    }
    return;
  }
  if (state === "IL") {
    const markers = [...new Set(contexts.map(p => p.context.ever_disciplined).filter(Boolean))];
    const dates = [...new Set(contexts.map(p => p.context.modified).filter(Boolean))];
    fields(parent, [["Ever disciplined", markers.join(", ")], ["Last modified", dates.join(", ")]]);
  }
  const actions = contexts.filter(({context: c}) => c.action || c.start || c.end);
  if (!actions.length) return;
  actions.sort((a, b) => (b.context.start || "").localeCompare(a.context.start || ""));
  add(parent, "h3", "Published action rows · " + number(actions.length));
  add(parent, "p", "Rows can describe the same case. A filing does not determine the outcome. " +
    "An absent end date leaves the duration unknown.", "small");
  for (const {context: c, offset, position} of actions) {
    const line = add(parent, "div", null, "action");
    add(line, "strong", c.action || "No action label");
    add(line, "div", (c.start || "Start unknown") + " · " + (c.end ? "End " + c.end : "End not reported"));
    add(line, "small", "Offset " + offset + ", row " + position);
    tags(line, c.flags);
  }
}

function showCredential(parent, e, period) {
  const box = block(parent, period + " · " + e.as_of);
  add(box, "div", e.license_class + " / " + (e.code ?? "Unnumbered filing"), "term-id");
  for (const v of e.versions) {
    const term = add(box, "div", null, "term");
    add(term, "strong", v.name);
    if (v.dba) add(term, "div", "DBA · " + v.dba);
    const info = [["Published status", v.status]];
    if (e.state === "CT") {
      info.push(["Active field", v.active_marker ? "1" : "0"], ["Credential ID", v.credential_id],
        ["Reported street", v.address]);
    }
    info.push(["City", v.city]);
    if (e.state === "IL") info.push(["County", v.county]);
    info.push(e.state === "CO" ? ["Mail ZIP", v.mail_zip] : ["ZIP", v.zip],
      ["First issue", v.issued], e.state === "CO" ? ["Last renewal", v.renewed] : ["Effective", v.effective],
      ["Expiration", v.expires]);
    fields(term, info);
    tags(term, v.flags);
    if (e.state === "CO") {
      const seen = new Set();
      for (const p of v.rows) {
        const key = JSON.stringify(p.specialties);
        if (seen.has(key)) continue;
        seen.add(key);
        if (p.specialties?.length) {
          add(term, "h3", "Published specialties", "scope-labels");
          const list = add(term, "ul", null, "scope-labels");
          for (const label of p.specialties) add(list, "li", label);
        } else {
          add(term, "p", e.specialty_queried ? "Specialty field not reported." : "Earlier query omitted specialties.", "small");
        }
      }
    }
    showAnnotations(term, e.state, v.rows);
    add(term, "p", number(v.rows.length) + (v.rows.length === 1 ? " source row" : " source rows") +
      " · " + v.rows.map(p => "offset " + p.offset + ", row " + p.position).join(" / "), "small");
  }
}

function showCorporation(parent, e) {
  const c = e.company;
  const box = block(parent, "Corporation · source row " + number(e.row));
  fields(box, [["Status", c.status], ["County", c.county], ["Active since", e.started],
    ["Abandoned or merged", e.ended], ["Takeover CEMID", c.takenoverbycemetery],
    ["Crematory marker", c.crematory], ["Community mausoleum", c.communitymausoleum]]);
  add(box, "p", "The state reports these markers at corporation level. An empty date leaves the event unknown.", "small");
  const sites = block(parent, "Listed locations · " + number(e.locations.length));
  if (!e.locations.length) add(sites, "p", "No matching location row in the companion file.");
  for (const {row, location: loc} of e.locations) {
    const place = add(sites, "div", null, "term");
    add(place, "strong", loc.cemeteryname || "Name absent");
    add(place, "div", [loc.citytownname, loc.villagename].filter(Boolean).join(" · ") || "Municipality absent");
    add(place, "small", "Location row " + number(row) + " · SWIS " + (loc.swis || "unknown"));
  }
}

function showEnvironmental(parent, e, proof) {
  const v = e.inspection;
  const window = block(parent, "Inspection or compliance evaluation");
  fields(window, [["Last recorded", v.last], ["Federal", v.federal], ["State agency", v.state_agency],
    ["Window count", v.total], ["Air evaluations", v.air], ["Water inspections", v.water],
    ["Waste inspections", v.waste]]);
  add(window, "p", "Counts cover " + proof.window + ". Last dates may predate this interval.", "small");
  add(window, "p", proof.limitation, "small");
  const selection = block(parent, "Why this facility appeared");
  fields(selection, [["Registry ID", e.registry], ["Exporter row", number(e.row)],
    ["Reported address", [e.address, e.city, e.state, e.zip].filter(Boolean).join(", ")],
    ["NAICS", e.selected.naics.join(", ")], ["SIC", e.selected.sic.join(", ")],
    ["Name matches", e.selected.words.join(", ")]]);
  if (e.animal_term) add(selection, "p", "The name may concern animal services. Inspect the source before use.");
}

function showStates(states, national, browse) {
  $("controls").textContent = "County Business Patterns · 50 states and DC reconcile to " +
    number(national["812210"].employers) + " funeral service employer establishments and " +
    number(national["812220"].employers) + " cemetery and crematory employer establishments.";
  for (const s of states) {
    const tr = add($("stateRows"), "tr");
    tr.dataset.state = s.state;
    function cell(label, value) {
      const td = add(tr, "td", value);
      td.dataset.label = label;
      return td;
    }
    cell("Priority", s.rank || "—");
    const jump = button(cell("State"), s.state, () => browse(s.state, ""));
    jump.setAttribute("aria-label", "Inspect " + s.state + " records");
    for (const key of ["812210", "812220"]) {
      const b = s.cbp[key];
      cell(key, number(b.employers)).title = "CBP state file row " + number(b.row);
    }
    const counts = cell("Evidence", s.observations ? "Numbered by class" : "Roster —");
    for (const [kind, item] of Object.entries(s.observations || {})) {
      add(counts, "small", kind + " · " + (item == null ? "None returned" : number(item.numbered) +
        (item.unnumbered ? " + " + number(item.unnumbered) + " unnumbered" : "")));
    }
    if (s.corporations != null) add(counts, "small", number(s.corporations) + " public cemetery corporations");
    const env = s.environmental;
    add(counts, "small", "EPA · " + number(env.candidates) + " candidates, " + number(env.dated) + " dated");
    const notes = cell("Access", s.note);
    for (const lane of s.lanes) {
      add(notes, "small", lane.id + " · " + lane.name + " · " + lane.access + " · " + lane.policy);
    }
  }
}

function showSources(proof, il, summary) {
  const target = $("sources");
  add(target, "p", "Each board query selects businesses in the issuing state and keeps all published statuses and dates. " +
    "The observation day uses local time. A past expiration is strictly before that day. Missing values stay unknown.");
  add(target, "p", "Numbers are scoped to the issuer and class. Identical projected rows share a version. " +
    "Different versions remain visible. Label or address matches are leads for review only. " +
    "Action entries have their own dates, independent of the credential term. A record can have several entries for one case.");
  if (il) {
    add(target, "p", "This register distinguishes cemetery authorities and two exemption categories. " +
      "An exemption row cannot establish a service license. Only the exact ACTIVE status supplies the active marker.");
  } else {
    add(target, "p", "Connecticut supplies the active field. Colorado Active and Active - With Conditions supply active markers. " +
      "The generic FES class supplies no service mix. The later query also includes FH and CM, so added records can be historical.");
    add(target, "p", "Earlier and later records are compared by class and number. Unnumbered Connecticut filings use the state’s credential ID. " +
      "The comparison uses credential fields shared by both captures. Action rows and status reasons are shown when collected. " +
      "A later term requires both dates to advance.");
  }
  const pairs = block(target, "Do the reported terms coincide?");
  add(pairs, "p", (il ? "Illinois links identical normalized business or trade names in the same city."
    : "Connecticut links matching street and city fields. Colorado links matching business labels in the same city.") +
    " Each pair counts once. The dates come from the effective date or last renewal through expiration. " +
    "A filing without a number, a missing endpoint, multiple versions, dates out of order or a filing marked in error leaves the comparison unresolved.");
  add(pairs, "p", "Ranges can share several dates, share just one date or be entirely separate. " +
    "A match cannot establish that businesses shared premises at the same time or that a name changed.");
  for (const [state, counts] of Object.entries(summary.term_pairs)) {
    add(pairs, "h3", state + " · " + number(Object.values(counts).reduce((n, x) => n + x, 0)) + " pairs");
    fields(pairs, ["apart", "overlap", "touch", "unknown"].map(k => [labels["term_ranges_" + k], number(counts[k] || 0)]));
  }
  add(target, "p", "Published action entries · " + number(summary.action_rows) + " rows on " +
    number(summary.flags.action_reported || 0) + " credentials. " + number(summary.actions_with_start) +
    " rows include a start date and " + number(summary.actions_with_end) + " include an end date. " +
    "These credential exports supply no board inspection dates. Action rows and EPA environmental evaluations answer different questions.");
  for (const [period, src] of [["Current", proof.current], ["Earlier", proof.previous]]) {
    if (!src) continue;
    for (const [state, s] of Object.entries(src.sources)) {
      const box = block(target, state + " · " + period + " · " + s.as_of);
      const rev = s.requests[0];
      add(box, "p", "Source " + s.source + " · " + rev.view + " · Data updated " +
        new Date(rev.updated * 1000).toISOString().slice(0, 10) + " UTC");
      const filter = new URL(s.requests[1].url).searchParams.get("$where");
      add(box, "code", filter);
      const counts = Object.entries(s.counts).map(([name, [n, codes]]) => [
        name, number(n) + " rows, " + number(codes) + " distinct raw codes, " + number(s.numbered[name] || 0) +
        " numbered, " + number(s.unnumbered[name] || 0) + " unnumbered"
      ]);
      const total = Object.values(s.counts).reduce((n, pair) => n + pair[0], 0);
      const pages = s.page_rows || Array.from({length: Math.ceil(total / 500)}, (_, i) => Math.min(500, total - 500 * i));
      fields(box, [...counts, ["Page sizes", pages.join(" + ")]]);
      if (s.no_business_rows.length) add(box, "p", "No business rows returned for " + s.no_business_rows.join(", ") + ".");
      if (s.status_counts) disclosure(box, "Independent counts by class and status", s.status_counts);
      if (s.detail_counts) disclosure(box, "Independent counts by class and " +
        (state === "CT" ? "status reason" : "action"), s.detail_counts);
      if (s.specialty_counts) disclosure(box, "Independent counts by class and exact specialty list", s.specialty_counts);
      disclosure(box, "Capture pin, queries, timestamps and response hashes", {sha256: src.sha256, requests: s.requests});
    }
  }
  if (!il) {
    const ny = block(target, "New York · Public cemetery corporations");
    const corp = proof.corporations;
    add(ny, "p", number(corp.corporations) + " corporations · " + number(corp.locations) + " location rows for " +
      number(corp.listed_corporations) + " distinct corporation IDs. Both responses were below the requested 10,000-row limit.");
    add(ny, "p", "Source 3.01 · New York Department of State. A takeover link retains the state's two separate identifiers. " +
      "The register does not cover all cemetery types or supply a funeral roster.");
    disclosure(ny, "New York queries and dates", corp);
    const env = proof.environmental;
    const epa = block(target, "EPA ECHO · " + env.published.slice(0, 10));
    add(epa, "p", number(env.linked_in_scope) + " candidates in the 50 states and DC from " + number(env.rows) +
      " registry rows. Excluded here · " + number(env.outside_scope) + " territory records and " + number(env.unlinked) +
      " unresolved records. Selection uses industry codes or name terms, including possible animal services.");
    add(epa, "p", env.limitation);
    disclosure(epa, "Exporter, selection and field dictionary", env);
    const census = block(target, "US Census Bureau · County Business Patterns 2023");
    add(census, "p", "National and state files use all legal forms for each industry. Each state cell keeps its source row.");
    disclosure(census, "Census archive metadata", proof.census);
  }
  disclosure(target, "Source catalog and exclusions", {registry: proof.registry_sha256, excluded: proof.excluded_sha256});
}

function hasServices(r, selected) {
  return !selected.length || (r.source === "3.09" && !r.flags.includes("prior_only") &&
    r.specialty_sets.some(labels => selected.every(label => labels.includes(label))));
}

function servicePicker(records, summary, inspect) {
  const rows = records.filter(r => r.source === "3.09" && !r.flags.includes("prior_only"));
  const controls = [];
  $("serviceIntro").textContent = number(rows.length - summary.missing) + " of " + number(rows.length) +
    " Colorado credential numbers have a specialty list. " + number(summary.missing) +
    " have no specialty reported. An empty selection includes all numbers in the later capture.";
  for (const name of Object.keys(summary.labels)) {
    const row = add($("serviceRows"), "tr");
    const label = add(add(row, "td"), "label");
    const check = add(label, "input");
    check.type = "checkbox";
    check.value = name;
    add(label, "span", name);
    check.addEventListener("change", update);
    const cells = ["Numbers", "FES", "FH", "CM", "Past expiration", "Conditional"].map(key => {
      const td = add(row, "td");
      td.dataset.label = key;
      return td;
    });
    controls.push({row, check, name, cells});
  }
  function chosen() {
    return controls.filter(c => c.check.checked).map(c => c.name);
  }
  function flagged(group, key) {
    return group.filter(r => r.flags.includes(key)).length;
  }
  function update() {
    const selected = chosen();
    for (const [id, labels] of [["servicePair", pair], ["serviceFour", four]]) {
      $(id).setAttribute("aria-pressed", String(labels.length === selected.length && labels.every(s => selected.includes(s))));
    }
    const matches = rows.filter(r => hasServices(r, selected));
    for (const c of controls) {
      const withLabel = matches.filter(r => hasServices(r, [...selected, c.name]));
      const values = [withLabel.length,
        ...["FES", "FH", "CM"].map(k => withLabel.filter(r => r.license_class === k).length),
        flagged(withLabel, "past_expiration"), flagged(withLabel, "conditional")];
      c.row.classList.toggle("selected", c.check.checked);
      c.cells.forEach((td, i) => { td.textContent = number(values[i]); });
    }
    $("serviceCount").textContent = number(matches.length) + " matching numbers · " +
      number(flagged(matches, "past_expiration")) + " past expiration · " +
      number(flagged(matches, "status_date_conflict")) + " with conflicting active markers · " +
      number(flagged(matches, "conditional")) + " conditional";
    $("openServices").disabled = !matches.length;
  }
  function preset(labels) {
    controls.forEach(c => { c.check.checked = labels.includes(c.name); });
    update();
  }
  const pair = ["Primary Lic Transporting", "Primary Lic Refrigerating"];
  const four = [...pair, "Primary Lic Embalming", "Primary Lic Cremating"];
  $("servicePair").addEventListener("click", () => preset(pair));
  $("serviceFour").addEventListener("click", () => preset(four));
  $("clearServices").addEventListener("click", () => preset([]));
  $("openServices").addEventListener("click", () => inspect(chosen()));
  update();
  return preset;
}

function searchKeys(r) {
  const keys = [r.name, r.code, r.id, ...r.aliases];
  const e = r.evidence;
  if (r.source === "6.01") keys.push(e.city, e.zip, e.address);
  else if (r.source === "3.01") {
    keys.push(e.company.county);
    for (const {location: loc} of e.locations) keys.push(loc.citytownname, loc.villagename);
  } else {
    for (const obs of [e, r.previous]) {
      if (!obs) continue;
      for (const v of obs.versions) {
        keys.push(v.city, v.county, v.address, v.mail_zip, v.zip, v.credential_id, ...v.rows.map(p => p.source_id));
      }
    }
  }
  return keys.filter(Boolean).map(norm);
}

function start(data) {
  const {records, rights, summary, provenance, states, national} = data;
  const il = rights.lane === "L-ODBL";
  const index = new Map(records.map(r => [r.id, r]));
  if (data.schema !== "business-evidence/1" || !records.length || index.size !== summary.records ||
      index.size !== records.length || states.length !== (il ? 0 : 51) || !provenance.current) {
    throw new Error("Invalid source index");
  }
  $("lane").textContent = "Owner only · Offline · " + rights.lane;
  $("terms").textContent = [rights.attribution, rights.publisher, rights.terms, rights.license, rights.obligations]
    .filter(Boolean).join(" · ");
  $("statesTab").hidden = il;
  $("servicesTab").hidden = il;
  if (il) {
    $("lane").textContent += " · Illinois IDFPR · ODbL 1.0";
    $("title").textContent = "Illinois cemetery register";
    document.title = $("title").textContent + " · FrankenDeathcare";
    $("intro").textContent = "Read the state’s business credentials and exemption categories separately. " +
      "Listed status alone cannot establish authority to operate.";
    metric(summary.categories["Cemetery authority"] || 0, "Authority numbers");
    metric(summary.flags.full_exemption || 0, "Full exemption numbers");
    metric(summary.flags.partial_exemption || 0, "Partial exemption numbers");
    metric(summary.flags.past_expiration || 0, "Past listed expiration");
  } else {
    $("intro").textContent = "Trace Connecticut and Colorado business credentials, New York cemetery corporations " +
      "and EPA activity back to their sources. Each record keeps its own date and scope.";
    metric(summary.numbered, "Numbered CT and CO credentials");
    metric(summary.sources["3.01"], "NY public cemetery corporations");
    metric(summary.environmental.dated, "EPA candidates with a last date");
    metric(states.filter(s => s.missing_funeral_roster).length, "Jurisdictions missing a funeral roster");
  }
  const statesById = new Map(states.map(s => [s.state, s]));
  const keys = records.map(searchKeys);
  const exampleFlags = il
    ? ["full_exemption", "partial_exemption", "conditional", "distinct_action_fields", "trade_name", "ownership_marker", "term_ranges_apart"]
    : ["status_date_conflict", "address_review", "term_ranges_apart", "expanded_scope", "distinct_action_fields", "takeover_reference",
       "multiple_locations", "date_with_zero_window"];
  const jurisdictions = il ? ["IL"] : [...statesById.keys()].sort();
  for (const state of jurisdictions) putOption($("state"), state, state);
  if (il) {
    $("state").value = "IL";
    $("state").disabled = true;
  }
  for (const name of Object.keys(summary.categories).sort()) putOption($("category"), name, name);
  for (const f of Object.keys(summary.flags).sort((a, b) => (labels[a] || a).localeCompare(labels[b] || b))) {
    putOption($("flag"), (labels[f] || f) + " · " + number(summary.flags[f]), f);
  }
  const size = 7;
  let matches = [], page = 0, activeServices = null;

  function view(name) {
    for (const id of ["browse", "states", "services", "sources"]) {
      $(id).hidden = id !== name;
      $(id + "Tab").setAttribute("aria-pressed", String(id === name));
    }
  }

  function focus(el) {
    el.focus({preventScroll: true});
    el.scrollIntoView({block: "start"});
  }

  function show(r, move) {
    const detail = $("detail");
    detail.replaceChildren();
    for (const item of $("list").children) item.setAttribute("aria-pressed", String(item.dataset.id === r.id));
    detail.dataset.id = r.id;
    add(detail, "p", [r.state, r.category, "Source " + r.source].join(" · "), "kicker");
    add(detail, "h2", r.name);
    add(detail, "p", r.scope + " · Observed " + r.as_of, "scope");
    tags(detail, r.flags);
    if (r.source === "3.01") {
      showCorporation(detail, r.evidence);
    } else if (r.source === "6.01") {
      showEnvironmental(detail, r.evidence, provenance.environmental);
    } else {
      const note = block(detail, r.change, "notice");
      const text = r.flags.includes("expanded_scope") ? "This class was absent from the earlier query. Its first appearance here says nothing about when a business opened."
        : r.flags.includes("prior_only") ? "The later capture did not return this key. Its disappearance does not establish closure."
        : r.flags.includes("status_date_conflict") ? "The board’s active marker accompanies a past expiration. Both fields are retained for review."
        : il ? "An exemption category, a status and a credential term describe different aspects of the filing."
        : "The screen compares the published term to the local capture day. Authority to operate is unverified.";
      add(note, "p", text);
      showCredential(detail, r.evidence, r.flags.includes("prior_only") ? "Earlier" : "Current capture");
      if (r.previous) showCredential(detail, r.previous, "Earlier capture");
    }
    if (r.related.length) {
      const links = block(detail, "Review related records");
      add(links, "p", r.source === "3.01" ? "The state references a separate corporation." :
        "Compare published terms only. A link cannot establish simultaneous operation, a name change or succession.", "small");
      for (const rel of r.related) {
        const other = index.get(rel.id);
        const link = button(links, other.name, () => show(other, true), "link");
        link.dataset.id = other.id;
        add(link, "small", rel.reason + " · " + other.category + " · " + (other.code || other.id));
        if (rel.dates) {
          const range = bounds => bounds ? bounds.join(" to ") : "Unresolved";
          add(link, "div", labels["term_ranges_" + rel.dates.relation], "comparison");
          add(link, "small", "Selected · " + range(rel.dates.selected));
          add(link, "small", "Related · " + range(rel.dates.related));
        }
      }
    }
    disclosure(detail, "Source fields and row references", r);
    const back = button(detail, "Back to results", () => focus($("results")));
    back.id = "back";
    if (move) focus(detail);
  }

  function display() {
    $("list").replaceChildren();
    $("detail").replaceChildren();
    delete $("detail").dataset.id;
    const start = page * size;
    const slice = matches.slice(start, start + size);
    for (const r of slice) {
      const item = button($("list"), "", () => show(r, true), "item");
      item.dataset.id = r.id;
      add(item, "span", r.state + " · " + r.category, "label");
      add(item, "strong", r.name);
      const status = r.source === "6.01" ? r.evidence.inspection.last || "No last date" : r.statuses.join(" / ");
      add(item, "small", (r.code || "Unnumbered") + " · " + status);
    }
    $("prev").disabled = page === 0;
    $("next").disabled = start + size >= matches.length;
    $("page").textContent = slice.length ? number(start + 1) + "–" + number(start + slice.length) : "0";
    const state = statesById.get($("state").value);
    $("count").textContent = number(matches.length) + (matches.length === 1 ? " record" : " records") +
      (state ? " · " + state.note : " · Different sources can describe the same place.");
    if (slice.length) show(slice[0], false);
    else {
      add($("detail"), "h2", "No matching records");
      add($("detail"), "p", "Try a different class or number. Missing evidence cannot establish absence.", "scope");
    }
  }

  function filter() {
    const text = $("query").value.trim(), term = norm(text);
    const state = $("state").value, category = $("category").value, flag = $("flag").value;
    if (state !== "CO") activeServices = null;
    $("activeServices").hidden = activeServices === null;
    $("activeServices").textContent = activeServices?.length ? "Colorado · " + activeServices.join(" + ") :
      "All Colorado business credentials in the later capture";
    matches = records.filter((r, i) => (!state || r.state === state) && (!category || r.category === category)
      && (!flag || r.flags.includes(flag))
      && (activeServices === null || (r.source === "3.09" && !r.flags.includes("prior_only") && hasServices(r, activeServices)))
      && (!text || (term && keys[i].some(s => s.includes(term)))));
    page = 0;
    for (const btn of $("examples").querySelectorAll("button")) {
      btn.setAttribute("aria-pressed", String(btn.dataset.flag === flag));
    }
    display();
  }

  function browse(state, flag, selected = null) {
    activeServices = selected;
    $("state").value = il ? "IL" : state;
    $("query").value = $("category").value = "";
    $("flag").value = flag;
    view("browse");
    filter();
  }

  for (const name of ["browse", "states", "services", "sources"]) {
    $(name + "Tab").addEventListener("click", () => view(name));
  }
  for (const f of exampleFlags) {
    if (summary.flags[f]) button($("examples"), labels[f], () => browse("", f)).dataset.flag = f;
  }
  $("query").addEventListener("input", filter);
  for (const id of ["state", "category", "flag"]) $(id).addEventListener("change", filter);
  $("prev").addEventListener("click", () => { page -= 1; display(); focus($("results")); });
  $("next").addEventListener("click", () => { page += 1; display(); focus($("results")); });
  const preset = il ? null : servicePicker(records, summary.colorado, selected => {
    browse("CO", "", selected);
    focus($("activeServices"));
  });
  $("reset").addEventListener("click", () => { preset?.([]); browse("", ""); });
  if (!il) showStates(states, national, state => { browse(state, ""); focus($("results")); });
  showSources(provenance, il, summary);
  filter();
  $("app").hidden = false;
}

try {
  start(JSON.parse($("data").textContent));
} catch (error) {
  $("app").hidden = true;
  $("problem").hidden = false;
  $("problem").textContent = "This reader could not load. Verify the pinned index and rebuild from the original sources.";
  throw error;
}
