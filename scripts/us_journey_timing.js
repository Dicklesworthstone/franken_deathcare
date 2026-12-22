// Two service dates. A bit means one calendar day, never a synthetic arrival.
const appointments=(()=>{
  const rescues=["first_only","second_only","either_alone","both_required"];
  const metrics=["same_day_lost","scheduled_lost","reopened","newly_lost",...rescues,"lost",
    "scheduled_open","scheduled_known","lost_open","lost_known","unknown_sensitive"];
  const weighted=["scheduled_lost","lost","lost_open","lost_known"];
  const fields=f=>Object.fromEntries(metrics.map(k=>[k,f(k)]));
  const bit=d=>1n<<BigInt(d),on=(mask,d)=>!!(mask&bit(d));
  const windowMask=pair=>pair?bit(dayOf(pair[1])+1)-bit(dayOf(pair[0])):yearMask;
  const weekend=d=>(d+2)%7>=5;
  const weekdays=Array.from({length:365},(_,d)=>weekend(d)?0n:bit(d)).reduce((a,b)=>a|b);
  const sum=v=>v.reduce((a,b)=>a+b,0);
  function prepare(w,plan,patch){
    const r=w.r,policy=+r.strict,days=365-plan.lag-plan.first_wait-plan.second_wait;
    const sites=windowMask(plan.site_window),roads=patch?windowMask(plan.road_window):0n;
    const weather=r.weather?availability({...r,removed:new Set(),drop:"",center:null}):()=>[yearMask,yearMask];
    const screens=stage=>plan.weekdays_only==="both"||plan.weekdays_only===stage;
    const mask={};
    for(const stage of ["homes","ends"]){
      const dates=screens(stage)?weekdays:yearMask;
      mask[stage]=L[stage].map((s,k)=>{
        if(!w[stage].open[k])return null;
        const allowed=w[stage].reasons[k]&7?dates&~sites:dates;
        const [x,y]=weather(s,stage);
        return [x&allowed,y&allowed];
      });
    }
    const active=d=>on(roads,d);
    const appointment=(stage,k,d)=>on(mask[stage][k][policy],d);
    return {w,plan,days,start:dayOf(plan.arrival),policy,sites,screens,roads,mask,active,appointment,
      incoming:patch?.incoming??new Map(),outgoing:patch?.outgoing??new Map()};
  }
  function links(ordinary,changed,roads){
    if(!changed)return ordinary.map(([k,m])=>[k,m,yearMask]);
    if(roads===yearMask)return changed.map(([k,m])=>[k,m,yearMask]);
    // The same site may have a longer cost on closure days only.
    return ordinary.map(([k,m])=>[k,m,yearMask^roads]).concat(changed.map(([k,m])=>[k,m,roads]))
      .sort((a,b)=>a[1]-b[1]);
  }
  function prefixes(c){
    // For each first listing and budget threshold, which destination dates are still possible?
    return L.homes.map((_,h)=>{
      if(c.w.t.offset[h]===c.w.t.offset[h+1])return null;
      const rows=links(roadImpact.transfersAt(c.w,h),c.outgoing.get(h),c.roads);
      const list=[];
      let open=0n,known=0n;
      for(const [j,b,valid] of rows){
        const [a,z]=c.mask.ends[j],x=open|(valid&a),y=known|(valid&z);
        if(x!==open||y!==known)list.push([b,[x,y]]);
        open=x;known=y;
        if(known===yearMask)break;
      }
      return list;
    });
  }
  function classify(c,byHome,row){
    const {plan,days,policy:p,w}=c;
    const full=bit(days)-1n,lag=BigInt(plan.lag),n=plan.second_wait+1;
    const exact=Array(n).fill(0n),other=Array(n).fill(0n);
    let same=0n;
    for(const [h,a,valid] of links(roadImpact.entries(w,row),c.incoming.get(row.idx),c.roads)){
      const list=byHome[h];
      if(!list)continue;
      let lo=0,hi=list.length;
      while(lo<hi){
        const mid=(lo+hi)>>1;
        if(a+list[mid][0]<=w.r.budget)lo=mid+1;else hi=mid;
      }
      if(!lo)continue;
      const left=c.mask.homes[h],right=list[lo-1][1],first=valid&left[p],alt=valid&left[1-p];
      same|=first&right[p];
      let x=right[p]>>lag,y=right[1-p]>>lag;
      for(let k=0;k<n;k++,x>>=1n,y>>=1n){
        exact[k]|=first&x;other[k]|=alt&y;
      }
      if(same===yearMask&&exact[0]===(yearMask>>lag)&&other[0]===exact[0])break;
    }
    const delay=Array(plan.first_wait+n).fill(0n);
    let first=0n,second=0n,alt=0n;
    for(let i=0;i<=plan.first_wait;i++){
      const shift=BigInt(i);
      first|=exact[0]>>shift;
      for(let j=0;j<n;j++){
        delay[i+j]|=exact[j]>>shift;
        if(!i)second|=exact[j];
        alt|=other[j]>>shift;
      }
    }
    let lost=full;
    for(let i=0;i<delay.length;i++){
      delay[i]&=lost;
      lost^=delay[i];
    }
    const missed=full&~exact[0],previous=full&~same,saved=missed&~lost;
    const [loose,known]=p?[full&~alt,lost]:[lost,full&~alt];
    const [initial,certain]=p?[full&~other[0],missed]:[missed,full&~other[0]];
    check(!(loose&~known||initial&~certain||lost&~missed||known&~certain||loose&~initial),
      "Incomplete or inconsistent appointment windows.");
    return {delay,flags:{same_day_lost:previous,scheduled_lost:missed,reopened:previous&~missed,
      newly_lost:missed&~previous,first_only:saved&first&~second,second_only:saved&second&~first,
      either_alone:saved&first&second,both_required:saved&~(first|second),lost,scheduled_open:initial,
      scheduled_known:certain,lost_open:loose,lost_known:known,unknown_sensitive:loose^known}};
  }
  function account(x,strict){
    check(x.lost+sum(rescues.map(k=>x[k]))===x.scheduled_lost&&
      x.scheduled_lost===x.same_day_lost-x.reopened+x.newly_lost&&
      x.scheduled_lost===x[strict?"scheduled_known":"scheduled_open"]&&
      x.lost===x[strict?"lost_known":"lost_open"]&&x.lost_open+x.unknown_sensitive===x.lost_known&&
      x.lost_known<=x.scheduled_known&&x.lost_open<=x.scheduled_open&&x.scheduled_open<=x.scheduled_known,
      "Journey timing does not balance.");
  }
  function count(bits){
    let n=0;
    while(bits){
      let v=Number(bits&0xffffffffn);
      v-=(v>>>1)&0x55555555;
      v=(v&0x33333333)+((v>>>2)&0x33333333);
      n+=(((v+(v>>>4))&0x0f0f0f0f)*0x01010101)>>>24;
      bits>>=32n;
    }
    return n;
  }
  function weights(c,counties){
    const estimates={};
    for(const k of weighted){
      let proportional=0,lower=0,upper=0;
      for(const [county,row] of Object.entries(counties)){
        const volume=L.deaths[county][c.w.r.year-2021];
        proportional+=volume*row.resident_days[k]/row.residents;
        lower+=volume*row.range[k][0];
        upper+=volume*row.range[k][1];
      }
      estimates[k]={proportional:proportional/c.days,lower:lower/c.days,upper:upper/c.days};
    }
    return estimates;
  }
  async function calendar(c,tick){
    const {w,plan}=c,byHome=prefixes(c),counties={},totals={residents:0,covered:0,ever_lost:0};
    const counts=fields(()=>new Map()),delays=Array.from({length:plan.first_wait+plan.second_wait+1},()=>new Map());
    const populations=new Map([[0n,0]]),cases=[];
    const add=(table,mask,n)=>table.set(mask,(table.get(mask)||0)+n);
    let pos=0;
    for(const row of w.rows){
      if(!(pos++%20000))await tick("Checking arrival dates · "+fmt(pos)+" of "+fmt(w.rows.length)+" centers");
      const n=row.p[1],k=row.county;
      const county=counties[k]??={residents:0,covered:0,ever_lost:0,resident_days:fields(()=>0),
        range:Object.fromEntries(weighted.map(m=>[m,[c.days,0]]))};
      county.residents+=n;totals.residents+=n;
      if(!row.main){
        for(const m of weighted)county.range[m][0]=0;
        continue;
      }
      county.covered+=n;totals.covered+=n;
      const {flags,delay}=classify(c,byHome,row);
      if(flags.lost){county.ever_lost+=n;totals.ever_lost+=n}
      if(flags.same_day_lost||flags.scheduled_known)cases.push({row,flags});
      for(const m of metrics){
        const mask=flags[m];
        if(!populations.has(mask))populations.set(mask,count(mask));
        const days=populations.get(mask);
        if(mask){add(counts[m],mask,n);county.resident_days[m]+=n*days}
        const pair=county.range[m];
        if(pair){pair[0]=Math.min(pair[0],days);pair[1]=Math.max(pair[1],days)}
      }
      delay.forEach((mask,i)=>{if(mask)add(delays[i],mask,n)});
    }
    const series=fields(m=>daily(counts[m])),done=delays.map(daily);
    const days=Array.from({length:c.days},(_,d)=>{
      const date={day:dateAt(d),delay:done.map(v=>v[d]),...fields(m=>series[m][d])};
      account(date,c.policy);
      check(date.lost+sum(date.delay)===totals.covered&&date.delay[0]+date.scheduled_lost===totals.covered&&
        Math.max(date.scheduled_known,date.same_day_lost)<=totals.covered,"Completion counts differ.");
      return date;
    });
    const resident_days=fields(m=>sum(series[m]));
    const regions=Object.values(counties);
    for(const county of regions)account(county.resident_days,c.policy);
    check(totals.covered===w.stats.a.covered&&metrics.every(k=>resident_days[k]===sum(regions.map(v=>v.resident_days[k]))),
      "The arrival calendar and county totals differ.");
    const result={totals,counties,days,resident_days,delay:done.map(sum),resident_death_weights:weights(c,counties),
      peak:fields(m=>days.reduce((best,d)=>d[m]>best[m]?d:best).day)};
    // Reuse the date masks for instant inspection without retaining hundreds of thousands of daily rows.
    function select(d){
      const flag=bit(d),examples={},rowAt=days[d];
      check(rowAt,"Choose an arrival with a full 2025 window.");
      for(const county of regions)county.selected=fields(()=>0);
      for(const {row,flags} of cases){
        const county=counties[row.county],n=row.p[1];
        for(const m of metrics)if(flags[m]&flag){
          county.selected[m]+=n;
          if(!examples[m]||n>examples[m].p[1])examples[m]=row;
        }
      }
      check(metrics.every(k=>rowAt[k]===sum(regions.map(v=>v.selected[k]))),"Selected date and counties disagree.");
      result.selected=rowAt;
      return examples;
    }
    return {result,select,witness:(row,d)=>witness(c,byHome,row,d)};
  }
  function evidence(c,stage,k,d){
    const {w}=c,s=L[stage][k],r=w.r;
    const suspended_by=[],why=w[stage].reasons[k];
    if(on(c.sites,d)){
      if(why&1)suspended_by.push("manual");
      if(why&2)suspended_by.push("regional");
      if(why&4)suspended_by.push("circle");
    }
    let station=null;
    if(r.weather){
      const index=stationKey(r,s);
      let hit=null;
      if(index!=null){
        const source=L.stations[r.element][index],data=source.at(-1);
        const start=r.element==="SNWD"?d:Math.max(0,d+1-r.threshold);
        hit=trigger(data,r,d);
        station={code:source[0],name:source[1],state:source[2],distance_m:s[7][r.element==="SNWD"?3:1],
          from_date:dateAt(start),values:data.slice(start,d+1),
          units:r.element==="SNWD"?"mm or trace":"tenths of a degree C",triggered:hit};
      }
      if(w[stage].shared){
        if(hit)suspended_by.push("weather_loss");
        if(hit==null&&c.policy)suspended_by.push("unknown_loss");
      }
    }
    if(c.screens(stage)&&weekend(d))suspended_by.push("weekend");
    check(!!suspended_by.length!==c.appointment(stage,k,d),"The appointment and its evidence disagree.");
    return {day:dateAt(d),stage,k,removed:!!suspended_by.length,road_loss_active:c.active(d),suspended_by,station};
  }
  function witness(c,byHome,row,t){
    const {w,plan}=c,code=row.p[0],base={code,residents:row.p[1],county:row.county,arrival:dateAt(t),intact:row.main};
    if(!row.main)return base;
    const {flags,delay}=classify(c,byHome,row),original=roadImpact.entries(w,row),cache=new Map();
    const entries=d=>c.active(d)?c.incoming.get(row.idx)??original:original;
    function choices(h,d){
      if(c.active(d)&&c.outgoing.has(h))return c.outgoing.get(h);
      if(!cache.has(h))cache.set(h,roadImpact.transfersAt(w,h));
      return cache.get(h);
    }
    // Enumerate actual pairs, separately from the threshold and bitset calculation.
    function probe(d,e){
      let best=null,pairs=0;
      for(const [h,a] of entries(d)){
        if(!c.appointment("homes",h,d))continue;
        for(const [j,b] of choices(h,e)){
          if(a+b>w.r.budget)break;
          if(!c.appointment("ends",j,e))continue;
          pairs++;
          if(!best||w.r.total&&a+b<total(best))best=[h,a,j,b];
        }
      }
      return {first:dateAt(d),second:dateAt(e),pairs,best};
    }
    const describe=(p,d,e)=>p&&{path:p,first:evidence(c,"homes",p[0],d),second:evidence(c,"ends",p[2],e)};
    const [h,,j]=row.main,scheduled=t+plan.lag;
    const a=entries(t).find(v=>v[0]===h)?.[1]??null,b=choices(h,scheduled).find(v=>v[0]===j)?.[1]??null;
    const incumbent={...describe(row.main,t,scheduled),first_m:a,second_m:b,roads_fit:a!=null&&b!=null&&a+b<=w.r.budget};
    const fixed=probe(t,t),grid=[];
    let earliest=null;
    for(let k=0;k<delay.length;k++){
      for(let move=Math.max(0,k-plan.second_wait);move<=Math.min(k,plan.first_wait);move++){
        const d=t+move,e=scheduled+k,pair=probe(d,e);
        grid.push(pair);
        if(!earliest&&pair.best)earliest={delay:k,...describe(pair.best,d,e)};
      }
    }
    const days=Array.from({length:c.days},(_,d)=>{
      const finish=delay.findIndex(mask=>on(mask,d));
      return {day:dateAt(d),delay:finish<0?null:finish,...fields(m=>+on(flags[m],d))};
    });
    const v=days[t];
    check(!!fixed.best!==!!v.same_day_lost&&!!grid[0].best!==!!v.scheduled_lost&&!!earliest!==!!v.lost&&
      (earliest?.delay??null)===v.delay,"The direct appointment replay disagrees with the calendar.");
    return {...base,incumbent,same_day:describe(fixed.best,t,t),same_day_pairs:fixed.pairs,grid,earliest,days};
  }
  return {prepare,calendar,metrics,rescues,weighted};
})();
