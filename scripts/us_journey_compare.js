// One reference rule held in memory. Re-evaluate both sets of options on the active centers.
const comparison=(()=>{
  const outcomes={
    neither:"Outside both",reference_only:"Reference only",current_only:"Current only",
    same_pair:"Same selected pair",switched_common:"Switch with a common pair",no_common_pair:"Both covered, no common pair"
  };
  const measures={gained:"Gained vs reference",forgone:"Lost vs reference",switched:"Pair changed",disjoint:"No common pair"};
  let held=null;
  function capture(r=world.r){
    const recipe={start:r.start,end:r.end,first:+$("first").value,second:+$("second").value,budget:+$("budget").value,
      priority:r.total?"total":"nearest",cap:r.cap/1000,entry:r.alt?"no-service":"nearest",local:r.local};
    if(r.drop)recipe.drop_county=r.drop;
    if(r.center)Object.assign(recipe,{drop_at:r.center[0],radius_m:r.radius});
    if(r.weather)Object.assign(recipe,{day:dateAt(r.day),element:r.element,threshold:r.threshold,withhold_unknown:r.strict});
    if(r.weather||r.drop||r.center)recipe.stages=r.stages;
    if(r.removed.size)recipe.remove=[...r.removed];
    const title=id=>$(id).selectedOptions[0].text;
    const fields=[title("start"),title("end"),recipe.first+" + "+recipe.second+" mi","combined "+recipe.budget+" mi",
      title("priority"),title("cap"),title("entry"),title("local")];
    if(r.drop)fields.push("Remove "+place(r.drop));
    if(r.center)fields.push(fmt(r.radius)+" m around "+label(r.center));
    if(r.weather)fields.push(title("trigger")+" to "+recipe.day,title("unknown"));
    if(r.weather||r.drop||r.center)fields.push(title("stages"));
    if(r.removed.size)fields.push(r.removed.size+" individual losses");
    return {r,recipe,text:fields.join(" · ")};
  }
  function set(value){
    held=value;
    const menu=$("measure"),previous=menu.value;
    selectOptions(menu,Object.entries(held?{...baseMeasures,...measures}:baseMeasures));
    if(held||previous in baseMeasures)menu.value=previous;
    $("comparison").hidden=!held;
    $("hold").textContent=held?"Replace reference":"Compare scenarios";
    $("hold").setAttribute("aria-pressed",String(!!held));
    if(held){
      $("referenceText").textContent=held.text;
      $("referenceRecipe").textContent=JSON.stringify(held.recipe);
    }
  }
  function start(current){
    if(!held)return null;
    const r={...held.r,level:current.r.level,area:current.r.area,state:current.r.state,county:current.r.county};
    const homes=inventory(r,"homes",1<<L.method.starts.indexOf(r.start));
    const ends=inventory(r,"ends",1<<L.method.ends.indexOf(r.end));
    const t=transfers(r,homes,ends),s=current.t;
    // Two ordered subsequences of the same transfer matrix. Intersect by edge index.
    const shared=new Int32Array(L.homes.length).fill(-1);
    for(let h=0;h<shared.length;h++){
      if(homes.off[h]||current.homes.off[h])continue;
      let a=t.offset[h],b=s.offset[h];
      while(a<t.offset[h+1]&&b<s.offset[h+1]){
        const x=t.valid[a],y=s.valid[b];
        if(x<y){a++;continue}
        if(y<x){b++;continue}
        const j=second.id[x];
        if(!ends.off[j]&&!current.ends.off[j]){shared[h]=x;break}
        a++;b++;
      }
    }
    return {r,homes,ends,t,shared,counts:Object.fromEntries(Object.keys(outcomes).map(k=>[k,0]))};
  }
  function intersection(ref,current,old,row){
    const left=new Map();
    for(let k=first.ptr[old.idx];k<first.ptr[old.idx+1]&&first.m[k]<=ref.r.first;k++){
      const h=first.id[k],v=ref.shared[h];
      if(v>=0&&includesHome(ref,h,row.state)&&first.m[k]+second.m[v]<=ref.r.budget)left.set(h,first.m[k]);
    }
    for(let k=first.ptr[row.idx];k<first.ptr[row.idx+1]&&first.m[k]<=current.r.first;k++){
      const h=first.id[k],v=ref.shared[h];
      if(left.has(h)&&includesHome(current,h,row.state)&&first.m[k]+second.m[v]<=current.r.budget){
        return [[h,left.get(h),second.id[v],second.m[v]],[h,first.m[k],second.id[v],second.m[v]]];
      }
    }
    return null;
  }
  function classify(ref,w,row){
    const old=assess(ref,row.i,row.state,null),p=old.after,q=row.after;
    let outcome,common=null;
    if(p&&q){
      if(same(p,q)){outcome="same_pair";common=[p,q]}
      else{
        common=intersection(ref,w,old,row);
        outcome=common?"switched_common":"no_common_pair";
      }
    }else outcome=p?"reference_only":q?"current_only":"neither";
    ref.counts[outcome]+=row.p[1];
    row.paired={p,outcome,common};
  }
  function display(w){
    if(!held)return;
    const c=w.paired,a=w.stats.a;
    check(Object.values(c).reduce((a,b)=>a+b,0)===a.residents&&c.reference_only===a.forgone&&
      c.current_only===a.gained&&c.current_only+c.same_pair+c.switched_common+c.no_common_pair===a.after,
      "Reference totals differ");
    $("currentText").textContent=capture().text;
    const tally=$("pairTotals");tally.replaceChildren();
    for(const [key,label] of Object.entries(outcomes)){
      const cell=one("div");
      cell.append(one("strong",fmt(c[key])),one("div",label,"sub"));tally.append(cell);
    }
    $("pairBalance").textContent=fmt(a.after-a.gained+a.forgone)+" residents in range in the reference · "+
      fmt(a.after)+" now · "+(a.gained>=a.forgone?"+":"")+fmt(a.gained-a.forgone)+" net";
  }
  function explain(row){
    const box=$("pairStory");box.replaceChildren();
    if(!row.paired)return;
    const {p,outcome,common}=row.paired;
    box.append(one("strong",outcomes[outcome]));
    function route(title,q){
      const line=one("p",title+" · ","sub");
      if(q)line.append(record(L.homes[q[0]])," → ",record(L.ends[q[2]])," · "+miles(total(q)));
      else line.append("No surviving pair");
      box.append(line);
    }
    route("Reference",p);route("Current",row.after);
    if(outcome==="switched_common"){
      route("Works in both",common[1]);
      if(common[0][1]!==common[1][1])box.append(one("p","This pair totals "+miles(total(common[0]))+" in the reference.","sub"));
    }
  }
  return {measures,set,start,classify,display,explain,capture,reference:()=>held?.recipe??null};
})();
