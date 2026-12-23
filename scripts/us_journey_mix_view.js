// Mixed-service controls and results inside the existing calendar.
const mixView=(()=>{
  const kinds=["cremation","cemetery"],titles=["Cremation","Cemetery"];
  const interval=(a,b)=>a===b?fmt(a):fmt(a)+"–"+fmt(b);
  const maximum=v=>interval(v.recovered,v.upper);
  const cremation=k=>L.method.ends.slice(0,3).includes(k);
  const cemetery=k=>L.method.ends.slice(3).includes(k);
  const name=k=>[...$("end").options].find(o=>o.value===k)?.text;
  const percent=n=>fmt(n/10)+"%";
  const all=v=>[v.total,v.cremation,v.cemetery,v.unassigned].map(fmt);
  const valid=(n,min)=>Number.isInteger(n)&&min<=n&&n<=1000;
  function canonical(m,r){
    const {cremation:a,cemetery:b,shift,remainder}=m??{};
    check(cremation(a)&&cemetery(b)&&[a,b].includes(r.end)&&valid(shift,-1000)&&valid(remainder,0),
      "Choose one inventory per service and check the shares per 1,000.");
    return {cremation:a,cemetery:b,shift,remainder};
  }
  function read(r){
    const k=$("mixOther").value;
    return canonical({cremation:cremation(r.end)?r.end:k,cemetery:cemetery(r.end)?r.end:k,
      shift:$("mixShift").valueAsNumber,remainder:$("mixRemainder").valueAsNumber},r);
  }
  function describe(r,restore=null){
    const other=$("mixOther"),primary=cremation(r.end);
    if(other.dataset.primary!==r.end||restore){
      const prior=other.value;
      const options=L.method.ends.filter(primary?cemetery:cremation);
      selectOptions(other,options.map(k=>[k,name(k)]));
      other.value=restore?(primary?restore.cemetery:restore.cremation):options.includes(prior)?prior:
        primary?"ov_cemetery":"ov_explicit";
      other.dataset.primary=r.end;
    }
    if(restore){
      $("mixShift").value=restore.shift;
      $("mixRemainder").value=restore.remainder;
    }
    $("mixSource").textContent=L.disposition.citation+" "+L.disposition.basis;
    const a=$("mixShift").valueAsNumber,b=$("mixRemainder").valueAsNumber;
    let text="On map · "+name(r.end)+". Use the 2020 state shares as a historical scenario for "+r.year+" resident estimates.";
    if(valid(a,-1000)&&valid(b,0)){
      const state=r.area==="US"?"WI":r.county?L.counties[r.county].state:r.area;
      const original=L.disposition.per_thousand[state],rate=Math.max(0,Math.min(1000,original+a));
      text+=" "+state+" example · "+percent(original)+" becomes "+percent(rate)+" for cremation. "+
        percent(b)+" of the remainder goes to a cemetery. The rest stays unassigned.";
    }
    $("mixInputs").textContent=text;
  }
  function reset(){
    $("mixForm").reset();$("mixFileHelp").open=false;
    $("mixOther").dataset.primary="";$("mixOther").replaceChildren();
  }
  function distribution(x,area,host,grid){
    const {days,states,annual}=x.distribution;
    const source=one("details");
    source.append(one("summary","Historical shares, assumptions and all 51 state rows"),
      one("p",L.disposition.citation+" "+L.disposition.basis),
      one("p","Each annual count comes from resident estimates. The intake columns count only arrivals in the selected pool. "+
        "Unassigned arrivals are outside both services and stay in the denominator.","sub"));
    grid(source,["Annual","All","Cremation","Cemetery","Unassigned"],
      [["US",...all(annual.us)],...(area==="US"?[]:[[area,...all(annual.area)]])],"mixAnnual");
    const rows=grid(source,["State","Counties","2020 share","Assumed","Annual","In pool","Cremation","Cemetery","Unassigned"],
      states.map(d=>[d.state,fmt(d.counties),percent(d.historical),percent(d.assumed),fmt(d.annual.total),...all(d.pool)]),"mixStates");
    for(const [i,s] of states.entries()){
      if(s.state===area||s.state===L.counties[area]?.state)rows.rows[i].className="picked";
    }
    const dates=one("details");
    dates.append(one("summary","Arrivals and disrupted bookings by date"),
      one("p","Pool totals and the subset in "+area+". These dates refer to arrivals, before either stop.","sub"));
    grid(dates,["Date","All","Cremation","Cemetery","Unassigned",area+" arrivals",area+" unassigned"],
      days.map(d=>[shortDate(d.day),...all(d.pool),fmt(d.area.total),fmt(d.area.unassigned)]),"mixDays");
    for(const [i,k] of kinds.entries()){
      dates.append(one("h3",titles[i]));
      grid(dates,["Date","In pool","Intact","Unchanged","Displaced",area+" intact",area+" displaced"],
        x.services[k].days.map(({day,pool:p,area:a})=>[shortDate(day),...[p.arrivals,p.covered,p.covered-p.displaced,
          p.displaced,a.covered,a.displaced].map(fmt)]),"mixDays"+i);
    }
    host.append(dates,source);
  }
  function calendar(x,area,host,grid){
    const section=one("details");
    section.append(one("summary","Inspect the two schedules and shared funeral dates"),
      one("p","Each row groups identical service dates. A listing and date can serve both groups only within its single allowance. "+
        "The examples show up to twelve shared first stops, highest use first.","sub"));
    const menu=one("select"),label=one("label","Schedule","compact"),body=one("div");
    menu.id="mixCalendar";
    selectOptions(menu,[["both","With waiting"],["fixed","Fixed dates"]]);
    label.append(menu);section.append(label,body);
    function paint(){
      body.replaceChildren();
      const v=x[menu.value];
      body.append(one("h3",fmt(v.shared_dates)+" funeral listing dates used by both services"));
      if(v.shared.length){
        const homes=new Map(L.homes.map(row=>[row[0],row]));
        grid(body,["Date","Funeral listing","Cremation","Cemetery","Total used","Room","Released"],
          v.shared.map(s=>[shortDate(s.day),record(homes.get(s.listing)),...[s.cremation,s.cemetery,
            s.cremation+s.cemetery,s.slots,s.released].map(fmt)]),"mixShared");
      }
      body.append(one("h3",fmt(v.recovered)+" completed journeys in this schedule"));
      if(v.timetable.length)grid(body,["Arrival","First","Second","Service","Recovered",area+" recovered"],
        v.timetable.map(d=>[shortDate(d.arrival),shortDate(d.first),shortDate(d.second),titles[kinds.indexOf(d.kind)],
          fmt(d.recovered),fmt(d.area)]),"mixTimetable");
    }
    menu.onchange=paint;paint();host.append(section);
  }
  function stripe(host,total,segments){
    const bar=one("div",null,"mixBar"),legend=one("div",null,"legend");
    bar.setAttribute("aria-hidden","true");
    for(const [name,n,color] of segments){
      const swatch=one("i"),label=one("span");
      swatch.style.background=color;label.append(swatch,fmt(n)+" "+name);legend.append(label);
      if(!n)continue;
      const piece=one("i");
      piece.style.width=100*n/total+"%";piece.style.background=color;
      bar.append(piece);
    }
    host.append(bar,legend);
  }
  function summary(x,input,grid){
    const {distribution:d,both:v,fixed:f}=x,scope=world.r.area,pool=input.intake.national?"US":scope;
    const total=k=>kinds.reduce((n,key)=>n+x.services[key].totals.pool[k],0);
    const displaced=total("displaced"),host=$("mixResult"),head=one("div",null,"row"),title=one("div",null,"fill");
    host.hidden=false;
    title.append(one("div",pool+" intake · "+shortDate(d.days[0].day)+" – "+shortDate(d.days.at(-1).day)+
      " · seed "+input.intake.seed,"kicker"),
      one("h2",displaced?fmt(v.recovered)+" of "+fmt(displaced)+" displaced arrivals fit this schedule":"No intact bookings disrupted"));
    head.append(title,action("Save this trial",()=>savedView.presentTiming("mix")));
    const cards=one("div",null,"card metrics");
    cards.id="mixCards";
    cards.append(statistic("Recovered together",maximum(v),v.gap?"A feasible count and an upper bound":"Verified maximum"),
      statistic("Fixed dates",maximum(f),interval(...x.waiting_gain)+" gained by allowing waits"),
      statistic("Counted separately",v.alone,interval(...x.separate_overcount)+" above joint recovery"),
      statistic("Still displaced",interval(displaced-v.upper,displaced-v.recovered),"After sharing funeral appointments"));
    const proof=one("p",null,"timeNote");
    proof.id="mixBound";
    proof.textContent=(v.gap?"The schedule fits "+fmt(v.recovered)+". At most "+fmt(v.gap)+" more could fit. ":
      "The schedule and upper bound agree. ")+(x.verification==="split"?
      (v.method==="fixed"?"Keeping the fixed schedule fit more than splitting the wider window again. ":
      "Room was split by demand pressure. "):
      "Checked both schedules and every possible journey against the "+(x.verification==="file"?"local report. ":"winter example. "))+
      "The service and area counts below describe one allocation. Other schedules can change who recovers.";
    host.replaceChildren(head,cards,proof);
    const panels=one("div",null,"timeSplit"),left=one("section",null,"mixRule"),right=one("section",null,"mixRule");
    panels.id="mixBreakdown";
    const band=(section,label,n)=>{const row=one("div",null,"row");row.append(one("h3",label),one("b",fmt(n)));section.append(row)};
    band(left,"Synthetic arrivals",d.pool.total);
    stripe(left,d.pool.total,[["cremation",d.pool.cremation,"var(--navy)"],["cemetery",d.pool.cemetery,"var(--green)"],
      ["unassigned",d.pool.unassigned,"#847966"]]);
    left.append(one("p",fmt(total("outside"))+" assigned arrivals lacked an intact pair. "+fmt(total("unchanged"))+
      " bookings stay in place. The remaining "+fmt(displaced)+" need new appointments.","sub"));
    band(right,"Displaced arrivals",displaced);
    const lost=k=>kinds.reduce((n,key)=>n+v.services[key][k],0);
    stripe(right,displaced,[["recovered",v.recovered,"var(--green)"],["no route or date",lost("geographic_loss"),"var(--clay)"],
      ["no pair with room",lost("no_room_path"),"#b17229"],["lost to competition",lost("contested"),"var(--navy)"]]);
    right.append(one("p","A feasible pair needs both roads, eligible dates and room at both stops. Competition counts the remaining shortfall in this schedule.","sub"));
    panels.append(left,right);host.append(panels);
    host.append(one("h3","Where the two services differ"));
    grid(host,["Service","Intact","Unchanged","Displaced","No route or date","No room","Competition","Recovered","Lost"],
      kinds.map((k,i)=>{
        const p=x.services[k].totals.pool,b=v.services[k];
        return [titles[i],...[p.covered,p.unchanged,p.displaced,b.geographic_loss,b.no_room_path,b.contested,b.recovered,b.lost].map(fmt)];
      }),"mixServices");
    const area=one("p",scope+" · "+fmt(d.area.total)+" arrivals, "+fmt(d.area.unassigned)+" unassigned. "+
      kinds.map((k,i)=>titles[i]+" recovered "+fmt(v.services[k].area)+" of "+
        fmt(x.services[k].totals.area.displaced)+" displaced").join(". ")+".","sub");
    area.id="mixArea";host.append(area);
    const comparison=one("section",null,"timeInset");
    comparison.append(one("h3","How much does sharing the first stop matter?"),
      one("p","Separate tests let each service use all the room. Allowing a switch shares the room but lets a journey change service. "+
        "The last column respects both limits.","sub"));
    grid(comparison,["Dates","Separate tests","Allow a switch","Split by pressure","Keep the service"],
      [["Fixed",f],["With waiting",v]].map(([label,s])=>[label,fmt(s.alone),fmt(s.switching),fmt(s.reserved),maximum(s)]),"mixBounds");
    comparison.append(one("p",fmt(v.groups)+" groups with distinct choices · "+fmt(v.first_slots)+" first listing dates · "+
      fmt(v.second_slots)+" second listing dates · "+fmt(v.legs)+" possible legs.","sub"));
    host.append(comparison);
    if(x.replays.length>1){
      host.append(one("h3","Sensitivity to arrival dates and service assignments"),
        one("p","Only the first seed can use an embedded or imported allocation. Every seed has its own checked bounds.","sub"));
      grid(host,["Seed","Arrivals","Cremation","Cemetery","Unassigned","Displaced","Fixed","With waiting",scope+" in schedule"],
        x.replays.map(s=>[s.seed,...all(s),fmt(s.displaced),interval(s.fixed,s.fixed_upper),interval(s.recovered,s.upper),
          fmt(s.area_recovered)]),"mixSeeds");
    }
    calendar(x,scope,host,grid);
    distribution(x,scope,host,grid);
    $("timingLabel").textContent=pool+" · two services · "+maximum(v)+" of "+fmt(displaced)+" displaced arrivals recovered";
  }
  return {canonical,read,describe,reset,summary};
})();
