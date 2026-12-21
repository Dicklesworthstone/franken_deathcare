// Circles remove listing points only. The two exposures below are separate events.
const circleRisk=(()=>{
  const radii=[0,100,250,1000,5000,10000,25000],ceiling=radii.at(-1)+1;
  const metres=m=>fmt(m)+" m";
  const metric=key=>key==="radiusLoss"||key==="radiusExtra";
  const radius=()=>+$("reachRadius").value;
  function distance([lat,lon],[y,x]){
    let gap=x-lon;
    if(gap>180)gap-=360;
    if(gap< -180)gap+=360;
    if(lat===y&&(gap===0||Math.abs(lat)===90))return 0;
    const h=Math.sin((y-lat)*rad/2)**2+Math.cos(lat*rad)*Math.cos(y*rad)*Math.sin(gap*rad/2)**2;
    return Math.ceil(2*R*Math.asin(Math.sqrt(Math.min(1,h))));
  }
  function anchor(){
    const id=$("dropAt").value;
    if(!id)return null;
    return L.homes.find(s=>s[0]===id)??L.ends.find(s=>s[0]===id);
  }
  function controls(){
    const item=anchor(),invalid=!!$("dropAt").value&&!item;
    $("dropAt").setCustomValidity(invalid?"Choose a listing ID in this edition.":"");
    $("dropRadius").disabled=!item;
    $("circleName").textContent=item?label(item)+" · "+place(item[3]):invalid?"Listing ID absent from this edition.":
      "Choose a listing in the rankings or inspect a pair to center a circle.";
    $("circleClear").hidden=!$("dropAt").value;
  }
  function set(id="",m=250){
    $("dropAt").value=id;
    $("dropRadius").value=m;
    controls();
  }
  function clear(){
    if(busy)return;
    set();
    if(!pending)run();else pendingSettings();
  }
  function centerButton(site){
    const b=action("Center a circle",()=>{
      if(!ready())return;
      set(site[0],world.r.radius??250);
      expand("shock",true);
      pendingSettings();
      $("dropRadius").focus();
      $("dropRadius").select();
    },"link");
    b.title="Set a radius around "+label(site);
    return b;
  }
  function includes(r,s){
    return r.center!==null&&distance(r.center[4],s[4])<=r.radius;
  }
  // Positive ranks refer to first stops (including zero), complemented ranks to second stops.
  // Cap cached distances at the first value above the sweep. The inspector uses exact values.
  function cache(){
    const saved=new Map(),stride=L.ends.length+L.homes.length;
    const pos=k=>(k<0?L.ends[~k]:L.homes[k])[4];
    return (a,b)=>{
      if(a===b)return 0;
      const key=(Math.min(a,b)+L.ends.length)*stride+Math.max(a,b)+L.ends.length;
      if(saved.has(key))return saved.get(key);
      const value=Math.min(ceiling,distance(pos(a),pos(b)));
      if(saved.size>=262144)saved.clear();
      saved.set(key,value);
      return value;
    };
  }
  function limit(w,row,center,dist){
    const {r,t}=w;
    let current=0;
    for(let i=first.ptr[row.idx];i<first.ptr[row.idx+1]&&first.m[i]<=r.first;i++){
      const h=first.id[i],firstEnd=t.live[h],budget=r.budget-first.m[i];
      if(firstEnd<0||w.homes.off[h]||second.m[firstEnd]>budget||!includesHome(w,h,row.state))continue;
      const d=dist(center,h);
      if(d<=current)continue;
      // Transfers are distance ordered. Only the budget-feasible prefix can save this first stop.
      let lo=t.offset[h],hi=t.offset[h+1];
      while(lo<hi){
        const mid=(lo+hi)>>>1;
        if(second.m[t.valid[mid]]<=budget)lo=mid+1;
        else hi=mid;
      }
      for(let z=lo-1;z>=t.offset[h];z--){
        const j=second.id[t.valid[z]];
        if(w.ends.off[j])continue;
        current=Math.max(current,Math.min(d,dist(center,~j)));
        if(current===ceiling)return current;
        if(current===d)break;
      }
    }
    return current;
  }
  const empty=()=>radii.map(radius_m=>({radius_m,first:0,second:0,either:0,both:0,additional:0}));
  async function sweep(w){
    const dist=cache(),counts=empty(),counties=new Map(),examples=radii.map(()=>null);
    for(const k of w.stats.counties.keys())counties.set(k,empty());
    for(let i=0;i<w.rows.length;i++){
      if(i%30000===0)await pause();
      const row=w.rows[i];
      if(!row.after)continue;
      const a=limit(w,row,row.after[0],dist),b=limit(w,row,~row.after[2],dist),n=row.p[1];
      row.radiusLimit=Math.min(a,b);
      check(!row.ctySingle||row.radiusLimit===0,"Point loss missed a single listing");
      const local=counties.get(row.county);
      for(let k=0;k<radii.length;k++){
        const u=a<=radii[k],v=b<=radii[k];
        if(!u&&!v)continue;
        for(const cell of [counts[k],local[k]]){
          if(u)cell.first+=n;
          if(v)cell.second+=n;
          if(u&&v)cell.both+=n;
          cell.either+=n;
          if(!row.ctySingle)cell.additional+=n;
        }
        const example=examples[k];
        if(!row.ctySingle&&(!example||n>example.p[1]||n===example.p[1]&&row.p[0]<example.p[0]))examples[k]=row;
      }
    }
    for(const cell of counts)check(cell.first+cell.second===cell.either+cell.both
      &&cell.additional+w.stats.a.ctySingle===cell.either&&cell.either<=w.stats.a.after,"Circle totals differ");
    w.circles={counts,counties,examples};
  }
  function select(w){
    const k=radii.indexOf(radius());
    check(k>=0,"Unknown exposure radius");
    const apply=(a,cell)=>{a.radiusLoss=cell.either;a.radiusExtra=cell.additional};
    apply(w.stats.a,w.circles.counts[k]);
    for(const [key,group] of w.stats.counties)apply(group,w.circles.counties.get(key)[k]);
    w.mapRadius=radii[k];
  }
  function map(k,kind){
    if(!ready())return;
    savedView.clear();
    $("reachRadius").value=radii[k];$("measure").value=kind;
    select(world);
    drawMap();rank();$("mapCard").scrollIntoView({block:"start"});
  }
  function display(w){
    const s=w.stats.a,host=$("radiusResults");
    host.replaceChildren();
    $("radiusLabel").textContent=fmt(s.after)+" residents still in range";
    if(!w.circles)return;
    const {counts,examples}=w.circles;
    host.append(one("p","A single listing can interrupt journeys for "+fmt(s.ctySingle)+
      " of these residents. With backups counts additional residents who lose access. Choose a number to map it.","sub"));
    const headers=["Radius","Around first","Around second","At least one","Both separately","With backups","Example center"];
    const t=table(headers);
    for(const [k,c] of counts.entries()){
      const sample=examples[k],link=sample?action(sample.p[0],()=>{
        if(!ready())return;
        choose(sample);
        $("radiusProof").open=true;
        $("radiusProof").scrollIntoView({block:"start"});
      },"link"):"—";
      const button=(key,n)=>{
        const b=action(fmt(n),()=>map(k,key),"link");
        b.setAttribute("aria-label","Map "+fmt(n)+" residents "+(key==="radiusExtra"?"with backups ":"")+"at "+metres(c.radius_m));
        return b;
      };
      insert(t.body,[metres(c.radius_m),fmt(c.first),fmt(c.second),button("radiusLoss",c.either),fmt(c.both),
        button("radiusExtra",c.additional),link]);
      for(const cell of t.body.rows[k].cells)cell.dataset.label=headers[cell.cellIndex];
    }
    const holder=one("div",null,"table");
    holder.append(t.table);host.append(holder);
    host.append(one("p","At least one counts each resident once. Both separately means either stop’s circle would suffice on its own. "+
      "The example is the largest affected center with backups at that radius. Zero tests coincident coordinates.","sub"));
  }
  async function prepare(w){
    if($("radiusPanel").open||metric($("measure").value)){
      if(!w.circles){
        $("status").textContent="Testing two circular losses per covered center…";
        await sweep(w);
      }
      select(w);
    }
    display(w);
  }
  async function activate(){
    if(!ready()||!world)return;
    const needs=metric($("measure").value)||$("radiusPanel").open;
    if(needs&&!world.circles){
      busy=true;$("app").inert=true;$("app").setAttribute("aria-busy","true");
      try{await prepare(world)}
      catch(error){errorState(error);return}
      finally{busy=false;$("app").inert=false;$("app").setAttribute("aria-busy","false")}
      $("status").textContent="";
    }else if(world.circles)select(world);
    drawMap();rank();
  }
  function init(){
    selectOptions($("reachRadius"),radii.map(r=>[r,metres(r)]));
    $("reachRadius").value=250;
    $("reachRadius").onchange=()=>{savedView.clear();activate()};
    $("radiusPanel").ontoggle=()=>{if($("radiusPanel").open)activate()};
    $("circleClear").onclick=clear;
    $("dropRadius").max=Math.ceil(Math.PI*R);
    controls();
  }
  // One center. A pair stops working as soon as the nearer of its two points is hit.
  function profile(data,site,shortest){
    const firstD=new Map(),secondD=new Map(),events=new Map();
    let firstOnly=0,secondOnly=0,last=-1,witness;
    for(const [h,links] of data.graph){
      const first=distance(site[4],L.homes[h][4]),a=data.costs.get(h);
      firstOnly=Math.max(first,firstOnly);firstD.set(h,first);
      for(const [j,b] of links){
        if(!secondD.has(j))secondD.set(j,distance(site[4],L.ends[j][4]));
        const second=secondD.get(j),d=Math.min(first,second);
        secondOnly=Math.max(second,secondOnly);
        events.set(d,(events.get(d)||0)+1);
        if(d>last||d===last&&shortest&&a+b<total(witness)){
          last=d;witness=[h,a,j,b];
        }
      }
    }
    check(events.has(0)&&last<=Math.min(firstOnly,secondOnly),"Invalid circle witness");
    const remaining=m=>{
      let n=0;
      for(const [d,count] of events)if(d>m)n+=count;
      return n;
    };
    return {site,firstD,secondD,firstOnly,secondOnly,last,witness,remaining,at:events.get(last),
      effect:stage(firstOnly>last,secondOnly>last)};
  }
  // Radial scale is a great-circle distance. A mark is placed at the initial bearing.
  function plot(canvas,p,m){
    const g=canvas.getContext("2d"),size=canvas.width,c=size/2;
    const range=Math.max(m,p.last,100)*1.25,scale=(c-26)/range;
    const [lat,lon]=p.site[4],phi=lat*rad;
    g.clearRect(0,0,size,size);
    g.strokeStyle="#c1d5cb";g.lineWidth=2;g.beginPath();
    g.moveTo(12,c);g.lineTo(size-12,c);g.moveTo(c,26);g.lineTo(c,size-12);g.stroke();
    g.beginPath();g.arc(c,c,range*scale,0,2*Math.PI);g.stroke();
    g.fillStyle="#f9dab4";g.strokeStyle="#a64423";
    g.beginPath();g.arc(c,c,m*scale,0,2*Math.PI);g.fill();g.stroke();
    g.fillStyle="#304f55";g.font="bold 20px system-ui";g.textAlign="center";g.fillText("N",c,20);
    let beyond=0;
    for(const [points,rows,first] of [[p.firstD,L.homes,true],[p.secondD,L.ends,false]]){
      for(const [i,d] of points){
        if(d>range){beyond++;continue}
        const [y,x]=rows[i][4],v=y*rad,dl=(x-lon)*rad;
        const a=Math.atan2(Math.sin(dl)*Math.cos(v),Math.cos(phi)*Math.sin(v)-Math.sin(phi)*Math.cos(v)*Math.cos(dl));
        const px=c+d*scale*Math.sin(a),py=c-d*scale*Math.cos(a);
        g.lineWidth=2;g.strokeStyle="#fffefa";g.fillStyle=d<=m?"#9b3d16":first?"#12695a":"#335989";
        g.beginPath();
        if(first)g.arc(px,py,9,0,2*Math.PI);else g.rect(px-7,py-7,14,14);
        g.fill();g.stroke();
      }
    }
    return "Outer ring "+metres(Math.round(range))+" · "+fmt(beyond)+(beyond===1?" listing":" listings")+" beyond the ring. Marks can overlap.";
  }
  function inspect(row,data){
    const r=world.r,box=one("details");box.id="radiusProof";
    const profiles=[profile(data,L.homes[row.after[0]],r.total),profile(data,L.ends[row.after[2]],r.total)];
    if(row.radiusLimit!==undefined)check(Math.min(ceiling,...profiles.map(p=>p.last))===row.radiusLimit,
      "Circle detail differs from map");
    const critical=Math.min(...profiles.map(p=>p.last));
    box.append(one("summary","Local outages · all pairs fail at "+metres(critical)+" around one stop"));
    box.append(one("p","Start with "+fmt(data.count)+(data.count===1?" surviving pair. ":" surviving pairs. ")+"Test each selected stop separately. "+
      "The threshold is the smallest whole-metre radius hitting a listing in every pair. Both stages are exposed.","sub"));
    const controls=one("div",null,"tabs"),body=one("div");
    box.append(controls,body);
    function open(i){
      const p=profiles[i];
      [...controls.children].forEach((b,j)=>b.setAttribute("aria-pressed",String(i===j)));
      const lead=one("div",null,"wrap");
      lead.append(record(p.site),one("p",place(p.site[3])+" · "+p.site[4].map(a=>a.toFixed(6)).join(", "),"sub"));
      body.replaceChildren(lead);
      const effect={joint_only:"Both stages must be affected.",first_only:"Losing only funeral listings suffices.",
        second_only:"Losing only second stops suffices.",either_alone:"A loss at either stage alone suffices."};
      const detail=one("p",fmt(p.at)+(p.at===1?" pair fails at ":" pairs fail at ")+metres(p.last)+". "+effect[p.effect]+
        " The threshold for funeral listings alone is "+metres(p.firstOnly)+
        ". For second stops alone it is "+metres(p.secondOnly)+".");
      detail.id="radiusVerdict";body.append(detail);
      const area=one("div",null,"circlePreview"),canvas=one("canvas"),panel=one("div");
      canvas.width=canvas.height=470;
      canvas.setAttribute("aria-label","Participating listings around the selected stop, north up");
      const legend=one("p","● Funeral   ■ Second stop   ·   Orange marks are suspended","sub");
      const caption=one("p",null,"sub"),control=one("label","Preview radius · m");
      const input=one("input"),slider=one("input");
      input.id="trialMetres";input.type="number";input.required=true;input.min=0;input.max=Math.ceil(Math.PI*R);
      slider.type="range";slider.min=0;slider.max=Math.max(1000,p.firstOnly,p.secondOnly);
      slider.setAttribute("aria-label","Preview a circular loss in metres");
      control.append(input);
      const count=one("p",null,"callout");count.id="trialPairs";count.setAttribute("role","status");
      const apply=action("Apply to the map",()=>{
        if(!ready()||!input.reportValidity()||r.center||r.stages!=="both")return;
        set(p.site[0],+input.value);expand("shock",true);
        $("measure").value="lost";run();
        $("settings").scrollIntoView({block:"start"});
      },"primary");
      apply.id="circleApply";
      function read(){
        const bad=!input.checkValidity();
        apply.disabled=bad;
        if(bad){canvas.hidden=true;caption.textContent="";count.textContent="Use a whole number of metres in range.";return}
        const m=+input.value;
        canvas.hidden=false;
        slider.max=Math.max(m,1000,p.firstOnly,p.secondOnly);slider.value=m;
        caption.textContent=plot(canvas,p,m);
        const n=p.remaining(m);
        count.textContent=fmt(n)+" of "+fmt(data.count)+(data.count===1?" pair":" pairs")+(n===1?" remains at ":" remain at ")+metres(m)+".";
      }
      function change(m){input.value=m;read()}
      const tests=one("div",null,"row");
      if(p.last){
        const before=action("1 m short",()=>change(p.last-1));
        before.id="circleBefore";tests.append(before);
      }
      tests.append(action("Threshold",()=>change(p.last)));
      input.oninput=read;slider.oninput=()=>change(slider.value);
      panel.append(control,slider,tests,count);
      if(!r.center&&r.stages==="both")panel.append(apply);
      else panel.append(one("p","Preview only. Clear the existing circle and apply shared losses to both stages to test this one across the map.","sub"));
      const figure=one("figure");figure.append(canvas,legend,caption);area.append(figure,panel);
      body.append(area);
      const w=p.witness,last=one("p",null,"wrap");
      last.append("Last pair · ",record(L.homes[w[0]])," → ",record(L.ends[w[2]])," · ",
        action(miles(total(w)),()=>{showRoute(w);$("trace").scrollIntoView({block:"center"})},"link"));
      body.append(last,one("p","The preview changes only this center. Applying uses one fixed circle for all origins and keeps earlier losses. "+
        "Roads remain open. Coordinates alone cannot establish a shared site or an actual outage.","sub"));
      change(p.last);
    }
    for(const [i,p] of profiles.entries())controls.append(action((i?"Second":"First")+" · "+metres(p.last),()=>open(i)));
    open(profiles[0].last<=profiles[1].last?0:1);
    return box;
  }
  return {init,controls,anchor,distance,includes,centerButton,set,clear,inspect,profile,prepare,activate,metric,radius};
})();
