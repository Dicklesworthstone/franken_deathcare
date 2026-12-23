// Local, edition-bound bookmarks of applied inputs. A link never grants file access.
const savedView=(()=>{
  const limit=65536;
  let restored=false;
  function snapshot(code,measure,current,reference,roads,room,timing){
    const r=current.r;
    return {v:3,roads,room,area:r.area,level:r.level,year:r.year,origin:code,measure,
      reach:circleRisk.metric(measure)?circleRisk.radius():null,rule:current.recipe,reference,...(timing?{timing}:{})};
  }
  function present(){
    presentTiming();
  }
  function presentTiming(part){
    if(!ready())return;
    if(!$("growth").checkValidity()||!$("reserve").checkValidity()){
      $("capacity").open=true;
      if($("growth").reportValidity())$("reserve").reportValidity();
      return;
    }
    const timing=timingView.snapshot(part);
    if(timing===undefined)return;
    const current=comparison.capture(),obj=snapshot(focus.p[0],$("measure").value,current,comparison.reference(),
      roadTest.snapshot(),recovery.snapshot(),timing);
    const raw=JSON.stringify(obj),url=new URL(location.href);
    url.hash=new URLSearchParams({edition,view:raw}).toString();
    const fits=raw.length<=limit;
    $("savedEdition").textContent="Edition "+edition+" · "+obj.area+" · "+obj.origin;
    $("savedSummary").textContent=current.text+(obj.roads?
      " · Exclude ways "+obj.roads.ids.join(", ")+" · "+obj.roads.code:
      " · No population road experiment included.");
    if(obj.room)$("savedSummary").textContent+=" · Recovery with "+obj.room.growth+"% growth, "+
      fmt(obj.room.reserve)+" extra per listing, "+(obj.room.focus?"focus "+obj.room.focus:"no focus")+
      (obj.room.roads?", using road exclusions.":", using original roads.");
    if(timing)$("savedSummary").textContent+=" · Arrival "+timing.arrival+" · "+timing.lag+
      " days between stops · waits "+timing.first_wait+" and "+timing.second_wait+" · "+
      timing.intake.days+" intake days from seed "+timing.intake.seed+(timing.roads?" · road test required":" · original roads");
    if(timing?.mix)$("savedSummary").textContent+=" · Shared funeral appointments · "+timing.mix.cremation+
      " and "+timing.mix.cemetery+" · shift "+timing.mix.shift+"/1,000 · cemetery "+timing.mix.remainder+
      "/1,000 remaining. Attach any local allocation report again.";
    $("savedReference").textContent=obj.reference?"Reference · "+$("referenceText").textContent:"";
    $("savedLink").hidden=!fits;
    $("savedLimit").hidden=fits;
    $("savedUrl").value=fits?url.href:"";
    $("savedOpen").href=fits?url.href:"#";
    $("savePanel").showModal();
    if(fits)$("savedUrl").select();
  }
  function validate(ok){
    check(ok,"This saved view is incomplete or incompatible. Open the current atlas to start again.");
  }
  function field(key,value){
    const e=$(key);
    e.value=value;
    validate(e.value===String(value)&&e.checkValidity());
  }
  function applyRecipe(x){
    validate(x&&typeof x==="object"&&!Array.isArray(x));
    for(const key of ["start","end","first","second","budget","priority","cap","entry"])field(key,x[key]);
    field("local",x.local?"local":"any");
    field("drop",x.drop_county??"");
    circleRisk.set(x.drop_at,x.radius_m);
    validate($("dropAt").checkValidity()&&$("dropRadius").checkValidity());
    field("trigger",x.day?x.element+"-"+x.threshold:"none");
    enableShocks();
    field("day",x.day??"2025-01-23");
    field("unknown",x.withhold_unknown?"drop":"keep");
    field("stages",x.stages??"both");
    validate(x.remove===undefined||Array.isArray(x.remove));
    manual=new Set(x.remove);
    if(manual.size){
      const unknown=new Set(manual);
      for(const [rows,key,role] of [[L.homes,L.method.starts,x.start],[L.ends,L.method.ends,x.end]]){
        const bit=1<<key.indexOf(role);
        for(const row of rows)if(row[5]&bit)unknown.delete(row[0]);
      }
      validate(!unknown.size);
    }
    const r=settings();
    validate(r.first>0&&r.second>0&&r.budget>0);
    return comparison.capture(r);
  }
  function init(){
    $("saveView").onclick=present;
    $("savedUrl").onclick=e=>e.target.select();
    $("savedClose").onclick=()=>$("savePanel").close();
    const q=new URLSearchParams(location.hash.slice(1));
    validate(q.getAll("edition").length<=1);
    if(!q.has("view")){validate(!q.size||q.size===1&&q.has("edition"));return {}}
    const raw=q.get("view");
    validate(q.size===2&&q.get("edition")===edition&&raw.length<=limit);
    let obj;
    try{obj=JSON.parse(raw)}catch{validate(false)}
    validate(obj?.v===3&&typeof obj.area==="string"&&typeof obj.origin==="string");
    const county=Object.hasOwn(L.counties,obj.area)?obj.area:"";
    field("state",county?L.counties[county].state:obj.area);
    fillCounties();field("county",county);field("scale",obj.level);field("year",obj.year);
    const k=L.ct[obj.level][obj.origin]||obj.origin.slice(0,5);
    validate(L.points[obj.level].some(p=>p[0]===obj.origin)
      &&[k,L.counties[k].state,"US"].includes(obj.area));
    const roads=roadTest.canonical(obj.roads,obj.level,obj.area);
    const room=recovery.canonical(obj.room,obj.area,roads);
    comparison.set(obj.reference===null?null:applyRecipe(obj.reference));
    const current=applyRecipe(obj.rule);
    field("measure",obj.measure);
    if(circleRisk.metric(obj.measure))field("reachRadius",obj.reach);
    // Reject duplicate keys, coercions, unknown fields, or removals lost in a Set.
    const timing=timingView.canonical(obj.timing,current.r,roads);
    validate(raw===JSON.stringify(snapshot(obj.origin,obj.measure,current,comparison.reference(),roads,room,timing)));
    expand("shock",hasLoss(current.r));
    expand("options",true);
    return {prefer:obj.origin,restoredMeasure:obj.measure,roads,restoredRoom:room,timing};
  }
  function mark(){
    restored=true;
    $("savedStatus").textContent="Saved view · "+edition;
    $("savedStatus").hidden=false;
  }
  function clear(){
    if(!restored)return;
    restored=false;
    $("savedStatus").hidden=true;
    try{history.replaceState(null,"","#edition="+edition)}
    catch{
      $("savedStatus").textContent="View changed. Use Save view to get an updated link.";
      $("savedStatus").hidden=false;
    }
  }
  return {init,mark,clear,present,presentTiming};
})();
