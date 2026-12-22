// Mixed-service recovery. A shared arc can change the destination type, so it
// supplies an upper bound only. Every displayed schedule keeps the service fixed.
const jointRoom=(()=>{
  const unit=1000000;
  const sum=rows=>rows.reduce((a,b)=>a+b,0);
  function combine(graphs){
    check(graphs.length===2&&sum(graphs.map(v=>v.edges))<=5000000,
      "Over five million links across both services. Narrow the screen or shorten the intake.");
    const groups=[],cohorts=[],first=new Map(),second=new Map(),onward=[];
    let size=0;
    for(const [kind,g] of graphs.entries()){
      const homes=[...g.homes.keys()],ends=[...g.ends.keys()],via=new Map();
      for(const [h,v] of g.homes){
        check(!first.has(h)||first.get(h)===v.amount,"Inconsistent first appointment allowance.");
        first.set(h,v.amount);
        via.set(h,v.targets.map(i=>ends[i]));
        size+=v.targets.length;
      }
      onward.push(via);
      for(const [j,v] of g.ends){
        check(!second.has(j),"Overlapping service inventories.");
        second.set(j,v.amount);
      }
      for(const v of g.groups.values()){
        groups.push([kind,v.n,v.targets.map(i=>homes[i])]);
        cohorts.push(v.sources);
        size+=v.targets.length;
      }
    }
    return {groups,cohorts,first,second,onward,size};
  }
  // Pressure is diluted when a group has many possible dates or listings.
  function split(m){
    const pressure=[new Map(),new Map()],limits=[new Map(),new Map()];
    for(const [i,n,choices] of m.groups){
      const weight=n*Math.max(1,Math.floor(1000/choices.length));
      for(const h of choices){
        pressure[i].set(h,(pressure[i].get(h)??0)+weight);
        limits[i].set(h,(limits[i].get(h)??0)+n);
      }
    }
    for(const [h,room] of m.first){
      const max=m.onward.map((o,i)=>Math.min(limits[i].get(h)??0,
        (o.get(h)??[]).reduce((a,j)=>a+m.second.get(j),0)));
      if(max[0]+max[1]>room){
        const left=BigInt(pressure[0].get(h)??0),total=left+BigInt(pressure[1].get(h)??0);
        const target=Number((BigInt(room)*left+total/2n)/total);
        max[0]=Math.max(room-max[1],Math.min(max[0],target));
        max[1]=room-max[0];
      }
      for(const i of [0,1])if(m.onward[i].has(h))limits[i].set(h,max[i]);
    }
    return limits;
  }
  function flow(m,kind,allowance,witness=false){
    const both=kind===null;
    check(!both||!witness,"A service change cannot be scheduled.");
    const groups=[],via=new Map();
    let edges=m.second.size,demand=0;
    for(const [g,[i,n,homes]] of m.groups.entries())if(both||kind===i){
      groups.push(g);demand+=n;edges+=1+homes.length;
    }
    for(const [i,options] of m.onward.entries())if(both||kind===i){
      for(const [h,js] of options){
        via.set(h,via.has(h)?via.get(h).concat(js):js);
        edges+=js.length;
      }
    }
    const homes=[...via.keys()],ends=[...m.second.keys()];
    const index=keys=>new Map(keys.map((k,i)=>[k,i]));
    const a=index(homes),b=index(ends),inlet=1+groups.length,outlet=inlet+homes.length;
    const last=outlet+homes.length,sink=last+ends.length;
    const graph=recovery.network(sink+1,edges+homes.length);
    for(const [i,g] of groups.entries()){
      const [,n,choices]=m.groups[g];
      graph.add(0,i+1,n);
      for(const h of choices)graph.add(i+1,inlet+a.get(h),demand+1);
    }
    for(const [i,h] of homes.entries()){
      graph.add(inlet+i,outlet+i,allowance.get(h));
      for(const j of via.get(h))graph.add(outlet+i,last+b.get(j),demand+1);
    }
    for(const [i,j] of ends.entries())graph.add(last+i,sink,m.second.get(j));
    const {value,outgoing}=graph.maximum(),paths=[];
    if(witness){
      const routes=homes.map((_,i)=>outgoing(outlet+i,last));
      for(const [i,g] of groups.entries()){
        for(let [k,n] of outgoing(i+1,inlet)){
          while(n){
            const leg=routes[k].at(-1),count=Math.min(n,leg[1]);
            paths.push([g,homes[k],ends[leg[0]],count]);
            n-=count;leg[1]-=count;
            if(!leg[1])routes[k].pop();
          }
        }
      }
      check(routes.every(v=>!v.length)&&sum(paths.map(v=>v[3]))===value,"Unbalanced reservation schedule.");
    }
    return {value,paths};
  }
  function screen(m){
    const alone=[0,1].map(i=>flow(m,i,m.first).value);
    const switching=flow(m,null,m.first).value,upper=Math.min(sum(alone),switching);
    const splitFlow=split(m).map((room,i)=>flow(m,i,room,true));
    const reserved=splitFlow.map(v=>v.value);
    check(sum(reserved)<=upper&&reserved.every((x,i)=>x<=alone[i]),"Invalid shared appointment bounds.");
    return {alone,switching,reserved,upper,paths:splitFlow.flatMap(v=>v.paths)};
  }
  function spend(usage,k,n,capacity){
    const used=(usage.get(k)??0)+n;
    check(used<=capacity,"A proposed assignment exceeds available room.");
    usage.set(k,used);
  }
  function feasible(m,paths){
    check(Array.isArray(paths)&&paths.length<=sum(m.groups.map(v=>v[1])),"Too many proposed journeys.");
    const demand=new Map(),first=new Map(),second=new Map();
    let value=0;
    for(const path of paths){
      check(Array.isArray(path)&&path.length===4&&path.every(Number.isSafeInteger),"Invalid proposed journey.");
      const [g,h,j,count]=path;
      check(g>=0&&g<m.groups.length&&count>0,"Invalid arrival group or quantity.");
      const [kind,n,choices]=m.groups[g];
      check(choices.includes(h)&&m.onward[kind].get(h).includes(j),"Journey outside this group or service.");
      spend(demand,g,count,n);spend(first,h,count,m.first.get(h));spend(second,j,count,m.second.get(j));
      value+=count;
    }
    return value;
  }
  // A cover charges at least one unit across every permitted three-resource
  // path. Check even the paths that the submitted allocation did not use.
  function cover(m,prices){
    check(Array.isArray(prices)&&prices.length===3,"Invalid allocation bound.");
    let total=0n;
    const demand=new Map(m.groups.map((v,i)=>[i,v[1]]));
    const [group,first,second]=[demand,m.first,m.second].map((rooms,i)=>{
      const table=new Map(),entries=prices[i];
      check(Array.isArray(entries)&&entries.length<=rooms.size,"Too many resource weights.");
      for(const pair of entries){
        check(Array.isArray(pair)&&pair.length===2&&pair.every(Number.isSafeInteger),"Invalid resource pair.");
        const [k,n]=pair;
        check(rooms.has(k)&&!table.has(k)&&n>0&&n<=unit,"Invalid resource weight.");
        table.set(k,n);total+=BigInt(n)*BigInt(rooms.get(k));
      }
      return table;
    });
    const cheapest=m.onward.map(options=>{
      const result=new Map();
      for(const [h,ends] of options){
        const last=ends.reduce((v,j)=>Math.min(v,second.get(j)??0),unit);
        result.set(h,(first.get(h)??0)+last);
      }
      return result;
    });
    for(const [g,[kind,,homes]] of m.groups.entries()){
      const needed=unit-(group.get(g)??0);
      check(homes.every(h=>cheapest[kind].get(h)>=needed),"An available journey is missing from the upper bound.");
    }
    const limit=Number(total/BigInt(unit));
    check(Number.isSafeInteger(limit),"Recovery bound exceeds reader precision.");
    return limit;
  }
  function verify(m,proof){
    check(proof&&Object.keys(proof).sort().join(",")==="paths,prices,unit"&&proof.unit===unit,
      "Unknown allocation format.");
    const value=feasible(m,proof.paths),upper=cover(m,proof.prices);
    check(value<=upper,"Proposed assignments exceed the checked bound.");
    return {value,upper};
  }
  return {combine,screen,feasible,verify};
})();
