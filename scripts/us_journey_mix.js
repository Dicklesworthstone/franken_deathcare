// Two service inventories, one arrival stream, one first-stop allowance.
// Only assignments and a bound can come from a file. Recompute the journeys,
// the displaced population and every displayed quantity locally.
const serviceMix=(()=>{
  const kinds=["cremation","cemetery"],labels=[...kinds,"unassigned"];
  const sum=values=>values.reduce((a,b)=>a+b,0);
  const counts=()=>({total:0,cremation:0,cemetery:0,unassigned:0});
  const scope=()=>({pool:counts(),area:counts()});
  function increment(row,i,n=1){row.total+=n;row[labels[i]]+=n}
  function split(n,rate,remainder,base){
    const {mix,offset}=dailyRoom,scale=1000000;
    const phase=Math.floor(mix(base^0xd15f0517)*scale/4294967296);
    const first=Math.floor((n*rate*1000+phase)/scale);
    const both=Math.floor((n*(rate*1000+(1000-rate)*remainder)+phase)/scale);
    check(0<=first&&first<=both&&both<=n,"Invalid disposition split.");
    const stream=new Uint8Array(n).fill(1,first,both).fill(2,both);
    const key=mix(base^0xa9d46c35);
    for(let i=n-1;i>0;i--){
      const j=offset(mix(key+i),i+1),v=stream[i];
      stream[i]=stream[j];stream[j]=v;
    }
    return {stream,values:[first,both-first,n-both]};
  }
  function partition(c,intake,settings){
    const states=new Map(),streams=new Map(),annual={us:counts(),area:counts()};
    const days=Array.from({length:intake.days},(_,i)=>({day:dateAt(c.start+i),...scope()}));
    function county(code,state,inside,n,base){
      if(streams.has(code))return streams.get(code).stream;
      const historical=L.disposition.per_thousand[state];
      check(Number.isInteger(historical)&&historical>=0&&historical<=1000,"Missing state share.");
      const assumed=Math.max(0,Math.min(1000,historical+settings.shift));
      const {stream,values}=split(n,assumed,settings.remainder,base);
      if(!states.has(state))states.set(state,{state,historical,assumed,counties:0,annual:counts(),pool:counts()});
      const row=states.get(state);
      row.counties++;
      for(const [i,num] of values.entries()){
        increment(row.annual,i,num);increment(annual.us,i,num);
        if(inside)increment(annual.area,i,num);
      }
      streams.set(code,{stream,row});
      return stream;
    }
    function arrive(code,inside,group,d){
      increment(streams.get(code).row.pool,group);increment(days[d].pool,group);
      if(inside)increment(days[d].area,group);
    }
    function finish(books){
      const rows=[...states.keys()].sort().map(k=>states.get(k)),totals=scope();
      check(rows.length===51&&streams.size===Object.keys(L.deaths).length,"Incomplete county coverage.");
      for(const key of Object.keys(totals)){
        for(const k of Object.keys(totals[key]))totals[key][k]=sum(days.map(v=>v[key][k]));
      }
      for(const k of Object.keys(totals.pool)){
        check(totals.pool[k]===sum(rows.map(v=>v.pool[k])),"State and daily arrivals disagree.");
      }
      for(const [i,book] of books.entries()){
        const k=kinds[i];
        check(annual.us[k]===book.totals.annual_us&&annual.area[k]===book.totals.annual_area&&
          days.every((row,d)=>row.day===book.days[d].day&&["area","pool"].every(
            q=>row[q][k]===book.days[d][q].arrivals)),"Arrivals differed between the two services.");
      }
      return {annual,days,states:rows,...totals};
    }
    return {county,arrive,finish};
  }
  function share(books){
    const [a,b]=books,annual=a.annual.homes,released=a.released.homes;
    for(const [i,n] of b.annual.homes.entries())annual[i]+=n;
    for(const [id,n] of b.released.homes)released.set(id,(released.get(id)??0)+n);
    b.annual.homes=annual;b.released.homes=released;
  }
  function schedule(m,paths,contexts,book,one,two){
    const cells=new Map(),used=new Map(),remaining=new Map(),shared=[];
    const services=kinds.map(()=>({recovered:0,area:0}));
    for(let [g,h,j,amount] of paths){
      const kind=m.groups[g][0],c=contexts[kind],d=h%365,e=j%365;
      check(c.appointment("homes",Math.floor(h/365),d)&&c.appointment("ends",Math.floor(j/365),e),
        "A closed listing was assigned.");
      if(!used.has(h))used.set(h,[0,0]);
      used.get(h)[kind]+=amount;
      if(!remaining.has(g))remaining.set(g,{k:0,left:m.cohorts[g][0].num});
      const item=remaining.get(g);
      while(amount){
        const {t,inside}=m.cohorts[g][item.k],n=Math.min(item.left,amount);
        check(t<=d&&d<=t+one&&d+c.plan.lag<=e&&e<=d+c.plan.lag+two,
          "An assignment falls outside its service window.");
        const id=((t*365+d)*365+e)*2+kind;
        if(!cells.has(id))cells.set(id,{arrival:dateAt(t),first:dateAt(d),second:dateAt(e),
          kind:kinds[kind],recovered:0,area:0});
        const row=cells.get(id);
        row.recovered+=n;services[kind].recovered+=n;
        if(inside){row.area+=n;services[kind].area+=n}
        amount-=n;item.left-=n;
        if(!item.left)item.left=m.cohorts[g][++item.k]?.num;
      }
    }
    for(const [h,[a,b]] of used)if(a&&b){
      shared.push({day:dateAt(h%365),listing:L.homes[Math.floor(h/365)][0],cremation:a,cemetery:b,
        slots:m.first.get(h),released:book.released.homes.get(h)??0});
    }
    const compare=(a,b)=>a===b?0:a<b?-1:1;
    shared.sort((a,b)=>b.cremation+b.cemetery-a.cremation-a.cemetery||compare(a.day,b.day)||compare(a.listing,b.listing));
    const timetable=[...cells.keys()].sort((a,b)=>a-b).map(k=>cells.get(k));
    return {services,timetable,shared_dates:shared.length,shared:shared.slice(0,12)};
  }
  async function scenario(contexts,books,intake,one,two,proof,tick,fixed=null){
    const graphs=[];
    for(const [i,c] of contexts.entries())graphs.push(await dailyRoom.build(c,books[i],intake,one,two,tick));
    const m=jointRoom.combine(graphs);
    await tick("Checking both services · "+fmt(m.size)+" possible legs");
    const bounds=jointRoom.screen(m);
    let {paths,upper}=bounds,method="reserved",recovered=jointRoom.feasible(m,paths);
    check(recovered===sum(bounds.reserved),"Reservation count mismatch.");
    if(proof){
      const verified=jointRoom.verify(m,proof);
      check(verified.value>=recovered&&verified.value<=upper,"The proposed allocation contradicts local bounds.");
      recovered=verified.value;upper=Math.min(verified.upper,upper);
      method="optimized";paths=proof.paths;
    }
    let {timetable,shared_dates,shared,services:assignments}=schedule(m,paths,contexts,books[0],one,two);
    if(fixed&&fixed.recovered>recovered){
      check(!proof&&fixed.recovered<=upper,"The wider calendar lost a valid schedule.");
      ({timetable,shared_dates,shared,recovered}=fixed);
      method="fixed";assignments=kinds.map(k=>fixed.services[k]);
    }
    const services={};
    for(const [i,k] of kinds.entries()){
      const displaced=books[i].totals.pool.displaced,reachable=sum(graphs[i].cohorts.map(v=>v.pool));
      const usable=graphs[i].demand,{area,recovered:n}=assignments[i],alone=bounds.alone[i];
      check(0<=area&&area<=n&&n<=alone&&alone<=usable&&usable<=reachable&&reachable<=displaced,
        "Invalid service recovery counts.");
      services[k]={displaced,reachable,geographic_loss:displaced-reachable,no_room_path:reachable-usable,
        contested:usable-n,alone,reserved:bounds.reserved[i],recovered:n,area,lost:displaced-n};
    }
    check(sum(timetable.map(v=>v.recovered))===recovered&&recovered<=upper,"Inconsistent service timetable.");
    return {first_wait:one,second_wait:two,groups:m.groups.length,legs:m.size,method,
      first_slots:m.first.size,second_slots:m.second.size,services,alone:sum(bounds.alone),switching:bounds.switching,
      reserved:sum(bounds.reserved),recovered,upper,gap:upper-recovered,area_recovered:sum(assignments.map(v=>v.area)),
      shared_dates,shared,timetable};
  }
  async function run(contexts,intake,settings,proof,tick){
    const plan=contexts[0].plan,stream=partition(contexts[0],intake,settings),books=[],services={};
    for(const [kind,c] of contexts.entries()){
      const book=await dailyRoom.book(c,intake,tick,{...stream,kind});
      books.push(book);
      for(const row of [book.totals.pool,book.totals.area]){
        row.outside=row.arrivals-row.covered;row.unchanged=row.covered-row.displaced;
        check(row.outside>=0&&row.unchanged>=0,"Invalid original service counts.");
      }
      services[kinds[kind]]={totals:book.totals,days:book.days};
    }
    const distribution=stream.finish(books);
    share(books);
    const fixed=await scenario(contexts,books,intake,0,0,proof?.fixed,tick);
    const a=plan.first_wait,b=plan.second_wait;
    const both=a||b?await scenario(contexts,books,intake,a,b,proof?.both,tick,fixed):fixed;
    return {distribution,services,fixed,both,waiting_gain:[Math.max(0,both.recovered-fixed.upper),
      both===fixed?0:both.upper-fixed.recovered],separate_overcount:[both.alone-both.upper,both.alone-both.recovered]};
  }
  function binding(r,mix,plan,ids){
    const z=plan.intake;
    return [r.level,r.area,r.start,mix.cremation,mix.cemetery,r.first,r.second,r.budget,r.cap/1000,
      r.alt?"no-service":"nearest",r.local,r.total?"total":"nearest",r.year,[...r.removed].sort(),r.drop||null,
      r.center?.[0]??null,r.radius,r.stages,r.weather?[r.element,r.threshold]:null,r.strict,ids,
      plan.arrival,plan.lag,plan.first_wait,plan.second_wait,plan.site_window,plan.road_window,plan.weekdays_only,
      z.days,z.seed,z.growth,z.reserve,z.national,mix.shift,mix.remainder];
  }
  async function authenticate(obj,pin){
    const data=new TextEncoder().encode(JSON.stringify(obj)+"\n");
    const bytes=new Uint8Array(await crypto.subtle.digest("SHA-256",data));
    check(Array.from(bytes,x=>x.toString(16).padStart(2,"0")).join("")===pin,
      "The historical source or winter allocation has changed. Reopen a verified edition.");
  }
  async function allocation(file,key){
    const matches=v=>JSON.stringify(v)===JSON.stringify(key);
    if(!file)return matches(L.winter.binding)?L.winter:null;
    check(file.size<=16*1024*1024,"Choose a mix report no larger than 16 MiB.");
    let data;
    try{data=JSON.parse(await file.text())}catch{throw Error("Choose a JSON report from the mix command.")}
    check(data?.journeys?.edition===edition&&matches(data.binding),
      "This allocation belongs to a different edition or experiment. Match all settings and the first seed.");
    check(data.fixed?.proof&&data.both?.proof,"The report has no joint solutions for both calendars.");
    return {fixed:data.fixed.proof,both:data.both.proof};
  }
  async function analyze(c,patch,file,tick,valid){
    const {w,plan}=c,r=w.r,mix=plan.mix,z=plan.intake;
    check(c.start+z.days<=c.days,"Choose an intake that leaves both service windows in 2025.");
    check(r.first+r.second<=r.budget,"Use a combined limit that covers both legs together.");
    const ids=patch?patch.exclusions.map(v=>v.way).sort((a,b)=>a-b):[];
    const key=binding(r,mix,plan,ids);
    await authenticate(L.disposition,"__DISPOSITION_PIN__");
    await authenticate(L.winter,"__WINTER_PIN__");
    const proof=await allocation(file,key);
    if(proof&&!plan.first_wait&&!plan.second_wait){
      check(JSON.stringify(proof.fixed)===JSON.stringify(proof.both),
        "The two allocations disagree for identical service dates.");
    }
    await tick("Building the other service inventory…");
    const other={...r,end:r.end===mix.cremation?mix.cemetery:mix.cremation};
    const homes=w.homes,ends=inventory(other,"ends",1<<L.method.ends.indexOf(other.end));
    check(!ends.eligible.some((v,j)=>v&&w.ends.eligible[j]),"Choose disjoint service inventories.");
    const alt={r:other,homes,ends,t:transfers(other,homes,ends),stats:{byCode:new Map()}};
    let changes=null;
    if(patch){
      const graph=street.current();
      check(graph,"Reconnect roads.fdc and retest the exclusions.");
      changes=await roadImpact.patches(alt,graph,new Set(ids),()=>{
        valid();check(street.current()===graph,"The road file changed.");
      },text=>{valid();$("mixStatus").textContent=text});
    }
    const contexts=[c,appointments.prepare(alt,plan,changes)];
    if(r.end!==mix.cremation)contexts.reverse();
    const replays=[];
    let result;
    for(let i=0;i<z.replays;i++){
      const seed=z.seed+i,update=text=>tick("Seed "+seed+" · "+text);
      const trial=await run(contexts,{...z,seed},mix,i===0?proof:null,update),{fixed,both}=trial;
      result??=trial;
      replays.push({seed,...trial.distribution.pool,displaced:sum(kinds.map(k=>both.services[k].displaced)),
        fixed:fixed.recovered,fixed_upper:fixed.upper,recovered:both.recovered,upper:both.upper,area_recovered:both.area_recovered});
    }
    return {...result,binding:key,replays,verification:proof?(file?"file":"winter"):"split"};
  }
  return {analyze,split};
})();
