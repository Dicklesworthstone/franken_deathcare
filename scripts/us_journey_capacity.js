// Embedded in journeys.html at build time. National intact load is always reserved first.
const recovery=(()=>{
  function network(n,edges){
    // Paired residual arcs, a level graph and iterative blocking paths. No recursive stack.
    const adj=new Int32Array(n).fill(-1),to=new Int32Array(2*edges),next=new Int32Array(2*edges);
    const cap=new Int32Array(2*edges),node=new Int32Array(n),path=new Int32Array(n);
    const level=new Int32Array(n),cursor=new Int32Array(n);
    let used=0;
    function add(a,b,m){
      check(Number.isInteger(m)&&m>=0&&m<2**31&&used<to.length,"Capacity outside graph bounds");
      to[used]=b;cap[used]=m;next[used]=adj[a];adj[a]=used++;
      to[used]=a;next[used]=adj[b];adj[b]=used++;
      return used-2;
    }
    const sink=n-1;
    function breadth(){
      level.fill(-1);level[0]=0;node[0]=0;
      let count=1;
      for(let i=0;i<count;i++){
        const u=node[i];
        for(let e=adj[u];e>=0;e=next[e]){
          const v=to[e];
          if(cap[e]&&level[v]<0){level[v]=level[u]+1;node[count++]=v}
        }
      }
      return level[sink]>=0;
    }
    function maximum(){
      let value=0;
      while(breadth()){
        cursor.set(adj);
        let depth=0;
        while(depth>=0){
          const u=node[depth];
          if(u===sink){
            let amount=Infinity;
            for(let i=0;i<depth;i++)amount=Math.min(amount,cap[path[i]]);
            for(let i=0;i<depth;i++){const e=path[i];cap[e]-=amount;cap[e^1]+=amount}
            value+=amount;depth=0;
            continue;
          }
          let e=cursor[u];
          while(e>=0&&(!cap[e]||level[to[e]]!==level[u]+1))e=next[e];
          cursor[u]=e;
          if(e>=0){path[depth]=e;node[++depth]=to[e]}
          else{level[u]=-1;depth--}
        }
      }
      const balance=new Float64Array(n);
      let cut=0;
      for(let e=0;e<used;e+=2){
        const u=to[e+1],v=to[e],sent=cap[e+1];
        balance[u]+=sent;balance[v]-=sent;
        if(level[u]>=0&&level[v]<0)cut+=sent+cap[e];
      }
      check(cut===value&&balance[0]===value&&balance[sink]===-value&&
        balance.subarray(1,sink).every(x=>x===0),"Two-stage allocation does not balance");
      function outgoing(u,offset){
        const rows=[];
        for(let e=adj[u];e>=0;e=next[e]){
          if(!(e&1)&&cap[e^1])rows.push([to[e]-offset,cap[e^1]]);
        }
        return rows;
      }
      return {value,reached:i=>level[i]>=0,sent:e=>cap[e^1],outgoing};
    }
    return {add,maximum};
  }
  function sites(n){
    return {intact:new Int32Array(n),fixed:new Int32Array(n),index:new Int32Array(n).fill(-1),used:[]};
  }
  function local(s,k){
    if(s.index[k]<0){s.index[k]=s.used.length;s.used.push(k)}
    return s.index[k];
  }
  function regions(w){
    const node=$("allocationRegion"),prior=node.value;
    if(node.dataset.area===w.r.area)return;
    const states=w.r.area==="US"?Object.values(L.states).sort().map(k=>[k,k]):[];
    const areas=w.r.county?[]:countyNames.filter(([k])=>w.stats.counties.has(k));
    selectOptions(node,[["","No focus"],...states,...areas]);
    node.dataset.area=w.r.area;
    node.disabled=!states.length&&!areas.length;
    if(prior&&[...states,...areas].some(([k])=>k===prior))node.value=prior;
  }
  function snapshot(){
    const growth=$("growth").valueAsNumber,reserve=$("reserve").valueAsNumber;
    const focus=$("allocationRegion").value,roads=$("allocationRoads").value==="closed";
    if(!$("capacity").open&&!$("capacityResults").textContent&&growth===25&&reserve===0&&!focus&&!roads)return null;
    return {growth,reserve,focus,roads};
  }
  function canonical(data,area,exclusions){
    if(data===null)return null;
    const {growth,reserve,focus,roads}=data??{};
    check(Number.isInteger(growth)&&growth>=0&&growth<=500&&Number.isInteger(reserve)&&reserve>=0&&reserve<=331449281
      &&typeof roads==="boolean"&&(!roads||exclusions)&&typeof focus==="string"&&(!focus
        ||area==="US"&&Object.values(L.states).includes(focus)
        ||Object.hasOwn(L.counties,focus)&&(area==="US"||L.counties[focus].state===area)),
      "Invalid recovery settings in the saved view.");
    return {growth,reserve,focus,roads};
  }
  function restore(room){
    $("capacity").open=true;
    $("growth").value=room.growth;$("reserve").value=room.reserve;
    $("allocationRegion").value=room.focus;
    check($("allocationRegion").value===room.focus,"Unknown focus in this area.");
    $("allocationRoads").value=room.roads?"closed":"open";
    $("allocationChoice").hidden=!room.roads;note();
  }
  async function prepare(w,region,road=null){
    const {r,t}=w,groups=new Map(),homes=sites(L.homes.length),ends=sites(L.ends.length),points=L.points[r.level];
    let links=0,demand=0,priority=0,displaced=0,loss=0;
    const revised=new Map();
    if(road)for(const [h,row] of road.patch.outgoing){
      revised.set(h,new Set(row.map(([j])=>j).filter(j=>!w.ends.off[j])));
    }
    for(let i=0;i<points.length;i++){
      if(i&&i%40000===0)await pause();
      const p=points[i],inside=w.stats.byCode.get(p[0]);
      const row=inside||assess(w,i,L.states[p[0].slice(0,2)],null);
      if(!row.main)continue;
      const h=row.main[0],j=row.main[2],n=p[1];
      homes.intact[h]+=n;ends.intact[j]+=n;
      const firstLeg=road?.patch.incoming.get(row.idx);
      // A different pair may now be preferred. Keep the incumbent in place
      // if the very same two listings are still within the limits.
      if(row.effect==="unchanged"&&(!firstLeg||firstLeg.some(([id])=>id===h))
        &&(!revised.has(h)||revised.get(h).has(j))){
        homes.fixed[h]+=n;ends.fixed[j]+=n;continue;
      }
      if(!inside)continue;
      displaced+=n;
      const available=[];
      for(const [q] of firstLeg||roadImpact.entries(w,row)){
        const transfer=revised.has(q)?revised.get(q).size>0:t.live[q]>=0;
        if(transfer&&!w.homes.off[q])available.push(local(homes,q));
      }
      if(!available.length){loss+=n;continue}
      available.sort((a,b)=>a-b);
      const key=available.join(",");
      if(!groups.has(key)){links+=available.length;groups.set(key,{choices:available,n:0,focus:0})}
      groups.get(key).n+=n;
      if(row.county===region||row.state===region){groups.get(key).focus+=n;priority+=n}
      demand+=n;
    }
    const onward=[];
    for(const h of homes.used){
      const allowed=[];
      if(revised.has(h)){
        for(const j of revised.get(h))allowed.push(local(ends,j));
      }else for(let k=t.offset[h];k<t.offset[h+1];k++){
        const j=second.id[t.valid[k]];
        if(!w.ends.off[j])allowed.push(local(ends,j));
      }
      check(allowed.length,"Empty transfer neighborhood");
      onward.push(allowed);links+=allowed.length;
    }
    check(demand+loss===displaced&&(road?loss===road.totals.intact-road.totals.combined:
      demand===w.stats.a.rerouted&&loss===w.stats.a.lost),"Inconsistent displaced population");
    return {groups,homes,ends,links,demand,onward,priority,displaced,loss};
  }
  function solve(p,pct,reserve,relax,subset="all",proof=null){
    const {groups,homes,ends,links,demand,onward}=p;
    if(!demand)return 0;
    const firstIn=groups.size+1,firstOut=firstIn+homes.used.length;
    const last=firstOut+homes.used.length,sink=last+ends.used.length;
    const flow=network(sink+1,links+groups.size+homes.used.length+ends.used.length);
    function room(s,k){
      const initial=s.intact[k];
      return Math.min(demand,initial-s.fixed[k]+Math.floor(initial*pct/100)+reserve);
    }
    let i=0;
    for(const {n,choices,focus} of groups.values()){
      flow.add(0,++i,subset==="focus"?focus:subset==="others"?n-focus:n);
      for(const h of choices)flow.add(i,firstIn+h,demand+1);
    }
    homes.used.forEach((h,i)=>{
      flow.add(firstIn+i,firstOut+i,relax==="homes"?demand:room(homes,h));
      for(const j of onward[i])flow.add(firstOut+i,last+j,demand+1);
    });
    ends.used.forEach((j,i)=>flow.add(last+i,sink,relax==="ends"?demand:room(ends,j)));
    const {value,reached}=flow.maximum();
    if(proof){
      let residents=0,firstRoom=0,endRoom=0;
      i=0;
      for(const {n} of groups.values())if(!reached(++i))residents+=n;
      homes.used.forEach((h,k)=>{if(reached(firstIn+k)&&!reached(firstOut+k))firstRoom+=room(homes,h)});
      ends.used.forEach((j,k)=>{if(reached(last+k))endRoom+=room(ends,j)});
      check(residents+firstRoom+endRoom===value,"The cut does not explain the optimum");
      Object.assign(proof,{residents,firstRoom,endRoom});
    }
    return value;
  }
  async function threshold(p,reserve,known){
    let lo=-1,hi=501;
    for(const [pct,value] of known){
      if(value===p.demand)hi=Math.min(hi,pct);
      else lo=Math.max(lo,pct);
    }
    check(lo<hi,"Recovery curve is not monotone");
    while(hi-lo>1){
      await pause();
      const mid=(lo+hi)>>>1,amount=solve(p,mid,reserve,null);
      known.set(mid,amount);
      if(amount===p.demand)hi=mid;else lo=mid;
    }
    check((hi>500||known.get(hi)===p.demand)&&(lo<0||known.get(lo)<p.demand),"Recovery threshold differs");
    const text=hi<=500?
      hi+"% is the smallest whole increase that fits everyone with an alternative.":
      "Even 500% growth cannot fit everyone with an alternative.";
    return {pct:hi<=500?String(hi):"none",text:text+(lo>=0?
      " At "+lo+"%, "+fmt(p.demand-known.get(lo))+" still cannot fit.":"")+" Extra allowance per listing stays at "+fmt(reserve)+"."};
  }
  function note(){
    const ids=roadTest.report()?.patch.exclusions.map(v=>v.way);
    const closed=$("allocationRoads").value==="closed";
    $("allocationNote").textContent=!ids?(closed?"Run Test roads to restore the saved exclusions before testing recovery.":""):closed?
      "Excluding ways "+ids.join(", ")+". A longer journey between the same stops still reserves room if both legs fit.":
      "Using original roads. Choose Use road test to include the current exclusions.";
  }
  function none(box,lost){
    box.textContent=lost?fmt(lost)+" lose every geographic alternative. Extra room alone cannot restore these journeys.":
      "Every original pair still fits. No reassignment is needed, even if another pair is now preferred.";
    const finding=one("p","0% additional growth is needed for the zero displaced residents who still have a route.");
    finding.id="roomThreshold";finding.dataset.pct="0";box.append(finding);
    box.dataset.recovered="0";
  }
  async function explore(){
    if(!ready())return;
    const r=world.r,a=world.stats.a,box=$("capacityResults");
    clearAllocation();
    if(r.first+r.second>r.budget){
      box.textContent="Raise the combined limit to at least the sum of the two leg limits. A tighter budget couples each center to specific transfers.";
      return;
    }
    const closed=$("allocationRoads").value==="closed",road=closed?roadTest.report():null;
    if(closed&&!road){
      box.textContent="Choose roads.fdc and run Test roads before testing recovery with exclusions.";
      return;
    }
    if(!road&&!a.rerouted){
      if(a.lost||hasLoss(r))none(box,a.lost);
      else box.textContent="Use Disruptions or remove a listing to test competition for surviving pairs.";
      return;
    }
    const growth=$("growth").valueAsNumber,reserve=$("reserve").valueAsNumber;
    if(!$("growth").reportValidity()||!$("reserve").reportValidity())return;
    busy=true;$("app").inert=true;
    box.setAttribute("aria-busy","true");
    try{
      box.textContent="Reserving intact US assignments…";await pause();
      const region=$("allocationRegion").value,p=await prepare(world,region,road),proof={};
      if(!p.demand){none(box,p.loss);return}
      const name=region.length===5?place(region):region;
      const steps=[...new Set([0,10,25,50,100,growth])].sort((a,b)=>a-b);
      const headers=["Growth","First cap only","End cap only","Both caps"];
      if(region)headers.push("Focus range");
      const grid=table(headers),known=new Map();
      let previous=0,selected=0,gap=0,range="";
      for(const pct of steps){
        box.textContent="Checking both stages at "+pct+"% growth…";await pause();
        const firstOnly=solve(p,pct,reserve,"ends"),lastOnly=solve(p,pct,reserve,"homes");
        const both=solve(p,pct,reserve,null,"all",pct===growth?proof:null);
        check(both>=previous&&both<=Math.min(firstOnly,lastOnly)&&Math.max(firstOnly,lastOnly)<=p.demand,
          "Inconsistent capacity results");
        previous=both;known.set(pct,both);
        const cells=[pct+"%",fmt(firstOnly),fmt(lastOnly),fmt(both)];
        if(region){
          const lo=both-solve(p,pct,reserve,null,"others"),hi=solve(p,pct,reserve,null,"focus");
          check(lo>=0&&lo<=hi&&hi<=Math.min(both,p.priority),"Focus range does not balance");
          cells.push(fmt(lo)+"–"+fmt(hi));
          if(pct===growth)range=cells.at(-1);
        }
        insert(grid.body,cells);
        if(pct===growth){
          selected=both;gap=Math.min(firstOnly,lastOnly)-both;
          grid.body.lastChild.style.background="#e0efe5";
        }
      }
      box.textContent="Checking the first percentage with room at both stops…";
      const limit=await threshold(p,reserve,known);
      const tableWrap=one("div",null,"table");tableWrap.append(grid.table);
      box.replaceChildren(one("p",fmt(selected)+" of "+fmt(p.demand)+" recover at "+growth+"% growth.","callout"),tableWrap,
        one("p",fmt(p.displaced)+" must find another pair. "+fmt(p.loss)+" lose all geographic alternatives. Both caps prevent another "+fmt(p.demand-selected)+
          " from recovering, including "+fmt(gap)+" missed by checking the tighter of the two single-stage results.","sub"));
      if(region){
        box.append(one("p",name+" · "+fmt(p.priority)+" displaced residents have a geographic alternative. "+
          range+" of them can recover across allocations reaching the same overall maximum. The interval shows how much the allocation matters."));
      }
      const finding=one("p",limit.text);finding.id="roomThreshold";finding.dataset.pct=limit.pct;box.append(finding);
      const why=one("details");
      why.append(one("summary","Why is this the maximum?"),
        one("p","The model found a feasible allocation. One minimum cut gives the same upper bound. Every qualifying journey "+
          "uses at least one resource in this cut. The limits add up to "+fmt(proof.residents)+" at origins, "+
          fmt(proof.firstRoom)+" at funeral listings and "+fmt(proof.endRoom)+" at second stops, for "+fmt(selected)+" in total.","sub"),
        one("p","Only displaced residents with a surviving pair enter this calculation. The allowance adds the growth percentage rounded down to whole resident equivalents, plus the extra amount. A listing with zero original load needs an extra allowance to take any residents.","sub"));
      box.append(why);
      box.dataset.recovered=String(selected);
    }catch(e){
      box.textContent="Capacity check failed. Use the verified command line for this scenario.";console.error(e);
    }finally{busy=false;$("app").inert=false;box.setAttribute("aria-busy","false")}
  }
  return {explore,regions,note,snapshot,canonical,restore,network};
})();
