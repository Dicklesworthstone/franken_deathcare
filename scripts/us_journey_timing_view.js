// Local arrival-calendar controls. A saved view carries only the rules, never computed
// availability, a graph handle or a claim that real services were offered.
const timingView=(()=>{
  let token=0,calendar=null,allocation=null,inspect=null,running="",position;
  let activePart=null,trial=null;
  const names={first_only:"First wait alone",second_only:"Second wait alone",either_alone:"Either wait suffices",
    both_required:"Both waits required",lost:"Still out of reach",scheduled_lost:"Scheduled loss",
    lost_open:"Keep unknowns",lost_known:"Withhold unknowns",unknown_sensitive:"Missing data matter",
    newly_lost:"Lost with the gap",reopened:"Reopened by the gap"};
  const hasSites=r=>!!(r.drop||r.center||r.removed.size);
  const range=(a,b)=>a===b?fmt(a):fmt(a)+"–"+fmt(b);
  const dayLabel=d=>shortDate(dateAt(d));
  const int=(x,lo,hi)=>Number.isInteger(x)&&lo<=x&&x<=hi;
  const date=x=>typeof x==="string"&&int(dayOf(x),0,364)&&dateAt(dayOf(x))===x;
  const validWindow=x=>x===null||Array.isArray(x)&&x.length===2&&x.every(date)&&x[0]<=x[1];
  function message(part,text="",bad=false){
    const box=$(part+"Status");
    box.textContent=text;box.classList.toggle("tone",bad);
  }
  function lock(part){
    running=part;
    for(const key of ["time","slot","mix"]){
      $(key+"Run").disabled=!!part;
      $(key+"Cancel").hidden=part!==key;
    }
    $("timingPanel").setAttribute("aria-busy",String(!!part));
  }
  function clear(onlySlots=false){
    if(onlySlots&&running==="time")onlySlots=false;
    token++;lock("");
    message("slot");message("mix");
    allocation=trial=null;
    $("mixResult").hidden=true;$("mixResult").replaceChildren();
    $("slotResult").hidden=true;$("slotResult").replaceChildren();
    if(onlySlots){
      const v=calendar?.result.selected;
      $("timingLabel").textContent=v?shortDate(v.day)+" · "+fmt(v.lost)+" still out of reach":"2025 calendar & daily slots";
      return;
    }
    calendar=inspect=null;
    message("time");
    $("calendarResult").hidden=true;
    $("timingLabel").textContent="2025 calendar & daily slots";
    for(const id of ["timeCenter","timeCounties","timeCards","timeDelays","waitReasons","annualDetails"])$(id).replaceChildren();
  }
  function reset(){
    clear();activePart=null;mixView.reset();
    $("timingForm").reset();$("intakeForm").reset();
    $("timingPanel").open=false;$("timeMore").open=false;$("timeSearch").value="";
    if(world)describe();
  }
  function canonical(data,r,roads){
    if(data===undefined)return null;
    const x=data,z=data?.intake;
    check(date(x?.arrival)&&int(x.lag,0,14)&&int(x.first_wait,0,7)&&int(x.second_wait,0,7)&&
      [null,"homes","ends","both"].includes(x.weekdays_only)&&dayOf(x.arrival)+x.lag+x.first_wait+x.second_wait<365,
      "Choose a 2025 arrival with a complete window for both appointments.");
    check(validWindow(x.site_window)&&(!x.site_window||hasSites(r)),"Choose a valid range for the listing losses.");
    check(typeof x.roads==="boolean"&&(!x.roads||roads),"Test the road exclusions first or choose Original roads.");
    check(validWindow(x.road_window)&&(!x.road_window||x.roads),"Choose a valid range for the road exclusions.");
    check(int(z?.days,1,14)&&int(z.seed,0,4294967295)&&int(z.growth,0,500)&&int(z.reserve,0,1000)&&
      typeof z.national==="boolean"&&int(z.replays,1,32)&&z.seed+z.replays<=4294967296,
      "Check the intake and seed range. The last seed must fit in 32 bits.");
    return {arrival:x.arrival,lag:x.lag,first_wait:x.first_wait,second_wait:x.second_wait,weekdays_only:x.weekdays_only,
      site_window:x.site_window,road_window:x.road_window,roads:x.roads,
      intake:{days:z.days,seed:z.seed,growth:z.growth,reserve:z.reserve,national:z.national,replays:z.replays},
      ...(x.mix===undefined?{}:{mix:mixView.canonical(x.mix,r)})};
  }
  function span(key){
    if($(key+"Dates").hidden||$(key+"Span").value==="all")return null;
    return [$(key+"Start").value,$(key+"Stop").value];
  }
  function read(part){
    const input={arrival:$("arrival").value,lag:+$("lag").value,first_wait:+$("firstWait").value,
      second_wait:+$("secondWait").value,weekdays_only:$("weekdays").value||null,site_window:span("site"),
      road_window:span("road"),roads:$("timingRoads").value==="closed",
      intake:{days:+$("intakeDays").value,seed:+$("slotSeed").value,growth:+$("slotGrowth").value,
        reserve:+$("slotReserve").value,national:$("slotPool").value==="national",replays:+$("slotRuns").value}};
    if(part==="mix")input.mix=mixView.read(world.r);
    return canonical(input,world.r,roadTest.snapshot());
  }
  // A panel can save its own inputs without changing the main view or a running trial.
  function snapshot(part=activePart){
    if(part===null)return null;
    try{
      if(!$("timingForm").checkValidity()||!$("intakeForm").checkValidity()){
        $("timingPanel").open=true;
        if($("timingForm").reportValidity())$("intakeForm").reportValidity();
        return undefined;
      }
      if(part==="mix"&&!$("mixForm").reportValidity())return undefined;
      return read(part);
    }catch(e){
      $("timingPanel").open=true;
      message("time",e.message,true);$("timeStatus").scrollIntoView({block:"center"});
      return undefined;
    }
  }
  function restore(x){
    const z=x.intake;
    activePart=x.mix?"mix":"time";
    for(const [key,value] of Object.entries({arrival:x.arrival,lag:x.lag,firstWait:x.first_wait,secondWait:x.second_wait,
      weekdays:x.weekdays_only??"",timingRoads:x.roads?"closed":"open",intakeDays:z.days,slotSeed:z.seed,
      slotGrowth:z.growth,slotReserve:z.reserve,slotPool:z.national?"national":"area",slotRuns:z.replays}))$(key).value=value;
    for(const [key,pair] of [["site",x.site_window],["road",x.road_window]]){
      $(key+"Span").value=pair?"some":"all";
      if(pair){$(key+"Start").value=pair[0];$(key+"Stop").value=pair[1]}
    }
    if(x.mix)mixView.describe(world.r,x.mix);
    $("timingPanel").open=true;describe();
    check(JSON.stringify(read(activePart))===JSON.stringify(x),"Invalid saved calendar settings.");
    message("time",x.roads?"Reconnect roads.fdc and test the saved ways before replaying.":"Saved dates restored. Replay to calculate results.");
    if(x.mix)message("mix","Saved service assumptions restored. Rerun both services to calculate recovery.");
  }
  function describe(){
    if(!world)return;
    const r=world.r,roads=$("timingRoads").value==="closed",source=roadTest.snapshot();
    mixView.describe(r);
    $("siteDates").hidden=!hasSites(r);
    $("roadDates").hidden=!roads;
    $("timeToRoads").hidden=!roads;
    for(const key of ["site","road"]){
      const off=$(key+"Dates").hidden||$(key+"Span").value==="all";
      for(const id of ["Start","Stop"])$(key+id).disabled=off;
    }
    const title=id=>$(id).selectedOptions[0]?.text;
    const terms=[r.area,fmt(world.rows.length)+" centers",title("start"),title("end"),
      $("first").value+" + "+$("second").value+" mi", "combined "+$("budget").value+" mi",
      title("trigger"),r.weather?title("unknown"):"",hasSites(r)?"Applied listing losses":"",
      roads?(source?"Ways "+source.ids.join(", "):"Road test required"):"Original roads"];
    $("timingRule").textContent=terms.filter(Boolean).join(" · ");
    const t=dayOf($("arrival").value),a=+$("firstWait").value,b=+$("secondWait").value,lag=+$("lag").value;
    const last=t+a+lag+b,end=t+(+$("intakeDays").value)-1;
    const valid=int(t,0,364)&&int(last,t,364)&&int(lag,0,14)&&int(a,0,7)&&int(b,0,7);
    const interval=(x,y)=>dayLabel(x)+(x===y?"":" – "+dayLabel(y));
    $("timeSpan").textContent=valid?"First stop "+interval(t,t+a)+". Second stop "+interval(t+lag,last)+
      ". The gap starts at the actual first stop. Date ranges include both ends.":
      "Both stops and all allowed waits must fit inside 2025.";
    $("slotSpan").textContent=r.first+r.second>r.budget?
      "Daily slots need a combined limit covering both legs together. Calendar replay is available.":
      valid&&int(end,t,364-a-lag-b)?"Intake "+interval(t,end)+" · last possible service "+dayLabel(end+a+lag+b)+
      " · "+r.year+" annual county weights. Each seed draws a full national year.":
      "Shorten the intake or choose an earlier arrival so every window fits.";
  }
  function grid(host,headers,data,id){
    const t=table(headers),box=one("div",null,"table");
    t.table.id=id;
    box.tabIndex=0;
    for(const row of data)insert(t.body,row);
    box.append(t.table);host.append(box);
    return t.body;
  }
  function bar(name,n,scale,color,row){
    const line=one("div",null,"line"),track=one("span"),fill=one("i");
    fill.style.width=(scale?100*n/scale:0)+"%";fill.style.background=color;track.append(fill);
    const text=row?action(name,()=>{choose(row);$("timeCenter").scrollIntoView({block:"nearest"})},"link"):one("div",name);
    if(row)text.title="Inspect center "+row.p[0]+" · "+place(row.county);
    line.append(text,track,one("b",fmt(n)));
    return line;
  }
  function paint(){
    if(!calendar||!$("timingPanel").open||$("calendarResult").hidden)return;
    const {days}=calendar.result,d=+$("timeRange").value;
    const {g,w,h}=frame("timeChart"),top=13,floor=h-24,left=w<540?46:60;
    const step=(w-left-6)/days.length;
    if(step<=0)return;
    position={left,step};
    const max=Math.max(1,...days.map(v=>Math.max(v.same_day_lost,v.scheduled_lost)));
    const y=n=>floor-n*(floor-top)/max;
    g.font="11px system-ui";g.textAlign="right";
    for(let i=0;i<=4;i++){
      const n=Math.round(max*i/4);
      g.fillStyle="#466267";g.fillText(shortNumber(n),left-6,y(n)+4);
      g.fillStyle="#dae6e1";g.fillRect(left,y(n),w-left-6,1);
    }
    for(const [metric,color] of [["scheduled_lost","#b7d7cb"],["lost","#af4b2b"]]){
      g.fillStyle=color;
      days.forEach((v,i)=>{if(v[metric])g.fillRect(left+i*step,y(v[metric]),Math.max(1,step),floor-y(v[metric]))});
    }
    g.beginPath();g.strokeStyle="#2b497d";g.lineWidth=1.5;
    days.forEach((v,i)=>g.lineTo(left+(i+.5)*step,y(v.same_day_lost)));g.stroke();
    g.fillStyle="#345353";g.textAlign="left";
    for(let m=1;m<=12;m+=w<560?2:1){
      const date="2025-"+String(m).padStart(2,"0")+"-01",x=left+step*dayOf(date);
      if(x<w-20)g.fillText(shortDate(date).slice(0,3),x,h-5);
    }
    const x=left+step*(d+.5);
    g.fillStyle="#0d393b";g.fillRect(x,top,1.8,floor-top+4);
    g.beginPath();g.arc(x,y(days[d].lost),4,0,Math.PI*2);g.fill();
  }
  function siteLine(v,distance){
    const s=L[v.stage][v.k],box=one("div",null,v.removed?"out":"");
    box.append(one("b",shortDate(v.day)+" · "),(record(s)),document.createTextNode(" · "+s[2]+" · "+
      (distance==null?"leg unavailable":miles(distance))));
    const reasons=v.suspended_by.map(k=>k==="weekend"?"weekend":causes[k]);
    const notes=[reasons.length?"Excluded by "+reasons.join(", "):"Eligible on this date"];
    if(v.road_loss_active)notes.push("way exclusions active");
    if(world.r.weather){
      const st=v.station;
      if(st){
        notes.push(st.code+" · "+st.name+" · "+miles(st.distance_m)+" away");
        const readings=st.values.map(x=>x==null?"missing":x==="T"?"trace":
          world.r.element==="SNWD"?x+" mm":(x/10).toFixed(1)+" °C");
        notes.push("From "+shortDate(st.from_date)+" · "+readings.join(", "));
        notes.push(st.triggered==null?"unknown":st.triggered?"triggered":"clear");
      }else notes.push("no linked station");
      if(!world[v.stage].shared)notes.push("weather does not apply here");
    }
    box.append(one("small",notes.join(" · ")));return box;
  }
  function center(){
    if(!calendar||!focus||$("calendarResult").hidden)return;
    const host=$("timeCenter"),d=+$("timeRange").value;
    inspect=calendar.witness(focus,d);
    const v=inspect;
    host.replaceChildren(one("div","Center "+v.code+" · "+place(v.county)+" · "+fmt(v.residents)+" residents","kicker"));
    if(!v.intact){
      host.append(one("p","This center has no intact pair within the limits. It is outside the loss denominator."));
      return;
    }
    const best=v.earliest,inc=v.incumbent;
    const headline=!best?"No pair within the allowed dates":best.delay?
      "Earliest finish · "+shortDate(best.second.day)+" · "+best.delay+" extra "+(best.delay===1?"day":"days"):
      "A pair fits on the scheduled dates";
    host.append(one("h3",headline));
    host.append(one("p",fmt(v.same_day_pairs)+" same-day pairs · "+fmt(v.grid[0].pairs)+" scheduled pairs · "+
      fmt(v.days.filter(x=>x.lost).length)+" of "+fmt(v.days.length)+" arrival dates still have no pair after waiting.","sub"));
    const summary=one("div",null,"timeSplit");
    function stops(title,p,a,b){
      const side=one("section"),list=one("div",null,"timeList");
      list.append(siteLine(p.first,a),siteLine(p.second,b));
      side.append(one("b",title),list);summary.append(side);
      return side;
    }
    const left=stops("Original pair on the planned dates",inc,inc.first_m,inc.second_m);
    if(!inc.roads_fit)left.append(one("p","The original pair fails a road or mileage limit.","tone"));
    if(best)stops("First feasible finish",best,best.path[1],best.path[3]);
    host.append(summary);
    const options=one("details");
    options.append(one("summary","Check all "+v.grid.length+" date combinations at this center"));
    const rows=v.grid.map(x=>[shortDate(x.first),shortDate(x.second),fmt(x.pairs),
      x.best?record(L.homes[x.best[0]]):"—",x.best?record(L.ends[x.best[2]]):"—",x.best?miles(total(x.best)):"—"]);
    grid(options,["First","Second","Pairs","Preferred first","Preferred second","Total"],rows,"timeGrid");
    options.append(one("p","Each row tests all directed pairs on those dates. Ties in finish date favor the earlier first stop. The selected priority then ranks the available pairs. Slots are unlimited here.","sub"));
    host.append(options,action("Show center on the main map",()=>choose(focus,true),"link"));
  }
  function counties(){
    if(!calendar)return;
    const host=$("timeCounties"),q=clean($("timeSearch").value);
    const rows=Object.entries(calendar.result.counties).filter(([k])=>clean(k+" "+place(k)).includes(q));
    rows.sort((a,b)=>b[1].selected.lost-a[1].selected.lost||b[1].resident_days.lost-a[1].resident_days.lost||a[0].localeCompare(b[0]));
    host.replaceChildren(one("p",fmt(rows.length)+" matching counties · first 100 by remaining loss on "+shortDate(calendar.result.selected.day)+".","sub"));
    grid(host,["County","Intact","Scheduled loss","After waits","Ever lost","Lost resident-days"],
      rows.slice(0,100).map(([k,x])=>[place(k)+" · "+k,...[x.covered,x.selected.scheduled_lost,x.selected.lost,x.ever_lost,x.resident_days.lost].map(fmt)]),
      "timeCountyTable");
  }
  function annual(){
    const {resident_days:mass,totals,days,resident_death_weights:weights}=calendar.result;
    const host=$("annualDetails");
    host.replaceChildren(one("p",fmt(totals.ever_lost)+" residents lose every option at least once after waiting. "+
      fmt(mass.scheduled_lost)+" scheduled resident-days lost fall to "+fmt(mass.lost)+" after waiting."));
    host.append(one("p","Spread each county’s "+world.r.year+" all-cause death estimate uniformly across the "+
      days.length+" complete arrival dates. The middle estimate uses each center’s population share. Bounds let the entire county weight fall at any one center. These are exposures under assumptions.","sub"));
    grid(host,["Scenario","Resident-days","Lower","Population share","Upper"],appointments.weighted.map(k=>{
      const v=weights[k];
      return [names[k],fmt(mass[k]),fmt(v.lower),fmt(v.proportional),fmt(v.upper)];
    }),"timeWeights");
  }
  function select(d,edit=true){
    if(!calendar||!int(d,0,calendar.result.days.length-1))return;
    if(edit&&dateAt(d)!==calendar.result.selected.day){
      savedView.clear();clear(true);
    }
    const examples=calendar.select(d),{selected:v,totals,days}=calendar.result;
    $("arrival").value=v.day;$("timeRange").value=d;describe();
    const title=shortDate(v.day),saved=v.scheduled_lost-v.lost;
    $("calendarScope").textContent=world.r.area+" · "+fmt(totals.covered)+" in intact reach of "+fmt(totals.residents)+
      " residents · "+days.length+" complete arrivals through "+shortDate(days.at(-1).day);
    $("calendarDate").textContent="Arriving "+title+" · residents losing all pairs";
    $("timingLabel").textContent=title+" · "+fmt(v.lost)+" still out of reach";
    $("timeRangeDate").textContent=title;
    $("timeRange").setAttribute("aria-valuetext",v.day);
    $("timeCards").replaceChildren(statistic("Same day",v.same_day_lost,"Both stops on arrival"),
      statistic("Scheduled",v.scheduled_lost,fmt(v.reopened)+" regained · "+fmt(v.newly_lost)+" newly lost"),
      statistic("Rescued by waiting",saved,pct(saved,v.scheduled_lost)+" of scheduled loss"),
      statistic("Still out of reach",v.lost,pct(v.lost,totals.covered)+" of intact reach"));
    $("timeBridge").textContent=(world.r.weather?"On "+title+" the loss after waiting is "+fmt(v.lost_open)+
      " with unknown readings kept and "+fmt(v.lost_known)+" with them withheld. "+
      (v.unknown_sensitive?fmt(v.unknown_sensitive)+" depend on this choice. ":""):"Weather is off. ")+
      "The map keeps its own date. "+(days.length===365?"All arrival dates fit.":"The last "+
      (365-days.length)+" arrival "+(days.length===364?"date lacks":"dates lack")+" a complete window.");
    const reasons=$("waitReasons"),finish=$("timeDelays");
    reasons.replaceChildren(...[...appointments.rescues,"lost"].map(k=>bar(names[k],v[k],v.scheduled_lost,
      k==="lost"?"var(--clay)":"var(--green)",examples[k])));
    reasons.append(one("p","Each rescue counts once. A first wait moves both dates and preserves the gap. A second wait moves only the finish. Select a linked outcome to inspect its largest center.","sub"));
    finish.replaceChildren(...v.delay.map((n,k)=>bar(dayLabel(d+(+$("lag").value)+k)+(k?" · +"+k+" d":" · on time"),
      n,totals.covered,"var(--navy)")));
    finish.append(one("p","Each resident counts at the first possible finish. Totals include those already within reach on the planned dates.","sub"));
    paint();center();
    if($("timeMore").open)counties();
  }
  function timetable(host,x,input){
    const section=one("section",null,"timeInset"),tools=one("div",null,"row");
    const matrix=one("div"),detail=one("p",null,"sub"),extra=one("details");
    const select=(id,title,rows)=>{
      const menu=one("select"),field=one("label",title,"control compact");
      menu.id=id;selectOptions(menu,rows);
      field.append(menu);tools.append(field);menu.onchange=update;
      return menu;
    };
    tools.append(one("h3","Which arrivals use each service day?","fill"));
    const strategy=select("slotStrategy","Wait allowed",[["both","Both"],["first","First"],["second","Second"],["fixed","Neither"]]);
    const stage=select("slotStage","Service date",[["second","Second stop"],["first","First stop"]]);
    const region=select("slotRegion","Recovered in",[["recovered","Entire pool"],["area",world.r.area]]);
    region.parentElement.hidden=!input.intake.national||world.r.area==="US";
    const note=one("p",null,"sub");
    const rows=one("div");
    extra.append(one("summary","Trace both dates for every recovered cohort"),rows);
    section.append(tools,note,matrix,detail,extra);
    function update(){
      const v=x.scenarios[strategy.value],k=stage.value,m=region.value;
      const days=v.service_days.map(z=>z.day);
      const summary=new Map(x.days.map(a=>[a.day,new Map()]));
      let placed=0;
      for(const z of v.timetable){
        const row=summary.get(z.arrival);
        row.set(z[k],(row.get(z[k])??0)+z[m]);placed+=z[m];
      }
      note.textContent=fmt(placed)+" recovered in one maximum allocation. Read across for one arrival date. "+
        "Read down to see competing cohorts. Darker cells show more arrivals using that date.";
      const columns=days.filter(date=>[...summary.values()].some(row=>row.get(date)));
      matrix.replaceChildren();rows.replaceChildren();detail.textContent="";
      extra.hidden=!placed;
      if(!placed)return;
      const peak=Math.max(...[...summary.values()].flatMap(row=>[...row.values()]));
      const totals=columns.map(date=>[...summary.values()].reduce((n,row)=>n+(row.get(date)??0),0));
      const data=[...summary].map(([arrival,counts])=>[shortDate(arrival),...columns.map(date=>{
        const n=counts.get(date)||0;
        return n?fmt(n):"·";
      }),fmt([...counts.values()].reduce((a,b)=>a+b,0))]);
      data.push(["Total",...totals.map(fmt),fmt(placed)]);
      const body=grid(matrix,["Arrival",...columns.map(shortDate),"Total"],data,"slotMatrix");
      for(const [i,[arrival,counts]] of [...summary].entries())columns.forEach((date,j)=>{
        const cell=body.rows[i].cells[j+1],n=counts.get(date)||0;
        if(n){
          const alpha=Math.sqrt(n/peak);
          cell.style.backgroundColor="rgba(13,86,77,"+alpha+")";
          cell.style.color=alpha>.59?"#fff":"#092a28";
        }
        cell.title=shortDate(arrival)+" → "+shortDate(date)+" · "+fmt(n)+" recovered";
      });
      const i=totals.indexOf(Math.max(...totals)),date=columns[i];
      const count=[...summary.values()].filter(row=>row.get(date)).length;
      detail.textContent="Peak among recovered arrivals · "+shortDate(date)+" · "+fmt(totals[i])+
        " slots across "+count+" arrival "+(count===1?"date":"dates")+". Other maximum allocations may shift this peak.";
      grid(rows,["Arrival","First","Second","Extra days","Recovered"],v.timetable.filter(z=>z[m]).map(z=>
        [shortDate(z.arrival),shortDate(z.first),shortDate(z.second),dayOf(z.second)-dayOf(z.arrival)-input.lag,fmt(z[m])]),"slotTimetable");
    }
    update();host.append(section);
  }
  function slotsSummary(x,input){
    const {totals:t,days,scenarios:s}=x,{both:v,fixed:f}=s,p=t.pool,a=t.area;
    const host=$("slotResult"),area=world.r.area,scope=input.intake.national?"US":area;
    host.hidden=false;
    const head=one("div",null,"row");
    const title=one("div",null,"fill");
    title.append(one("div",scope+" intake · "+shortDate(days[0].day)+" – "+shortDate(days.at(-1).day)+
      " · seed "+input.intake.seed,"kicker"),one("h2",fmt(v.recovered)+" of "+fmt(p.displaced)+" displaced arrivals fit"));
    head.append(title,action("Save this trial",()=>savedView.presentTiming("slot")));
    const cards=one("div",null,"card metrics");
    cards.id="slotCards";
    cards.append(statistic("Synthetic arrivals",p.arrivals,fmt(p.covered)+" had an intact booking"),
      statistic("Displaced",p.displaced,fmt(p.covered-p.displaced)+" bookings stay in place"),
      statistic("A route remains",v.reachable,fmt(v.geographic_loss)+" have no feasible pair"),
      statistic("Recovered",v.recovered,fmt(v.recovered-f.recovered)+" above the fixed schedule"));
    const areaText=one("p",area+" · "+fmt(a.arrivals)+" synthetic arrivals, "+fmt(a.covered)+" intact, "+fmt(a.displaced)+
      " displaced. Among all maximum allocations, "+range(v.area.lower,v.area.upper)+" displaced arrivals in "+area+" can recover.","timeNote");
    areaText.id="areaRange";
    host.replaceChildren(head,cards,areaText);
    const panels=one("div",null,"timeSplit"),left=one("section"),right=one("section");
    left.append(one("h3","Which waits change the maximum?"));
    grid(left,["Wait allowed","Reachable","Recovered",area+" range"],
      [["Neither",f],["First",s.first],["Second",s.second],["Both",v]].map(([label,result])=>[label,
        fmt(result.reachable),fmt(result.recovered),range(result.area.lower,result.area.upper)]),"slotArms");
    right.append(one("h3","What limits recovery?"),
      bar("No eligible journey",v.geographic_loss,p.displaced,"var(--clay)"),
      bar("No pair with room",v.no_room_path,p.displaced,"#b17229"),
      bar("Shared slots exhausted",v.competition_loss,p.displaced,"var(--navy)"),
      bar("Complete journey",v.recovered,p.displaced,"var(--green)"),
      one("p","The first two losses apply before competition. The third is the remaining shortfall when several cohorts need the same slots.","sub"));
    panels.append(left,right);host.append(panels);
    timetable(host,x,input);
    const proof=one("section",null,"timeInset"),cut=v.cut;
    proof.id="slotProof";
    proof.append(one("h3","Both waits · why the maximum is "+fmt(v.min_cut)),
      one("p","Every feasible allocation is bounded by one cut through the network. It counts "+fmt(cut.arrivals)+
        " arrivals, "+fmt(cut.funeral_room)+" first slots and "+fmt(cut.endpoint_room)+" second slots. The solver fills "+
        fmt(v.recovered)+" complete journeys and checks both stages against that bound."),
      one("p",fmt(v.graph.groups)+" distinct choice sets · "+fmt(v.graph.first_dates)+" first listing dates · "+
        fmt(v.graph.second_dates)+" second listing dates · "+fmt(v.graph.edges)+" links. The bound can have several explanations.","sub"));
    const byDay=one("details");
    byDay.append(one("summary","Inspect cohorts, daily use and the largest cut slots"));
    byDay.append(one("p","Annual synthetic US total "+fmt(t.annual_us)+", including "+fmt(t.annual_covered_us)+
      " with an intact pair. In "+area+" the corresponding totals are "+fmt(t.annual_area)+" and "+fmt(t.annual_covered_area)+"."));
    grid(byDay,["Arrival","In pool","Intact","Displaced","Reachable",area+" displaced",area+" reachable"],
      days.map((day,i)=>[shortDate(day.day),...[day.pool.arrivals,day.pool.covered,day.pool.displaced,
        v.cohorts[i].pool,day.area.displaced,v.cohorts[i].area].map(fmt)]),"slotCohorts");
    byDay.append(one("p","Slots consumed in one maximum allocation of displaced arrivals. Other maxima can shift work between dates.","sub"));
    grid(byDay,["Service day","First used","Second used","First in cut","Second in cut"],
      v.service_days.map(d=>[shortDate(d.day),...[d.first,d.second,d.first_cut,d.second_cut].map(fmt)]),"slotUsage");
    if(v.largest_cut_slots.length){
      const records=new Map();
      for(const site of [...L.homes,...L.ends])records.set(site[0],site);
      grid(byDay,["Date","Stage","Listing","Slots in cut","Released","Annual load"],
        v.largest_cut_slots.map(d=>[shortDate(d.day),d.stage==="homes"?"First":"Second",record(records.get(d.listing)),
          fmt(d.slots),fmt(d.released),fmt(d.annual)]),"slotCut");
    }
    proof.append(byDay);host.append(proof);
    if(x.replays.length>1){
      host.append(one("h3","Sensitivity to arrival dates and rounding"));
      grid(host,["Seed","Arrivals","Intact","Displaced","Fixed","Reachable","Recovered",area+" range"],
        x.replays.map(r=>[r.seed,...[r.arrivals,r.covered,r.displaced,r.fixed,r.reachable,r.recovered].map(fmt),
          range(r.area_low,r.area_high)]),"slotSeeds");
    }
    $("timingLabel").textContent=scope+" · "+fmt(v.recovered)+" of "+fmt(p.displaced)+" displaced arrivals recovered";
  }
  async function test(part){
    if(!ready()){message(part,"Apply the journey settings before running this test.",true);return}
    if(!$("timingForm").reportValidity()||part!=="time"&&!$("intakeForm").reportValidity()||
        part==="mix"&&!$("mixForm").reportValidity())return;
    const slots=part!=="time",w=world;
    activePart=part;
    clear(slots);
    const attempt=token;
    lock(part);
    const valid=()=>check(token===attempt&&world===w&&!pending,"The experiment changed.");
    const tick=async text=>{valid();message(part,text);await pause();valid()};
    try{
      const input=read(part),patch=input.roads?roadTest.report()?.patch:null;
      check(!input.roads||patch,"Reconnect roads.fdc and run Test roads for these exclusions first.");
      await tick("Checking service dates…");
      const c=appointments.prepare(w,input,patch);
      if(part==="mix"){
        const output=await serviceMix.analyze(c,patch,$("mixFile").files[0],tick,valid);
        valid();mixView.summary(output,input,grid);trial=output;
      }else if(slots){
        const output=await dailyRoom.analyze(c,input.intake,input.intake.replays,tick);
        valid();slotsSummary(output,input);allocation=output;
      }else{
        const output=await appointments.calendar(c,tick);
        valid();calendar=output;
        $("calendarResult").hidden=false;
        $("timeRange").max=c.days-1;
        annual();select(c.start,false);
      }
      message(part);
      const panel=$(slots?part+"Result":"calendarResult");
      panel.dataset.run=String(1+Number(panel.dataset.run||0));
      panel.scrollIntoView({block:"nearest"});
    }catch(e){
      if(token!==attempt)return;
      clear(slots);message(part,e.message,true);
    }finally{if(token===attempt)lock("")}
  }
  async function example(isMix=false){
    if(!ready())return;
    defaults();$("day").value=isMix?"2025-01-21":"2025-01-23";$("trigger").value="TMAX-3";expand("shock",true);
    if(isMix)$("arrival").value=$("day").value;
    await run({prefer:isMix?"420912010042":"550939603003"});
    if(!ready()||$("app").hidden)return;
    $("timingPanel").open=true;describe();await test(isMix?"mix":"time");
  }
  function init(){
    $("timingPanel").ontoggle=()=>{if($("timingPanel").open){describe();paint()}};
    $("timeMore").ontoggle=()=>{if($("timeMore").open)counties()};
    $("timeSearch").oninput=counties;
    $("timingExample").onclick=()=>example();
    $("mixExample").onclick=()=>example(true);
    $("mixForget").onclick=()=>{$("mixFile").value="";$("mixForm").dispatchEvent(new Event("input"))};
    $("timingReset").onclick=()=>{savedView.clear();reset();$("timingPanel").open=true};
    $("timeToRoads").onclick=()=>{$("impactPanel").open=true;$("impactPanel").scrollIntoView({block:"start"})};
    for(const [id,key] of [["timingForm","time"],["intakeForm","slot"],["mixForm","mix"]]){
      const form=$(id);
      form.onsubmit=e=>{e.preventDefault();test(key)};
      form.oninput=()=>{
        if(activePart===null||key==="mix")activePart=key;
        savedView.clear();clear(key!=="time");describe();
      };
      $(key+"Cancel").onclick=()=>{clear(key!=="time");message(key,"Canceled. No result was retained for this run.")};
      $(key+"Save").onclick=()=>savedView.presentTiming(key);
    }
    $("timeRange").oninput=e=>select(+e.target.value);
    $("timeChart").onclick=e=>{
      if(position&&calendar){
        const x=e.clientX-$("timeChart").getBoundingClientRect().left;
        select(Math.floor((x-position.left)/position.step));
      }
    };
    $("peakScheduled").onclick=()=>select(dayOf(calendar.result.peak.scheduled_lost));
    $("peakFlexible").onclick=()=>select(dayOf(calendar.result.peak.lost));
  }
  return {init,describe,clear,reset,canonical,snapshot,restore,center,paint,
    report:()=>calendar?.result,detail:()=>inspect,allocation:()=>allocation,trial:()=>trial};
})();
