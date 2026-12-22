// Integral daily recovery for overlapping synthetic cohorts. All site IDs and dates
// are local to this edition. Each dated service can be consumed at most once.
const dailyRoom=(()=>{
  const width=4294967296,edgeLimit=5000000;
  const rankStep=154;
  check((64*rankStep)%365===1,"Invalid daily slot cycle.");
  function mix(value){
    let x=value>>>0;
    x=Math.imul(x^(x>>>16),0x7feb352d);
    x=Math.imul(x^(x>>>15),0x846ca68b);
    return (x^(x>>>16))>>>0;
  }
  const day=x=>Math.floor(mix(x)*365/width);
  // A large county's product can cross 2^53 before the shift.
  const offset=(x,n)=>Number(BigInt(x)*BigInt(n)>>32n);
  const key=(k,d)=>k*365+d;
  const counts=()=>({arrivals:0,covered:0,displaced:0});
  const sum=v=>v.reduce((a,b)=>a+b,0);
  const add=(m,k,n)=>m.set(k,(m.get(k)??0)+n);
  const room=(book,intake,stage,id)=>{
    const k=Math.floor(id/365),d=id%365;
    const extra=Math.floor(book.annual[stage][k]*intake.growth/100);
    const phase=day(k^(stage==="homes"?0xba71a5:0x5eed27));
    // Visit the same dates as the advancing 64-day sequence without expanding each calendar.
    const rank=((d-phase+365)*rankStep)%365;
    return (book.released[stage].get(id)??0)+intake.reserve+Math.floor(extra/365)+(rank<extra%365);
  };
  async function book(c,intake,tick,partition=null){
    const {w,plan,start}=c,r=w.r,points=L.points[r.level],ct=L.ct[r.level];
    const county=code=>ct[code]||code.slice(0,5);
    const regions=new Map();
    for(const [code,n] of points)add(regions,county(code),n);
    const volumes=new Map();
    check(regions.size===Object.keys(L.deaths).length,"Annual county denominator mismatch.");
    for(const [k,pop] of regions){
      const annual=L.deaths[k]?.[r.year-2021],base=mix(mix(+k)^intake.seed);
      check(pop>0&&Number.isInteger(annual)&&annual>=0&&annual<2**31,"Invalid annual county volume.");
      const state=L.states[k.slice(0,2)],inside=r.area==="US"||r.area===state||r.area===k;
      const stream=partition?.county(k,state,inside,annual,base);
      volumes.set(k,{pop,annual,base,remainder:offset(mix(base^0x68bc21eb),pop),assigned:0,inside,stream});
    }
    const annual={homes:new Int32Array(L.homes.length),ends:new Int32Array(L.ends.length)};
    const released={homes:new Map(),ends:new Map()},displaced=[];
    const days=Array.from({length:intake.days},(_,i)=>({day:dateAt(start+i),pool:counts(),area:counts()}));
    const totals={annual_us:0,annual_covered_us:0,annual_area:0,annual_covered_area:0,pool:counts(),area:counts()};
    for(let i=0;i<points.length;i++){
      if(!(i%50000))await tick("Reserving intact work · "+fmt(i)+" of "+fmt(points.length)+" US centers");
      const [code,n]=points[i],v=volumes.get(county(code)),mass=n*v.annual+v.remainder;
      check(Number.isSafeInteger(mass),"Population weight exceeds the precision of this reader.");
      const begin=v.assigned,inside=v.inside;
      v.assigned+=Math.floor(mass/v.pop);v.remainder=mass%v.pop;
      if(v.assigned===begin)continue;
      const arrivals=new Map(),pool=inside||intake.national;
      let units=0;
      for(let a=begin;a<v.assigned;a++){
        const group=v.stream?.[a],match=!partition||partition.kind===group;
        if(match)units++;
        if(!pool)continue;
        const d=day(v.base+a);
        if(d<start||d>=start+intake.days)continue;
        if(partition?.kind===0)partition.arrive(county(code),inside,group,d-start);
        if(match)add(arrivals,d,1);
      }
      if(!units)continue;
      const row=w.stats.byCode.get(code)??assess(w,i,L.states[code.slice(0,2)],null);
      totals.annual_us+=units;
      if(inside)totals.annual_area+=units;
      if(row.main){
        annual.homes[row.main[0]]+=units;
        annual.ends[row.main[2]]+=units;
        totals.annual_covered_us+=units;
        if(inside)totals.annual_covered_area+=units;
      }
      if(!arrivals.size)continue;
      const incoming=c.incoming.get(row.idx);
      let entries;
      for(const [d,num] of arrivals){
        const cohort=days[d-start];
        function update(k){
          cohort.pool[k]+=num;
          if(inside)cohort.area[k]+=num;
        }
        update("arrivals");
        if(!row.main)continue;
        update("covered");
        const [h,,j]=row.main,e=d+plan.lag,outgoing=c.outgoing.get(h);
        if(c.appointment("homes",h,d)&&c.appointment("ends",j,e)&&
          !(c.active(d)&&incoming&&!incoming.some(([k])=>k===h))&&
          !(c.active(e)&&outgoing&&!outgoing.some(([k])=>k===j)))continue;
        update("displaced");
        add(released.homes,key(h,d),num);add(released.ends,key(j,e),num);
        entries??=roadImpact.entries(w,row);
        displaced.push({d,num,inside,entries,incoming});
      }
    }
    for(const v of volumes.values())check(v.assigned===v.annual,"Annual assignment differs from county volume.");
    for(const cohort of days)for(const k of Object.keys(cohort.pool)){
      check(cohort.area[k]<=cohort.pool[k],"Unbalanced arrival pool.");
      for(const q of ["pool","area"])totals[q][k]+=cohort[q][k];
    }
    for(const stage of ["homes","ends"]){
      check(sum(annual[stage])===totals.annual_covered_us&&sum([...released[stage].values()])===totals.pool.displaced,
        "Released appointments do not balance.");
    }
    check(sum(displaced.map(v=>v.num))===totals.pool.displaced,"The disrupted cohort differs from its bookings.");
    return {totals,annual,released,days,displaced};
  }
  async function build(c,bookings,intake,one,two,tick){
    const {plan,w}=c,homes=new Map(),ends=new Map(),groups=new Map(),tested=new Map();
    const cohorts=bookings.days.map(row=>({day:row.day,pool:0,area:0}));
    const options=new Map();
    let edges=0,demand=0,areaDemand=0;
    function count(n){
      edges+=n;
      check(edges<=edgeLimit,"More than five million links. Narrow the screen or shorten the intake.");
    }
    function choices(h,d,id){
      if(tested.has(id))return tested.get(id);
      if(!c.appointment("homes",h,d)||w.t.offset[h]===w.t.offset[h+1])return false;
      const amount=room(bookings,intake,"homes",id),targets=[];
      let possible=false;
      if(!options.has(h))options.set(h,roadImpact.transfersAt(w,h));
      for(let e=d+plan.lag;e<=d+plan.lag+two;e++){
        const rows=c.active(e)&&c.outgoing.has(h)?c.outgoing.get(h):options.get(h);
        for(const [j] of rows){
          if(!c.appointment("ends",j,e))continue;
          possible=true;
          if(!amount){tested.set(id,true);return true}
          const target=key(j,e);
          if(!ends.has(target)){
            const slots=room(bookings,intake,"ends",target);
            if(!slots)continue;
            count(1);
            ends.set(target,{index:ends.size,amount:slots});
          }
          count(1);targets.push(ends.get(target).index);
        }
      }
      if(targets.length){
        count(1);
        homes.set(id,{index:homes.size,amount,targets});
      }
      tested.set(id,possible);
      return possible;
    }
    let i=0;
    for(const {d:t,num,inside,entries,incoming} of bookings.displaced){
      if(!(i++%4000))await tick("Checking room · "+fmt(i)+" of "+fmt(bookings.displaced.length)+" displaced cohorts");
      const viable=[];
      let possible=false;
      for(let d=t;d<=t+one;d++){
        const rows=c.active(d)&&incoming?incoming:entries;
        for(const [h] of rows){
          const id=key(h,d);
          if(!choices(h,d,id))continue;
          possible=true;
          if(homes.has(id))viable.push(id);
        }
      }
      if(possible){
        cohorts[t-c.start].pool+=num;
        if(inside)cohorts[t-c.start].area+=num;
      }
      if(!viable.length)continue;
      const name=viable.sort((a,b)=>a-b).join(",");
      if(!groups.has(name)){
        count(1+viable.length);
        groups.set(name,{targets:viable.map(k=>homes.get(k).index),n:0,area:0,sources:[]});
      }
      const group=groups.get(name);
      group.sources.push({t,num,inside});
      group.n+=num;demand+=num;
      if(inside){group.area+=num;areaDemand+=num}
    }
    return {homes,ends,groups,cohorts,edges,demand,areaDemand};
  }
  function decompose(c,g,solution,inlet,outlet,last,one,two){
    const homes=[...g.homes.keys()],ends=[...g.ends.keys()];
    const routes=homes.map((_,i)=>solution.outgoing(outlet+i,last)),cells=new Map();
    const assigned=new Int32Array(homes.length),sent=new Int32Array(ends.length);
    let i=0;
    for(const group of g.groups.values()){
      let index=0,available=group.sources[0].num;
      for(let [h,n] of solution.outgoing(++i,inlet)){
        const d=homes[h]%365;
        assigned[h]+=n;
        while(n){
          const {t,inside}=group.sources[index],edge=routes[h].at(-1),e=ends[edge[0]]%365;
          check(t<=d&&d<=t+one&&d+c.plan.lag<=e&&e<=d+c.plan.lag+two,"Appointment outside the allowed dates.");
          const amount=Math.min(available,edge[1],n),id=(t*365+d)*365+e;
          if(!cells.has(id))cells.set(id,{arrival:dateAt(t),first:dateAt(d),second:dateAt(e),recovered:0,area:0});
          const cell=cells.get(id);
          cell.recovered+=amount;sent[edge[0]]+=amount;
          if(inside)cell.area+=amount;
          n-=amount;available-=amount;edge[1]-=amount;
          if(!edge[1])routes[h].pop();
          if(!available)available=group.sources[++index]?.num;
        }
      }
    }
    check(homes.every((k,i)=>!routes[i].length&&assigned[i]===solution.sent(g.homes.get(k).arc))&&
      ends.every((k,i)=>sent[i]===solution.sent(g.ends.get(k).arc)),"Timetable and daily usage disagree.");
    return [...cells.keys()].sort((a,b)=>a-b).map(key=>cells.get(key));
  }
  function solve(c,b,intake,g,one,two){
    const {homes,ends,groups,cohorts,edges,demand,areaDemand}=g;
    const service_days=Array.from({length:intake.days+c.plan.lag+one+two},(_,d)=>
      ({day:dateAt(c.start+d),first:0,second:0,first_cut:0,second_cut:0}));
    const cut={arrivals:0,funeral_room:0,endpoint_room:0,funeral_listings:0,endpoints:0},bottlenecks=[];
    const inlet=groups.size+1,outlet=inlet+homes.size,last=outlet+homes.size,sink=last+ends.size;
    let timetable;
    function maximum(subset){
      const flow=recovery.network(sink+1,edges);
      let i=0;
      for(const v of groups.values()){
        flow.add(0,++i,subset==="area"?v.area:subset==="others"?v.n-v.area:v.n);
        for(const h of v.targets)flow.add(i,inlet+h,demand+1);
      }
      for(const v of homes.values()){
        v.arc=flow.add(inlet+v.index,outlet+v.index,v.amount);
        for(const j of v.targets)flow.add(outlet+v.index,last+j,demand+1);
      }
      for(const v of ends.values())v.arc=flow.add(last+v.index,sink,v.amount);
      const solution=flow.maximum(),{value,reached,sent}=solution;
      if(subset)return value;
      timetable=decompose(c,g,solution,inlet,outlet,last,one,two);
      i=0;
      for(const v of groups.values())if(!reached(++i))cut.arrivals+=v.n;
      for(const [stage,sites,k] of [["homes",homes,"first"],["ends",ends,"second"]]){
        for(const [id,v] of sites){
          const j=Math.floor(id/365),d=id%365,used=sent(v.arc),date=service_days[d-c.start];
          check(used>=0&&used<=v.amount&&date&&c.appointment(stage,j,d),"Invalid use of a dated slot.");
          date[k]+=used;
          const blocked=stage==="homes"?reached(inlet+v.index)&&!reached(outlet+v.index):reached(last+v.index);
          if(!blocked)continue;
          check(used===v.amount,"Unsaturated cut.");
          date[k+"_cut"]+=used;
          if(stage==="homes"){cut.funeral_room+=used;cut.funeral_listings++}
          else{cut.endpoint_room+=used;cut.endpoints++}
          bottlenecks.push({day:date.day,stage,listing:L[stage][j][0],slots:used,
            released:b.released[stage].get(id)??0,annual:b.annual[stage][j]});
        }
        check(sum(service_days.map(v=>v[k]))===value,"Daily use differs from recovery.");
      }
      check(cut.arrivals+cut.funeral_room+cut.endpoint_room===value,"A dated cut differs from recovery.");
      return value;
    }
    const best=maximum(),lower=areaDemand===demand?best:best-maximum("others");
    const upper=areaDemand===demand?best:maximum("area");
    const reachable=sum(cohorts.map(v=>v.pool)),area={reachable:sum(cohorts.map(v=>v.area)),lower,upper};
    const displaced=b.totals.pool.displaced;
    const placed=sum(timetable.map(v=>v.area));
    check(sum(timetable.map(v=>v.recovered))===best&&lower<=placed&&placed<=upper,"Timetable outside recovery bounds.");
    check(0<=lower&&lower<=upper&&upper<=best&&upper<=areaDemand&&areaDemand<=area.reachable&&
      area.reachable<=b.totals.area.displaced&&best<=demand&&demand<=reachable&&reachable<=displaced,
      "Invalid range among maximum allocations.");
    const compare=(a,b)=>a<b?-1:a>b?1:0;
    bottlenecks.sort((a,b)=>b.slots-a.slots||compare(a.day,b.day)||compare(a.stage,b.stage)||compare(a.listing,b.listing));
    return {first_wait:one,second_wait:two,reachable,geographic_loss:displaced-reachable,no_room_path:reachable-demand,
      competition_loss:demand-best,recovered:best,min_cut:cut.arrivals+cut.funeral_room+cut.endpoint_room,
      unrecovered:displaced-best,area,graph:{groups:groups.size,first_dates:homes.size,second_dates:ends.size,edges},
      cut,largest_cut_slots:bottlenecks.slice(0,12),cohorts,service_days,timetable};
  }
  async function analyze(c,intake,replays,tick){
    check(c.start+intake.days<=c.days,"Choose an intake that leaves the full service window in 2025.");
    check(c.w.r.first+c.w.r.second<=c.w.r.budget,
      "Daily slots need a combined limit at least as large as the two legs together. Timing alone supports a tighter limit.");
    const plan=c.plan,a=plan.first_wait,b=plan.second_wait;
    let result;
    const samples=[];
    for(let r=0;r<replays;r++){
      const seed=intake.seed+r,update=text=>tick("Seed "+seed+" · "+text);
      const bookings=await book(c,{...intake,seed},update),{totals,days}=bookings;
      const scenarios={},cache=new Map();
      for(const [name,x,y] of [["fixed",0,0],["first",a,0],["second",0,b],["both",a,b]]){
        const key=x*8+y;
        if(!cache.has(key)){
          const graph=await build(c,bookings,intake,x,y,update);
          await update("Solving for extra waits of "+x+" and "+y+" days");
          cache.set(key,solve(c,bookings,intake,graph,x,y));
        }
        scenarios[name]=cache.get(key);
      }
      const {fixed,both}=scenarios;
      for(const k of ["reachable","recovered"])for(const v of [scenarios.first,scenarios.second]){
        check(fixed[k]<=v[k]&&v[k]<=both[k],"More flexibility reduced the maximum.");
      }
      result??={totals,days,scenarios};
      samples.push({seed,...totals.pool,fixed:fixed.recovered,recovered:both.recovered,reachable:both.reachable,
        unrecovered:both.unrecovered,area_displaced:totals.area.displaced,area_low:both.area.lower,area_high:both.area.upper});
    }
    return {...result,replays:samples};
  }
  return {analyze,offset,book,build,mix};
})();
