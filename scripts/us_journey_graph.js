// Optional offline road file. Only the header and blocks actually used by a search are read.
const street=(()=>{
  const unit=1e6,scale=1e7,step=8192,cacheLimit=128*1024**2;
  let meta,reader,visit=0,base=null,trial=null,avoided=new Set(),selected=null,backdrop=[];
  let view={x:0,y:0,zoom:1},drag=null;
  const meters=um=>fmt(Math.round(um/unit))+" m";
  const color=["#086857","#aa4323"];
  const valid=q=>check(visit===q&&$("streetLab").open,"Inspection ended");
  async function read(file,offset,size,pin){
    check(size>0&&size<=32*1024**2,"Unexpected road block size");
    const buf=await file.slice(offset,offset+size).arrayBuffer();
    check(buf.byteLength===size,"Incomplete road file");
    check(globalThis.crypto?.subtle,"This browser cannot verify local road blocks");
    const digest=new Uint8Array(await crypto.subtle.digest("SHA-256",buf));
    check(Array.from(digest,n=>n.toString(16).padStart(2,"0")).join("")===pin,"This road file differs from the atlas");
    return buf;
  }
  async function loadFile(file,q){
    check(file.size===meta.bytes,"The size of this file differs from roads.fdc");
    const buf=await read(file,0,...meta.header);valid(q);
    const header=new Uint32Array(buf),n=header[2];
    check(new TextDecoder().decode(new Uint8Array(buf,0,8))==="FDCRD001","Wrong road file header");
    const links=header.subarray(3+Math.ceil(n/4));
    const a=first.ptr.length-1,b=L.homes.length,c=L.ends.length;
    check(links.length===2*(a+b+c)&&meta.meta.links.join(",")===[a,b,c].join(",")&&meta.meta.step===step,
      "Wrong road attachments");
    const offsets=[buf.byteLength];
    for(const block of meta.blocks)offsets.push(offsets.at(-1)+block[0]);
    check(offsets.at(-1)===file.size,"Incomplete street index");
    const cache=new Map();
    let weight=0;
    async function load(k){
      const [size,length,sha]=meta.blocks[k];
      const block=await read(file,offsets[k],size,sha);
      const bytes=await new Response(new Blob([block]).stream().pipeThrough(new DecompressionStream("gzip"))).arrayBuffer();
      check(bytes.byteLength===length,"Incorrect decompressed road size");
      const u=new Uint32Array(bytes),v=new Int32Array(bytes);
      const n=u[0],m=u[1],start=3+3*n,end=start+6*m;
      check(n===Math.min(step,meta.meta.vertices-step*k)&&u[2]===0&&u[2+n]===m&&u.length===end+1+2*u[end],
        "Incorrect road block dimensions");
      const section={n,ptr:u.subarray(2,3+n),xy:v.subarray(3+n,start),arcs:u.subarray(start,end+1),pts:v.subarray(end+1)};
      if(!cache.has(k)){
        cache.set(k,section);weight+=length;
        while(weight>cacheLimit&&cache.size>1){
          const oldest=cache.keys().next().value;
          weight-=meta.blocks[oldest][1];cache.delete(oldest);
        }
      }
      return section;
    }
    return {links,cache,load,a,b};
  }
  function heap(){
    // Order by integer micrometres and then vertex ID, including zero-length arcs.
    const ids=[],costs=[];
    const earlier=(d,v,i)=>d<costs[i]||d===costs[i]&&v<ids[i];
    function push(d,v){
      let j=ids.length;
      while(j){
        const i=(j-1)>>1;
        if(!earlier(d,v,i))break;
        ids[j]=ids[i];costs[j]=costs[i];j=i;
      }
      ids[j]=v;costs[j]=d;
    }
    function pop(){
      const id=ids[0],cost=costs[0],v=ids.pop(),d=costs.pop();
      if(ids.length){
        let i=0;
        while(2*i+1<ids.length){
          let j=2*i+1;
          if(j+1<ids.length&&earlier(costs[j+1],ids[j+1],j))j++;
          if(earlier(d,v,j))break;
          ids[i]=ids[j];costs[i]=costs[j];i=j;
        }
        ids[i]=v;costs[i]=d;
      }
      return [cost,id];
    }
    return {push,pop,ids};
  }
  const at=(block,v)=>[block.xy[2*(v%step)]/scale,block.xy[2*(v%step)+1]/scale];
  const cost=(a,k)=>a[k+1]+(a[k+2]&65535)*4294967296;
  function bends(block,k,line){
    const a=block.arcs,end=2*(k+11<a.length?a[k+11]:a.at(-1));
    for(let j=2*a[k+5];j<end;j+=2)line.push([block.pts[j]/scale,block.pts[j+1]/scale]);
  }
  async function search(graph,from,to,limit,blocked,query){
    const {links,cache,load}=graph;
    const start=links[2*from],end=links[2*to],gap=links[2*from+1]+links[2*to+1];
    check(start<meta.meta.vertices&&end<meta.meta.vertices,"A selected approach has no road vertex");
    const cap=limit*unit+unit/2-1-gap,queue=heap(),data=new Map();
    function lookup(k){
      let row=data.get(k);
      if(!row){
        row={best:new Float64Array(step).fill(Infinity),next:new Int32Array(step),edge:new Int32Array(step)};
        data.set(k,row);
      }
      return row;
    }
    lookup(end>>>13).best[end%step]=0;queue.push(0,end);
    let count=0,shortest=null;
    while(queue.ids.length){
      const [d,v]=queue.pop();
      if(d>cap)break;
      const key=v>>>13,slot=v%step;
      if(d!==data.get(key).best[slot])continue;
      if(v===start){shortest=d;break}
      let block=cache.get(key);
      if(!block){block=await load(key);valid(query)}
      const a=block.arcs;
      for(let k=6*block.ptr[slot];k<6*block.ptr[slot+1];k+=6){
        const tail=a[k],alt=d+cost(a,k);
        if(alt>cap||blocked.has(a[k+3]))continue;
        const pack=lookup(tail>>>13),i=tail%step;
        if(alt>=pack.best[i])continue;
        pack.best[i]=alt;pack.next[i]=v;pack.edge[i]=k;
        queue.push(alt,tail);
      }
      if(++count%35000===0){await pause();valid(query)}
    }
    if(shortest===null)return null;
    const startBlock=cache.get(start>>>13)||await load(start>>>13);valid(query);
    const line=[at(startBlock,start)],arcs=[];
    let v=start,spent=0;
    const seen=new Set();
    while(v!==end){
      check(!seen.has(v),"Cyclic road witness");seen.add(v);
      const row=data.get(v>>>13),u=row.next[v%step],k=row.edge[v%step],key=u>>>13;
      const block=cache.get(key)||await load(key);valid(query);
      const a=block.arcs;
      check(a[k]===v&&!blocked.has(a[k+3]),"Inconsistent road witness");
      arcs.push({span:a[k+4],way:a[k+3],um:cost(a,k),reversed:!!(a[k+2]&(1<<24)),kind:(a[k+2]>>>16)&255,
        point:line.length-1});
      spent+=cost(a,k);
      bends(block,k,line);line.push(at(block,u));v=u;
    }
    check(spent===shortest,"Road distance differs from its witness");
    return {arcs,line,road:spent,metres:Math.floor((spent+gap+unit/2)/unit),gap};
  }
  function summarize(legs){
    const ways=new Map(),firstSpans=new Map(),sharedSpans=new Set();
    let overlap=0,opposite=0;
    for(let i=0;i<2;i++){
      for(const part of legs[i]?.arcs||[]){
        if(!ways.has(part.way))ways.set(part.way,{id:part.way,kind:part.kind,cost:[0,0]});
        ways.get(part.way).cost[i]+=part.um;
        if(!i)firstSpans.set(part.span,part);
        else if(firstSpans.has(part.span)){
          const a=firstSpans.get(part.span);
          check(a.way===part.way&&a.um===part.um,"Disagreement on shared road");
          sharedSpans.add(part.span);overlap+=part.um;
          if(a.reversed!==part.reversed)opposite+=part.um;
        }
      }
    }
    const sum=legs.every(Boolean)?legs[0].metres+legs[1].metres:null;
    return {legs,sum,within:sum!==null&&sum<=world.r.budget,overlap,opposite,ways,sharedSpans};
  }
  async function solve(blocked,q){
    const p=traceVariant,ids=[focus.idx,reader.a+p[0],reader.a+reader.b+p[2]];
    const legs=[];
    for(let i=0;i<2;i++){
      if(base&&blocked.size&&!base.legs[i].arcs.some(a=>blocked.has(a.way))){
        legs.push(base.legs[i]);continue;
      }
      $("streetNote").textContent="Checking leg "+(i+1)+" on the directed street graph…";
      const expected=p[1+i*2],limit=blocked.size?(i?world.r.second:world.r.first):expected;
      const leg=await search(reader,ids[i],ids[i+1],limit,blocked,q);valid(q);
      if(!blocked.size)check(leg?.metres===expected,"The selected road distance could not be reconstructed");
      else check(!leg||leg.metres>=expected,"Removing a road shortened the trip");
      legs.push(leg);
    }
    return summarize(legs);
  }
  function mapPoint(p){
    const origin=focus.p;
    return [R*rad*((p[1]-origin[3]+540)%360-180)*Math.cos(origin[2]*rad),R*rad*(origin[2]-p[0])];
  }
  function surroundings(){
    // This texture is a sample of real neighboring ways from blocks already in memory.
    const limits=[Infinity,Infinity,-Infinity,-Infinity],used=new Set();
    for(const leg of [...base.legs,...(trial?.legs||[])]){
      if(!leg)continue;
      for(const a of leg.arcs)used.add(a.span);
      for(const p of leg.line){
        const [x,y]=mapPoint(p);
        limits[0]=Math.min(limits[0],x);limits[1]=Math.min(limits[1],y);
        limits[2]=Math.max(limits[2],x);limits[3]=Math.max(limits[3],y);
      }
    }
    const pad=Math.max(500,limits[2]-limits[0],limits[3]-limits[1]);
    const radius=1.3*pad;
    backdrop=[];
    const stride=Math.max(1,Math.ceil(reader.cache.size*step/40000));
    for(const [key,b] of reader.cache){
      const a=b.arcs;
      for(let j=0;j<b.n;j+=stride){
        const p=at(b,key*step+j),[x,y]=mapPoint(p);
        if(x<limits[0]-radius||x>limits[2]+radius||y<limits[1]-radius||y>limits[3]+radius)continue;
        for(let k=b.ptr[j]*6;k<b.ptr[j+1]*6;k+=6){
          const tail=a[k],last=reader.cache.get(tail>>>13),span=a[k+4];
          if(!last||used.has(span))continue;
          used.add(span);
          const path=[at(last,tail)];
          bends(b,k,path);path.push(p);
          backdrop.push([path,(a[k+2]>>>16)&255]);
        }
      }
    }
  }
  function paint(){
    if(!$("streetLab").open||$("streetResult").hidden||!base)return;
    const {w,h,g}=frame("streetMap"),f=bounds(),p=traceVariant;
    const places=[focus.p.slice(2),L.homes[p[0]][4],L.ends[p[2]][4]];
    for(const q of places)f.grow(...mapPoint(q));
    for(const leg of [...base.legs,...(trial?.legs||[])])if(leg)for(const point of leg.line)f.grow(...mapPoint(point));
    // Retain geographic context even for a pair of markers at one address.
    f.grow(-75,-75);f.grow(75,75);
    const a=f.fit(w,h,46),k=a.k*view.zoom;
    const px=q=>{
      const [x,y]=mapPoint(q);
      return [(x*a.k+a.cx-w/2)*view.zoom+w/2+view.x,(y*a.k+a.cy-h/2)*view.zoom+h/2+view.y];
    };
    g.fillStyle="#e8eee7";g.fillRect(0,0,w,h);g.lineJoin="round";g.lineCap="round";
    const append=line=>{
      for(let i=0;i<line.length;i++){
        const [x,y]=px(line[i]);if(i)g.lineTo(x,y);else g.moveTo(x,y);
      }
    };
    function draw(line,width,stroke,dashes=[]){
      if(line.length<2)return;
      g.strokeStyle=stroke;g.lineWidth=width;g.setLineDash(dashes);g.beginPath();append(line);g.stroke();g.setLineDash([]);
    }
    for(let major=0;major<=1;major++){
      g.beginPath();
      for(const [line,kind] of backdrop)if(+(kind>=3&&kind!==6)===major)append(line);
      g.lineWidth=major?1.5:1;g.strokeStyle=major?"#c5cec0":"#d0dcd3";g.stroke();
    }
    function portion(leg,j){
      return leg.line.slice(leg.arcs[j].point,(leg.arcs[j+1]?.point??(leg.line.length-1))+1);
    }
    const focusLeg=$("streetLeg").value;
    const layers=$("streetLayer").value;
    const selectedTrial=trial&&layers!=="base";
    const chosen=selectedTrial?trial:base;
    const allowed=i=>focusLeg==="both"||+focusLeg===i;
    if(selectedTrial&&layers==="overlay"){
      for(const [i,leg] of base.legs.entries())if(allowed(i))draw(leg.line,4,"#838f8a",[7,5]);
    }
    for(const [i,leg] of chosen.legs.entries()){
      if(!leg||!allowed(i))continue;
      draw(leg.line,7,"#ffffff");draw(leg.line,3.6,color[i]);
      draw([places[i],leg.line[0]],2.6,color[i],[3,4]);
      draw([leg.line.at(-1),places[i+1]],2.6,color[i],[3,4]);
    }
    if(focusLeg==="both"&&chosen.legs[0]){
      const leg=chosen.legs[0];
      for(const [j,r] of leg.arcs.entries())if(chosen.sharedSpans.has(r.span))draw(portion(leg,j),4.5,"#614783");
    }
    for(const [i,leg] of base.legs.entries()){
      if(!allowed(i))continue;
      for(const [j,r] of leg.arcs.entries()){
        if(avoided.has(r.way))draw(portion(leg,j),6,"#a61332",[4,4]);
        if(selected===r.way){
          draw(portion(leg,j),9,"#203c42");draw(portion(leg,j),5,"#ffcb55");
        }
      }
    }
    const dots=[];
    for(const [i,q] of places.entries()){
      const [x,y]=px(q);
      let a=x,b=y;
      for(const [dx,dy] of [[0,0],[24,21],[-24,21],[24,-20],[-24,-20]]){
        if(dots.every(([u,v])=>Math.hypot(u-x-dx,v-y-dy)>27)){a=x+dx;b=y+dy;break}
      }
      dots.push([a,b]);g.strokeStyle="#364743";g.lineWidth=1.5;g.beginPath();g.moveTo(x,y);g.lineTo(a,b);g.stroke();
      g.beginPath();g.arc(a,b,12,0,Math.PI*2);g.fillStyle=color[i-1]||"#163338";g.fill();
      g.strokeStyle="white";g.lineWidth=2;g.stroke();
      g.fillStyle="white";g.textAlign="center";g.textBaseline="middle";g.font="bold 13px system-ui";g.fillText(i||"C",a,b);
    }
    let size=1;
    while(size*10*k<=Math.min(w/3,120))size*=10;
    for(const f of [5,2,1])if(size*f*k<=Math.min(w/3,120)){size*=f;break}
    if(size*k<w/2){
      g.fillStyle="#fffdf7";g.fillRect(10,h-42,Math.max(74,size*k+22),32);
      g.fillStyle="#294448";g.fillRect(20,h-19,size*k,2);g.textAlign="left";g.font="12px system-ui";
      g.fillText(size>=1000?fmt(size/1000)+" km":fmt(size)+" m",20,h-29);
    }
    g.fillStyle="#21474b";g.textAlign="right";g.font="bold 13px system-ui";g.fillText("N ↑",w-15,20);
  }
  function resetView(){view={x:0,y:0,zoom:1};paint()}
  function zoom(factor){
    const next=Math.max(1,Math.min(128,view.zoom*factor));
    view.x*=next/view.zoom;view.y*=next/view.zoom;view.zoom=next;paint();
  }
  function describe(){
    const panel=$("streetStats"),status=$("streetOutcome"),current=trial||base;
    panel.replaceChildren();
    for(const [i,item] of current.legs.entries()){
      const content=one("section");
      content.append(one("p",i?"Second leg":"First leg","cap"),one("strong",item?miles(item.metres):"Beyond limit"));
      if(item)content.append(one("p",meters(item.road)+" on roads · "+meters(item.gap)+" approaches","sub"));
      if(trial)content.append(one("p","Before · "+miles(base.legs[i].metres),"sub"));
      panel.append(content);
    }
    const shared=one("section");
    shared.append(one("p","Same road spans","cap"),one("strong",current.sum==null?"—":meters(current.overlap)));
    if(current.sum!=null)shared.append(one("p",meters(current.opposite)+" retraced in reverse","sub"));
    panel.append(shared);
    status.dataset.sum=current.sum??"missing";
    status.dataset.shared=current.sum==null?"missing":current.overlap;
    status.dataset.reverse=current.sum==null?"missing":current.opposite;
    status.dataset.within=String(current.within);
    const total=current.sum;
    status.textContent=total==null?"No complete trip to these same listings within both leg limits.":
      miles(total)+" total"+(trial?" · "+fmt(total-base.sum)+" m added":"")+
      (current.within?" · Fits all distance limits.":" · Over the combined limit.");
    $("streetLayer").disabled=!trial;
    $("streetUndo").disabled=!avoided.size;
    $("streetList").textContent=avoided.size?"Excluded throughout both legs · "+[...avoided].join(", "):"";
    $("streetCheck").textContent="Reconstructed and matched "+fmt(base.legs[0].metres)+" m and "+
      fmt(base.legs[1].metres)+" m, including all four approaches.";
  }
  function ways(){
    const host=$("streetWays"),filter=$("streetFilter").value.trim(),list=Array.from(base.ways.values());
    list.sort((a,b)=>b.cost[0]+b.cost[1]-a.cost[0]-a.cost[1]||a.id-b.id);
    const t=table(["OSM way","First","Second","Exclude"]);
    let count=0;
    for(const {id,kind,cost} of list){
      const name=meta.meta.classes[kind].replaceAll("_"," ");
      if(filter&&!String(id).includes(filter)&&!name.includes(filter.toLowerCase()))continue;
      const chip=action(String(id),()=>{
        selected=selected===id?null:id;
        for(const b of host.querySelectorAll(".pickWay"))b.setAttribute("aria-pressed",String(+b.textContent===selected));
        paint();
      },"pickWay");
      chip.setAttribute("aria-pressed",String(selected===id));
      const cell=one("div");cell.append(chip,one("p",name,"sub"));
      const label=one("label"),toggle=one("input");
      toggle.type="checkbox";toggle.checked=avoided.has(id);
      toggle.setAttribute("aria-label","Exclude way "+id);
      toggle.onchange=()=>{
        const next=new Set(avoided);
        if(toggle.checked)next.add(id);else next.delete(id);
        solveAgain(next);
      };
      label.append(toggle);
      insert(t.body,[cell,...cost.map(n=>n?meters(n):"—"),label]);
      count++;
    }
    const y=host.scrollTop;
    host.replaceChildren(t.table);host.scrollTop=y;
    $("streetCount").textContent=fmt(count)+" of "+fmt(list.length)+" ways on the original pair";
  }
  async function solveAgain(next,file=null){
    const q=++visit,lab=$("streetLab"),body=$("streetResult");
    lab.setAttribute("aria-busy","true");
    body.inert=true;$("streetFile").disabled=true;
    if(file){
      reader=null;base=null;body.hidden=true;
      $("streetNote").textContent="Checking road file and approaches…";
    }
    try{
      if(file){
        const loaded=await loadFile(file,q);valid(q);reader=loaded;
      }
      if(!base){
        const original=await solve(new Set(),q);
        valid(q);base=original;
      }
      const changed=next.size?await solve(next,q):null;
      valid(q);
      trial=changed;avoided=next;selected=null;
      $("streetLayer").value=trial?"overlay":"base";$("streetLeg").value="both";
      surroundings();describe();ways();body.hidden=false;resetView();
      $("streetNote").textContent="Road file connected · Used blocks verified";
      lab.dataset.run=String(1+Number(lab.dataset.run||0));
    }catch(error){
      if(visit!==q)return;
      reader=null;base=null;body.hidden=true;
      $("streetNote").textContent="Unable to verify this trip. Choose roads.fdc from the same CURRENT folder. "+error.message;
    }finally{
      if(visit===q){
        body.inert=false;lab.setAttribute("aria-busy","false");$("streetFile").disabled=false;
      }
    }
  }
  function inspect(){
    if(!ready()||!traceVariant)return;
    const lab=$("streetLab"),p=traceVariant;
    const suspended=world.homes.off[p[0]]||world.ends.off[p[2]];
    ++visit;avoided=new Set();base=null;trial=null;selected=null;
    $("streetFilter").value="";$("streetWays").replaceChildren();$("streetResult").hidden=true;
    $("streetFile").value="";$("streetFile").disabled=false;$("streetResult").inert=false;
    $("streetTitle").textContent=focus.p[0]+" → "+label(L.homes[p[0]])+" → "+label(L.ends[p[2]]);
    $("streetAlert").textContent=suspended?"A listing is suspended here. Inspecting the original geography.":"";
    lab.setAttribute("aria-busy","false");
    $("streetNote").textContent="Choose roads.fdc from CURRENT once per visit. Only the needed parts are read on this device.";
    lab.showModal();lab.scrollTop=0;
    if(reader)solveAgain(new Set());
  }
  function init(info){
    meta=info;
    $("streetOpen").onclick=inspect;
    $("streetClose").onclick=()=>$("streetLab").close();
    $("streetLab").onclose=()=>{
      if($("streetLab").open)return;
      ++visit;base=null;trial=null;backdrop=[];drag=null;
    };
    $("streetFile").onchange=e=>{
      const file=e.target.files[0];
      if(file){
        e.target.value="";$("streetFilter").value="";
        solveAgain(new Set(),file);
      }
    };
    $("streetUndo").onclick=()=>solveAgain(new Set());
    $("streetFilter").oninput=ways;
    $("streetMore").onclick=()=>zoom(1.7);$("streetLess").onclick=()=>zoom(1/1.7);
    $("streetFit").onclick=resetView;
    $("streetLayer").onchange=paint;$("streetLeg").onchange=paint;
    const c=$("streetMap");
    c.onpointerdown=e=>{
      c.setPointerCapture(e.pointerId);drag=[e.clientX-view.x,e.clientY-view.y];
    };
    c.onpointermove=e=>{
      if(!drag||!c.hasPointerCapture(e.pointerId))return;
      view.x=e.clientX-drag[0];view.y=e.clientY-drag[1];paint();
    };
    c.onpointerup=c.onlostpointercapture=()=>{drag=null};
    c.onkeydown=e=>{
      const d={ArrowLeft:[45,0],ArrowRight:[-45,0],ArrowDown:[0,-45],ArrowUp:[0,45]}[e.key];
      if(d){e.preventDefault();view.x+=d[0];view.y+=d[1];paint()}
    };
    window.addEventListener("resize",paint);
  }
  return {init};
})();
