// Local population experiment. An edit or cancellation removes all old results before any new work.
const roadTest=(()=>{
  const labelFor={intact:"No losses",listings:"Listings only",roads:"Roads only",combined:"Both",
    switched:"Changed pair",detour:"Same pair, longer",lost:"Lost coverage",unchanged:"Same trip length and stops",
    already_out:"Already outside",newly_exposed:"Lost independent backup",joint_only:"Only together"};
  const filters={all:"All changed centers",lost:"Lost with roads",joint_only:"Only together",
    newly_exposed:"Lost independent backup",switched:"Changed pair",detour:"Detour, same pair",
    fewer:"Fewer viable pairs",unchanged:"Choice unchanged",already_out:"Already outside"};
  const ink={lost:"#a53123",switched:"#006354",detour:"#344d8f",unchanged:"#a36200",already_out:"#6a667b"};
  const statuses={first_only:"First leg alone",second_only:"Second leg alone",either_leg:"Either leg alone",both_legs:"Both legs together"};
  const roles={homes:"Funeral listing",ends:"Second stop"};
  let token=0,running=false,result=null,current=null,rows=[],dots=[],page=0,saved=null,preferred=null;
  function status(text,error=false){
    $("impactStatus").classList.toggle("error",error);
    $("impactStatus").textContent=text;
  }
  function describe(){
    if(!world)return;
    $("impactRule").textContent=world.r.area+" · "+fmt(world.rows.length)+" centers · "+comparison.capture().text;
  }
  function lock(on){
    running=on;
    for(const id of ["impactRun","impactFile"])$(id).disabled=on;
    $("impactCancel").hidden=!on;
    $("impactPanel").setAttribute("aria-busy",String(on));
  }
  function clear(carry=null){
    token++;lock(false);
    timingView.clear();
    if($("allocationRoads").value==="closed")clearAllocation();
    if(!carry)$("allocationRoads").value="open";
    $("allocationChoice").hidden=$("allocationRoads").value==="open";
    saved=carry;preferred=carry?.code??null;result=current=null;rows=[];dots=[];page=0;
    recovery.note();
    $("impactLabel").textContent="Test a closure across the map";
    $("impactResult").hidden=true;
    for(const id of ["impactStats","impactCases","impactCenters","impactLedger","impactDetail"])$(id).replaceChildren();
    status(street.current()?"Graph connected. Run the test for these inputs.":"Choose roads.fdc from the same CURRENT directory.");
  }
  function stop(){
    if(!running)return;
    clear(snapshot());status("Calculation canceled. No results retained.");
  }
  function reset(){
    clear();$("impactWays").value="";$("impactPanel").open=false;
  }
  function disconnect(){
    clear(snapshot());$("impactFile").value="";
    status("The road file changed. Recheck the experiment before using its results.");
  }
  function canonical(data,level,area){
    if(data===null)return null;
    const ids=data?.ids,code=data?.code;
    check(Array.isArray(ids)&&ids.length&&ids.every((n,i)=>Number.isInteger(n)&&n>0&&n<4294967296&&(!i||n>ids[i-1]))
      &&typeof code==="string"&&L.points[level].some(p=>p[0]===code)
      &&["US",L.states[code.slice(0,2)],L.ct[level][code]||code.slice(0,5)].includes(area),
      "Invalid road exclusions or population center in the saved view.");
    return {ids,code};
  }
  function snapshot(){
    return result?{ids:result.patch.exclusions.map(row=>row.way),code:current.row.p[0]}:saved;
  }
  function restore(data){
    saved=data;preferred=data.code;
    $("impactPanel").open=true;$("impactWays").value=data.ids.join(", ");
    $("impactLabel").textContent="Saved exclusions · rerun required";
    status("Saved center "+data.code+". Choose roads.fdc and run Test roads to recompute.");
  }
  function parse(){
    const text=$("impactWays").value.trim();
    check(/^[1-9]\d*(?:(?:\s*,\s*|\s+)[1-9]\d*)*$/.test(text),"Enter positive whole way IDs separated by spaces or commas.");
    const ids=text.split(/[\s,]+/).map(Number);
    check(new Set(ids).size===ids.length&&ids.every(x=>x<4294967296),"Enter distinct way IDs below 4,294,967,296.");
    return ids.sort((a,b)=>a-b);
  }
  async function connect(file){
    const definition=snapshot(),origin=preferred??focus?.p[0];
    clear(definition);
    if(!file)return;
    const attempt=token;
    const active=()=>check(token===attempt,"Selection changed");
    lock(true);status("Verifying the local road file…");
    try{
      await street.attach(file,active);active();
      preferred=definition?.code??origin;
      status("Graph connected. Choose Test roads to check the selected ways.");
    }catch(e){
      if(token!==attempt)return;
      $("impactFile").value="";
      status("Choose roads.fdc from this CURRENT directory. "+e.message,true);
    }finally{if(token===attempt)lock(false)}
  }
  async function test(){
    if(!ready()){status("Apply your journey controls before running the road test.",true);return}
    const selected=preferred??current?.row.p[0],w=world,graph=street.current();
    if(!graph){status("Choose roads.fdc from this CURRENT directory first.");return}
    const definition=snapshot();
    clear(definition);lock(true);
    const attempt=token;
    const active=()=>check(attempt===token&&world===w&&graph===street.current()&&!pending,"The scenario changed.");
    try{
      const ids=parse();
      const next=await roadImpact.analyze(w,graph,ids,active,text=>{active();status(text)});
      active();result=next;
      render(selected);saved=preferred=null;
      timingView.describe();
      status("Checked "+fmt(w.rows.length)+" centers. Every road block used passed verification.");
      $("impactPanel").dataset.run=String(1+Number($("impactPanel").dataset.run||0));
      if(definition&&selected!==current.row.p[0])savedView.clear();
    }catch(e){
      if(token!==attempt)return;
      clear(definition);
      status("No road results. "+e.message,true);
    }finally{if(token===attempt)lock(false)}
  }
  function open(ids,code){
    clear();savedView.clear();
    $("impactWays").value=ids.join(", ");preferred=code;
    $("impactPanel").open=true;$("impactPanel").scrollIntoView({block:"start"});
    if(street.current())test();
    else status("Choose roads.fdc from CURRENT, then select Test roads.");
  }
  function fromTrace(ids){open(ids,focus.p[0])}
  const examplesByState={
    Florida:["120570140071",[10978146]],
    Joint:["120570141192",[10978146]],
    Ohio:["391650319073",[542874375,702324593]],
    Carolinas:["371190059261",[16676785]]
  };
  async function example(id){
    if(busy)return;
    defaults();
    const [code,ways]=examplesByState[id];
    if(id==="Joint"){
      expand("shock",true);
      manual.add("ov:8d48a802-d74a-4c2e-a385-9c8ad40c93a2");
    }
    await run({prefer:code});
    if(!$("app").hidden)open(ways,code);
  }
  function grid(host,headers,data,id){
    const node=one("div",null,"table impactTable"),t=table(headers);
    if(id)node.id=id;
    for(const fields of data){
      insert(t.body,fields);
      for(const cell of t.body.lastChild.cells)cell.dataset.field=headers[cell.cellIndex];
    }
    node.append(t.table);host.append(node);
  }
  const who=(h,j)=>[record(L.homes[h]),record(L.ends[j])];
  const pickRow=(k,v)=>k==="all"||v.effect===k||k==="newly_exposed"&&v.newly_exposed
    ||k==="joint_only"&&v.loss==="joint_only"||k==="fewer"&&v.combined.pairs<v.listings.pairs;
  function drawCases(){
    const t=result.totals,host=$("impactCases");
    $("impactStats").replaceChildren(
      statistic("Lose coverage after road loss",t.lost,fmt(t.joint_only)+" require both kinds of loss"),
      statistic("Lost independent backup",t.newly_exposed,"Still covered but dependent on a listing"),
      statistic("Changed pair",t.switched,fmt(t.fewer)+" have fewer options, including losses"),
      statistic("Same pair, longer",t.detour,fmt(t.longer)+" travel farther across all changes"));
    host.replaceChildren(one("p","All counts refer to residents except the number of pairs. The headline effects compare both losses with listing losses alone.","sub"));
    grid(host,["Experiment","In range","One listing can break it","Pairs"],roadImpact.cases.map(k=>[
      labelFor[k],fmt(t[k]),fmt(t[k+"_single"]),fmt(t[k+"_pairs"])]),"impactWorlds");
    host.append(one("p",fmt(t.intact-t.combined)+" lose every qualifying journey under the combined scenario. "+
      "The listing loss alone is sufficient for "+fmt(t.listings_only)+", the road loss alone for "+fmt(t.roads_only)+
      ", either loss independently for "+fmt(t.either_alone)+" and only the combination for "+fmt(t.joint_only)+
      ". Each resident appears in just one group."));
    if(t.lost)host.append(one("p","With listing suspensions fixed, which road change breaks the journey? "+
      Object.entries(statuses).map(([key,text])=>text+" "+fmt(t[key])).join(" · ")+".","sub"));
    host.append(one("p",fmt(t.one_left)+" fall from multiple pairs to one. "+fmt(t.unchanged)+
      " retain both stops at the original rounded distances. Paths can change at equal length.","sub"));
  }

  function backdrop(g,px,xy,w,h,k){
    // Draw the actual curved spans retained in the verified blocks. Only the
    // context layer is sampled. Missing background has no routing meaning.
    if(k<.003||!street.current())return;
    const {cache}=street.current(),seen=new Set(),layers=[new Path2D(),new Path2D(),new Path2D()];
    const stride=Math.max(1,Math.ceil(cache.size*8192/120000));
    for(const [key,b] of cache){
      const a=b.arcs;
      for(let i=0;i<b.n;i++){
        const [x,y]=px(xy(b.xy[i*2]/1e7,b.xy[i*2+1]/1e7));
        if(x< -30||x>w+30||y< -30||y>h+30)continue;
        for(let e=6*b.ptr[i];e<6*b.ptr[i+1];e+=6){
          const kind=(a[e+2]>>>16)&255,span=a[e+4],tail=a[e],other=cache.get(tail>>>13);
          if(!other||seen.has(span))continue;
          const level=kind===5||kind===7||kind===8?2:kind===3||kind===4||kind>=9?1:0;
          if(level===0&&(k<.012||span%stride!==0))continue;
          seen.add(span);
          const line=[street.at(other,tail)],path=layers[level];
          street.bends(b,e,line);
          for(let j=0;j<line.length;j++){
            const p=px(xy(...line[j]));
            if(j)path.lineTo(...p);else path.moveTo(...p);
          }
          path.lineTo(x,y);
        }
      }
    }
    layers.forEach((path,i)=>{
      g.strokeStyle=["#d8d8c9","#b1c1b3","#bba67e"][i];g.lineWidth=[.55,.9,1.45][i];g.stroke(path);
    });
  }
  function roadLabels(g,roads,px,xy,w,h){
    const seen=new Set(),taken=[];
    const width=106,height=20;
    for(const {id,line} of roads){
      if(seen.has(id)||seen.size>=6)continue;
      const [a,b]=px(xy(...line[Math.floor(line.length/2)]));
      const x=a+width+23<w?a+18:a-width-18,y=b>height+35?b-height-25:b+25;
      if(x<3||y<3||y+height>h||taken.some(([u,v])=>Math.abs(u-x)<width+4&&Math.abs(v-y)<height+4))continue;
      seen.add(id);taken.push([x,y]);
      g.strokeStyle=g.fillStyle="#562773";g.lineWidth=1.4;
      g.beginPath();g.moveTo(a,b);g.lineTo(x+width/2,y+height/2);g.stroke();
      g.fillRect(x,y,width,height);
      g.fillStyle="#fff";g.font="600 11px system-ui";g.textAlign="center";g.fillText("Way "+id,x+width/2,y+14);
    }
  }
  function paint(){
    if(!result||!current||!$("impactPanel").open||$("impactResult").hidden)return;
    const {w,h,g}=frame("impactMap"),f=bounds(),roads=result.patch.lines;
    const origin=roads[0].line[0],cos=Math.cos(origin[0]*rad);
    const xy=(lat,lon)=>[R*rad*((lon-origin[1]+540)%360-180)*cos,R*rad*(origin[0]-lat)];
    const geo=row=>xy(row.p[2],row.p[3]);
    for(const {line} of roads)for(const p of line)f.grow(...xy(...p));
    for(const {row} of rows)f.grow(...geo(row));
    f.grow(-180,-180);f.grow(180,180);
    const {k,cx,cy}=f.fit(w,h,32);
    const px=([x,y])=>[cx+x*k,cy+y*k];
    const inside=([x,y])=>x>=0&&y>=0&&x<=w&&y<=h;
    g.fillStyle="#d9e9e8";g.fillRect(0,0,w,h);
    g.lineJoin="round";g.lineCap="round";
    const visible=new Set(rows.map(v=>v.row.county));
    // Clip in screen coordinates. Include adjacent county outlines and quiet
    // center marks for context even when the selected view is one county.
    const labels=[];
    for(const [key,lines] of Object.entries(L.outlines)){
      let left=Infinity,top=Infinity,right=-Infinity,bottom=-Infinity;
      const path=new Path2D();
      for(const line of lines){
        let last;
        for(let i=0;i<line.length;i+=2){
          const [x,y]=px(xy(line[i+1]/1000,line[i]/1000));
          left=Math.min(left,x);top=Math.min(top,y);right=Math.max(x,right);bottom=Math.max(y,bottom);
          if(!i||Math.abs(x-last)>Math.PI*R*cos*k)path.moveTo(x,y);
          else path.lineTo(x,y);
          last=x;
        }
        path.closePath();
      }
      if(left>w||right<0||top>h||bottom<0)continue;
      g.fillStyle=visible.has(key)?"#fbf8eb":"#e8eee6";g.fill(path,"evenodd");
      g.lineWidth=1;g.strokeStyle="#92a99a";g.stroke(path);
      if(visible.has(key)&&right-left>105&&bottom-top>36){
        labels.push([L.counties[key].name,(left+right)/2,(top+bottom)/2]);
      }
    }
    backdrop(g,px,xy,w,h,k);
    g.fillStyle="#788f8975";
    for(const row of world.rows){
      if(!visible.has(row.county))continue;
      const p=px(geo(row));
      if(inside(p))g.fillRect(p[0]-1,p[1]-1,2,2);
    }
    g.font="600 11px system-ui";g.textAlign="center";g.fillStyle="#455e54";
    for(const [name,x,y] of labels){
      const pad=g.measureText(name).width/2+6;
      if(x>=pad&&x<=w-pad&&y>16&&y<h-24)g.fillText(name,x,y);
    }
    dots=[];
    for(const v of rows){
      const [a,b]=px(geo(v.row)),size=Math.min(7,2.5+Math.sqrt(v.row.p[1])/18);
      g.beginPath();g.arc(a,b,size,0,2*Math.PI);g.fillStyle=ink[v.effect];g.fill();
      g.lineWidth=1;g.strokeStyle="white";g.stroke();
      dots.push({a,b,v});
    }
    for(const {line} of roads){
      g.beginPath();
      line.forEach((p,i)=>{const q=px(xy(...p));if(i)g.lineTo(...q);else g.moveTo(...q)});
      g.strokeStyle="#fff";g.lineWidth=7;g.stroke();g.strokeStyle="#5c2676";g.lineWidth=4;g.stroke();
      g.fillStyle="#5c2676";g.beginPath();g.arc(...px(xy(...line[0])),2,0,2*Math.PI);g.fill();
    }
    roadLabels(g,roads,px,xy,w,h);
    const selected=px(geo(current.row));
    if(inside(selected)){
      g.beginPath();g.arc(...selected,10,0,2*Math.PI);g.strokeStyle="#fff";g.lineWidth=5;g.stroke();
      g.strokeStyle="#142f34";g.lineWidth=2;g.stroke();
    }
    const scale=10**Math.floor(Math.log10(96/k)),size=([5,2,1].find(q=>q*k*scale<=96)||1)*scale;
    g.fillStyle="#fffefaed";g.fillRect(7,h-31,118,25);
    g.strokeStyle=g.fillStyle="#173739";g.lineWidth=2;g.beginPath();g.moveTo(14,h-10);g.lineTo(14+size*k,h-10);g.stroke();
    g.textAlign="left";g.fillText("≈ "+(size>=1000?fmt(size/1000)+" km":fmt(size)+" m"),14,h-16);
  }
  function pointAt(e){
    const [x,y]=point(e);
    let best=null,distance=13;
    for(const dot of dots){
      const gap=Math.hypot(x-dot.a,y-dot.b);
      if(gap<distance){best=dot.v;distance=gap}
    }
    return best;
  }
  function showRows(){
    const limit=50,start=limit*page;
    const host=$("impactCenters");host.replaceChildren();
    const data=rows.slice(start,start+limit).map(v=>{
      const chip=action(v.row.p[0],()=>select(v));
      chip.setAttribute("aria-pressed",String(v.row===current.row));
      return [chip,fmt(v.row.p[1]),labelFor[v.effect]+(v.newly_exposed?" · backup lost":""),
        fmt(v.listings.pairs)+" → "+fmt(v.combined.pairs)];
    });
    if(data.length)grid(host,["GEOID","Residents","Effect","Pairs"],data);
    else host.append(one("p","No changed center matches. Try a different filter or inspect the main selection.","sub"));
    $("impactPages").hidden=rows.length<=limit;
    $("impactRange").textContent=fmt(start+1)+"–"+fmt(start+data.length)+" of "+fmt(rows.length);
    $("impactPrev").disabled=page===0;$("impactNext").disabled=start+data.length>=rows.length;
  }
  function filter(keep=false){
    const key=$("impactFilter").value,county=$("impactCounty").value,search=$("impactSearch").value.trim();
    rows=result.changed.filter(v=>(!county||v.row.county===county)&&pickRow(key,v)&&v.row.p[0].includes(search))
      .sort((a,b)=>b.row.p[1]-a.row.p[1]||a.row.p[0].localeCompare(b.row.p[0]));
    $("impactCaption").textContent=fmt(rows.length)+" of "+fmt(result.changed.length)+" changed centers · "+
      fmt(rows.reduce((n,v)=>n+v.row.p[1],0))+" residents shown. Select a dot or GEOID. Filters affect this map and list only. Faint roads are a local sample.";
    page=0;
    if(!keep&&rows.length&&!rows.some(v=>v.row===current.row)){
      current=rows[0];detail();savedView.clear();
    }
    showRows();paint();
  }
  function select(v,scroll=true){
    if(!result||!ready())return;
    current=v;savedView.clear();
    const i=rows.findIndex(r=>r.row===v.row);
    if(i>=0)page=Math.floor(i/50);
    detail();showRows();paint();
    if(scroll)$("impactDetail").scrollIntoView({block:"nearest"});
  }

  function detail(){
    const v=current,host=$("impactDetail"),code=v.row.p[0],witness=roadImpact.witness(world,v,result.patch);
    host.replaceChildren(one("div",fmt(v.row.p[1])+" residents · "+place(v.row.county),"kicker"),
      one("h3",code+" · "+labelFor[v.effect]));
    if(v.loss==="joint_only")host.append(one("p","Neither loss alone breaks this journey. Together they remove every pair.","callout"));
    if(v.road_stage)host.append(one("p",statuses[v.road_stage]+" can exhaust the remaining options.","sub"));
    if(v.newly_exposed)host.append(one("p","No listing was essential before the road change. Now at least one is required for every pair.","callout"));
    if(!v.newly_exposed&&v.combined.single)host.append(one("p",v.combined.first===1?
      (v.combined.singleEnd?"Only one pair survives.":"Every pair uses the same funeral listing."):"All remaining pairs use the same second stop.","sub"));
    grid(host,["Experiment","Pairs","Funeral listing","Second stop","Metres"],roadImpact.cases.map(k=>{
      const {pairs,p}=v[k];
      return [labelFor[k],fmt(pairs),...(p?[...who(p[0],p[2]),fmt(total(p))]:["—","—","—"])];
    }),"impactChoices");
    function mapPair(replacement){
      if(!ready())return;
      choose(v.row);
      showRoute(v.listings.p||v.intact.p);
      street.inspect(result.patch.exclusions.map(row=>row.way),replacement);
    }
    const line=one("div",null,"row");
    if(v.intact.p)line.append(action(v.listings.p?"Check the original route":"Trace intact pair",()=>mapPair(null)));
    if(v.combined.p)line.append(action("Map selected alternative",()=>mapPair(v.combined.p),"primary"));
    line.append(action("Open in main map",()=>choose(v.row,true)));
    host.append(line);
    const p=v.listings.p,q=v.combined.p;
    if(p&&q){
      const change=total(q)-total(p);
      host.append(one("p","First leg "+fmt(p[1])+" → "+fmt(q[1])+" m · second leg "+fmt(p[3])+" → "+fmt(q[3])+
        " m · "+(change===0?"same total":fmt(Math.abs(change))+" m "+(change<0?"shorter":"longer"))+".","sub"));
    }
    if(!witness.best.length)return;
    host.append(one("p",fmt(witness.best.length)+" first stops still work. "+fmt(witness.pairs.length)+
      (witness.pairs.length===1?" journey fits":" journeys fit")+" without reusing any listing."));
    const offers=one("details");
    offers.append(one("summary","Best remaining journey at each first stop · "+fmt(witness.best.length)),
      one("p","Distances in metres. Select a total to trace its actual road geometry under these exclusions.","sub"));
    grid(offers,["Funeral listing","Second stop","First","Next","Total","Pairs"],witness.best.map(({p,choices})=>[
      ...who(p[0],p[2]),fmt(p[1]),fmt(p[3]),action(fmt(total(p)),()=>mapPair(p)),fmt(choices)]),"impactOffers");
    const proof=one("details");
    proof.append(one("summary","Independent pairs and one minimum removal set · "+fmt(witness.cut.length)));
    grid(proof,["Funeral listing","Second stop","Metres"],witness.pairs.map(p=>[
      ...who(p[0],p[2]),action(fmt(total(p)),()=>mapPair(p))]),"impactIndependent");
    proof.append(one("p","Removing every marker below breaks all remaining pairs. Several IDs can describe one physical site.","sub"));
    const list=one("ul");
    for(const marker of witness.cut){const li=one("li");li.append(record(marker));list.append(li)}
    proof.append(list);host.append(offers,proof);
  }
  async function addLoss(id){
    if(!ready()||manual.has(id))return;
    const ids=result.patch.exclusions.map(v=>v.way),code=current.row.p[0];
    manual.add(id);expand("shock",true);
    await run({prefer:code});
    if(!$("app").hidden)open(ids,code);
  }
  function ledger(){
    const host=$("impactLedger"),t=result.totals;
    host.replaceChildren();
    function panel(id,title,caption){
      const box=one("details");
      box.id=id;box.append(one("summary",title),one("p",caption,"sub"));host.append(box);
      return box;
    }
    const count=Object.values(result.dependencies).reduce((n,v)=>n+v.length,0);
    const dependencies=panel("impactDependencies","Which listing losses matter more now? · "+fmt(count),
      "Test each marker separately after the current listing suspensions. Before and after count residents who need that ID for every pair. "+
      "Overlap means the road loss already removes their last option. Only together counts new dependence on that ID. A resident can rely on both stops.");
    if(!count)dependencies.append(one("p","No origin gains or loses a necessary listing."));
    const movement=panel("impactMovement","How do assignments move?",
      "Compare with listings alone. Departures include residents who lose coverage. Arrivals and departures count new or former choices, with no assumption about actual demand or available room.");
    let moved=0;
    for(const [key,title] of Object.entries(roles)){
      const rows=result.dependencies[key];
      if(rows.length)grid(dependencies,[title,"Before","Overlap","After","Only together","Add loss"],
        rows.map(v=>[record(L[key][v.key]),fmt(v.before),fmt(v.overlap),fmt(v.after),fmt(v.joint_only),
          action("Test",()=>addLoss(L[key][v.key][0]))]),"dependency-"+key);
      const flows=result.movements[key];moved+=flows.length;
      if(flows.length)grid(movement,[title,"County","Arrive","Leave","Lost","Net"],
        flows.map(v=>[record(L[key][v.key]),place(L[key][v.key][3]),fmt(v.arrived),fmt(v.left),fmt(v.lost),
          (v.net>0?"+":"")+fmt(v.net)]),"movement-"+key);
    }
    if(!moved)movement.append(one("p","The selected assignments stay in place."));
    const counties=panel("impactByCounty","Which origin counties change?",
      "Count each resident at the origin. Select a county to filter the changed centers above. Totals still cover the full area.");
    const byCounty=[...new Set(result.changed.map(v=>v.row.county))].map(k=>[k,result.counties.get(k)]);
    byCounty.sort((a,b)=>b[1].lost-a[1].lost||b[1].fewer-a[1].fewer||a[0].localeCompare(b[0]));
    if(!byCounty.length)counties.append(one("p","No center meets the change definition."));
    else grid(counties,["Origin","Before","Lost","Only together","Switched","Detour","Fewer pairs","Backup lost"],byCounty.map(([k,v])=>[
      action(place(k),()=>{
        $("impactCounty").value=k;$("impactFilter").value="all";$("impactSearch").value="";filter();
        $("impactFilters").scrollIntoView({block:"start"});
      }),...[v.listings,v.lost,v.joint_only,v.switched,v.detour,v.fewer,v.newly_exposed].map(fmt)]),"impactByOrigin");
    const travel=panel("impactWeights","Distance changes and "+world.r.year+" resident death weights",
      "Among those still covered, "+fmt(t.longer)+" have a longer trip, "+fmt(t.shorter)+" a shorter one and "+fmt(t.equal)+
      " the same length. A different first stop can shorten the second leg. Distance totals give each resident the trip from their center.");
    travel.append(one("p","Additional resident-metres "+fmt(t.extra_resident_m)+" · saved resident-metres "+fmt(t.saved_resident_m)+"."));
    grid(travel,["Residents","Proportional","Lower","Upper"],Object.entries(result.weights).map(([key,v])=>[
      key==="combined"?"Remain in range":labelFor[key],fmt(v.proportional),fmt(v.lower),fmt(v.upper)]),"impactDeathTable");
    travel.append(one("p","Estimates spread all resident deaths across each county by population. Bounds allow the entire county weight at any one center. "+
      "These are sensitivity weights across all causes and dispositions. They do not predict deaths, volume or service use.","sub"));
    const {exclusions,search}=result.patch;
    const audit=panel("impactAudit","Which roads and trips were checked? · "+fmt(exclusions.length)+(exclusions.length===1?" way":" ways"),
      "Lengths count each mapped span once even if both directions are present. A way can have several disconnected parts. The test keeps the original approach points and distances.");
    grid(audit,["OSM way","Road class","Arcs","Spans","Metres"],exclusions.map(v=>[
      String(v.way),v.classes.join(", ").replaceAll("_"," "),fmt(v.arcs),fmt(v.spans),fmt(v.length_um/1e6)]),"impactWaysTable");
    grid(audit,["Leg","Possible trips","Additional ties","Changed origin rows"],["first","second"].map(k=>[
      k==="first"?"First":"Second",fmt(search[k].possible),fmt(search[k].ties),fmt(search[k].changed_rows)]));
    audit.append(one("p","Checked candidate legs nationwide and counted residents only in the selected area. Only trips that can cross a removed arc need a new shortest path. "+
      "A changed center differs in pair count, viable first stops, reliance, selected stops or their rounded distances with or without listing suspensions. "+
      "A different road at the same length can go unmarked.","sub"));
  }

  function render(code){
    const {totals:t,changed}=result;
    $("impactLabel").textContent=fmt(t.intact-t.combined)+" lose coverage in all · "+fmt(t.lost)+" after adding road loss · "+fmt(t.newly_exposed)+" lose a backup";
    const selected=world.stats.byCode.get(code);
    const heaviest=changed.reduce((best,v)=>!best||v.row.p[1]>best.row.p[1]?v:best,null);
    current=selected?result.inspect(selected):heaviest||result.inspect(focus);
    const keys=[...new Set(changed.map(v=>v.row.county))].sort((a,b)=>place(a).localeCompare(place(b)));
    selectOptions($("impactCounty"),[["","All changed counties"],...keys.map(k=>[k,place(k)])]);
    selectOptions($("impactFilter"),Object.entries(filters));$("impactSearch").value="";
    const legend=$("impactLegend");legend.replaceChildren();
    for(const [key,color] of [...Object.entries(ink),["way","#5c2676"]]){
      const chip=one("span"),dot=one("i");dot.style.setProperty("--c",color);
      chip.append(dot,key==="way"?"Excluded road":labelFor[key]);legend.append(chip);
    }
    drawCases();detail();ledger();
    $("allocationChoice").hidden=false;recovery.note();
    $("impactResult").hidden=false;
    filter(true);
  }
  function init(){
    $("impactPanel").ontoggle=paint;
    $("impactCancel").onclick=stop;
    $("impactClear").onclick=()=>{savedView.clear();clear();$("impactWays").value=""};
    $("impactWays").oninput=()=>{savedView.clear();clear()};
    $("impactFile").onchange=e=>connect(e.target.files[0]);
    $("impactRun").onclick=test;
    $("impactSave").onclick=savedView.present;
    $("impactRoom").onclick=()=>{
      if(!ready()||!result)return;
      if($("allocationRoads").value!=="closed")savedView.clear();
      $("capacity").open=true;$("allocationRoads").value="closed";recovery.note();
      $("capacity").scrollIntoView({block:"start"});recovery.explore();
    };
    $("impactHere").onclick=()=>select(result.inspect(focus));
    for(const key of Object.keys(examplesByState))$("impact"+key).onclick=()=>example(key);
    for(const key of ["impactFilter","impactCounty"])$(key).onchange=()=>filter();
    $("impactSearch").oninput=()=>filter();
    $("impactPrev").onclick=()=>{page--;showRows()};
    $("impactNext").onclick=()=>{page++;showRows()};
    $("impactMap").onclick=e=>{const v=pointAt(e);if(v)select(v)};
    $("impactMap").onpointermove=e=>{
      const v=pointAt(e);
      $("impactMap").title=v?v.row.p[0]+" · "+fmt(v.row.p[1])+" residents · "+labelFor[v.effect]:"";
    };
  }
  return {init,clear,stop,reset,disconnect,describe,paint,snapshot,restore,canonical,fromTrace,report:()=>result};
})();
