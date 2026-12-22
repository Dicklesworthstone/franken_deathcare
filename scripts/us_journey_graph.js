// Optional offline road file. Only the header and blocks actually used by a search are read.
const street=(()=>{
  const unit=1e6,scale=1e7,step=8192,cacheLimit=128*1024**2;
  let meta,reader,visit=0,base=null,trial=null,avoided=new Set(),selected=null,backdrop=[];
  let alternative=null;
  let view={x:0,y:0,zoom:1},drag=null,projection=null;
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
  async function loadFile(file,requireActive){
    check(file.size===meta.bytes,"The size of this file differs from roads.fdc");
    const buf=await read(file,0,...meta.header);requireActive();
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
      check(Number.isInteger(k)&&k>=0&&k<meta.blocks.length,"Unexpected road block");
      const [size,length,sha]=meta.blocks[k];
      const block=await read(file,offsets[k],size,sha);
      const bytes=await new Response(new Blob([block]).stream().pipeThrough(new DecompressionStream("gzip"))).arrayBuffer();
      check(bytes.byteLength===length,"Incorrect decompressed road size");
      const u=new Uint32Array(bytes),v=new Int32Array(bytes);
      const n=u[0],m=u[1],start=3+3*n,end=start+6*m;
      check(n===Math.min(step,meta.meta.vertices-step*k)&&u[2]===0&&u[2+n]===m&&u.length===end+1+2*u[end],
        "Incorrect road block dimensions");
      const section={n,ptr:u.subarray(2,3+n),xy:v.subarray(3+n,start),arcs:u.subarray(start,end+1),pts:v.subarray(end+1)};
      let previous=0;
      for(const offset of section.ptr){
        check(offset>=previous&&offset<=m,"Invalid vertex offsets");
        previous=offset;
      }
      let last=0;
      for(let edge=0;edge<6*m;edge+=6){
        const points=section.arcs[edge+5];
        check(section.arcs[edge]<meta.meta.vertices&&points>=last&&points<=u[end]&&(edge!==0||points===0),
          "Invalid road geometry offsets");
        last=points;
      }
      check(m>0||u[end]===0,"Unexpected road geometry");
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
  async function nearest(sites,goals,cap,q,collect=false){
    // Reverse search with every eligible target as a seed. When collecting first legs,
    // keep *every* incoming arc that could belong to a feasible journey, not just
    // the fastest predecessor. This includes every suffix to any viable provider.
    const seen=new Map(),queue=heap(),factor=4294967296;
    function region(v){
      const k=v>>>13;
      if(!seen.has(k)){
        const b={dist:new Float64Array(step).fill(Infinity),id:new Int32Array(step).fill(-1)};
        if(collect)b.adj=new Array(step);
        seen.set(k,b);
      }
      return seen.get(k);
    }
    function offer(v,id,d){
      if(d>cap)return;
      const block=region(v),i=v%step;
      if(d<block.dist[i]||d===block.dist[i]&&id<block.id[i]){
        block.dist[i]=d;block.id[i]=id;queue.push(d,id*factor+v);
      }
    }
    const link=i=>reader.links[2*i],gap=i=>reader.links[2*i+1];
    for(const id of sites)offer(link(id),collect?0:id,gap(id));
    const waiting=new Set(Array.from(goals,link));
    let count=0;
    while(queue.ids.length&&(collect||waiting.size)){
      const [d,word]=queue.pop(),v=word%factor,id=Math.floor(word/factor),slot=v%step,key=v>>>13;
      const entry=seen.get(key);
      if(entry.dist[slot]!==d||entry.id[slot]!==id)continue;
      if(!collect)waiting.delete(v);
      let b=reader.cache.get(key);
      if(!b){b=await reader.load(key);valid(q)}
      for(let k=b.ptr[slot]*6;k<b.ptr[slot+1]*6;k+=6){
        const u=b.arcs[k],length=cost(b.arcs,k),next=d+length;
        if(next>cap||avoided.has(b.arcs[k+3]))continue;
        offer(u,id,next);
        if(collect){
          const list=region(u).adj;
          if(!list[u%step])list[u%step]=[];
          list[u%step].push(v,length);
        }
      }
      if(++count%25000===0){await pause();valid(q)}
    }
    if(collect)return seen;
    const labels=new Map();
    for(const id of goals){
      const v=link(id),b=seen.get(v>>>13);
      if(b&&b.dist[v%step]+gap(id)<=cap)labels.set(id,[b.id[v%step],b.dist[v%step]+gap(id)]);
    }
    return labels;
  }
  async function forward(edges,cap,q){
    // Reverse reachability was only a filter. Starting from this center, recompute each
    // directionally valid distance, preserving individual first-leg costs and limits.
    const source=reader.links[focus.idx*2],queue=heap();
    for(const b of edges.values())b.dist.fill(Infinity);
    const sourceBlock=edges.get(source>>>13);
    if(!sourceBlock)return;
    sourceBlock.dist[source%step]=0;queue.push(0,source);
    let count=0;
    while(queue.ids.length){
      const [d,v]=queue.pop(),b=edges.get(v>>>13),i=v%step;
      if(b.dist[i]!==d||!b.adj[i])continue;
      const a=b.adj[i];
      for(let j=0;j<a.length;j+=2){
        const u=a[j],total=d+a[j+1],dist=edges.get(u>>>13).dist;
        if(total<=cap&&total<dist[u%step]){dist[u%step]=total;queue.push(total,u)}
      }
      if(++count%35000===0){await pause();valid(q)}
    }
  }
  async function remaining(q){
    const before=proof(focus,true),r=world.r,homes=[],ends=new Set(),offset=reader.a+reader.b;
    for(const [h,options] of before.graph){
      homes.push(reader.a+h);
      for(const j of options.keys())ends.add(offset+j);
    }
    const rows=[];
    if(!homes.length)return {rows,before};
    const upper=limit=>limit*unit+unit/2-1,rounded=um=>Math.floor((um+unit/2)/unit);
    $("streetNote").textContent="Searching from every eligible second stop…";await pause();valid(q);
    const transfers=await nearest(ends,homes,upper(r.second),q);
    if(!transfers.size)return {rows,before};
    $("streetNote").textContent="Checking every surviving first stop and the combined limit…";
    const gap=reader.links[2*focus.idx+1],cap=upper(r.first)-gap;
    const edges=await nearest(transfers.keys(),[],cap,q,true);
    await forward(edges,cap,q);valid(q);
    for(const [id,[last,b]] of transfers){
      const v=reader.links[2*id];
      const d=edges.get(v>>>13)?.dist[v%step]??Infinity;
      const a=d+gap+reader.links[2*id+1],h=id-reader.a,j=last-offset;
      if(a>upper(r.first)||rounded(a)+rounded(b)>r.budget)continue;
      const p=[h,rounded(a),j,rounded(b)];
      check(p[1]>=before.costs.get(h)&&p[3]>=before.graph.get(h).get(j),"Removal created a new journey");
      rows.push({p,exact:a});
    }
    rows.sort((a,b)=>(r.total?total(a.p)-total(b.p):0)||a.exact-b.exact||a.p[0]-b.p[0]);
    return {rows,before};
  }
  function mapPoint(p){
    const origin=focus.p;
    return [R*rad*((p[1]-origin[3]+540)%360-180)*Math.cos(origin[2]*rad),R*rad*(origin[2]-p[0])];
  }
  function surroundings(){
    // This texture is a sample of real neighboring ways from blocks already in memory.
    const limits=[Infinity,Infinity,-Infinity,-Infinity],used=new Set();
    for(const leg of [...base.legs,...(trial?.legs||[]),...(alternative?.result.legs||[])]){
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
    const layers=$("streetLayer").value,showAlternative=alternative&&layers==="alternative";
    const {w,h,g}=frame("streetMap"),f=bounds(),p=showAlternative?alternative.p:traceVariant;
    const places=[focus.p.slice(2),L.homes[p[0]][4],L.ends[p[2]][4]];
    for(const q of places)f.grow(...mapPoint(q));
    const frames=showAlternative?alternative.result.legs:[...base.legs,...(trial?.legs||[])];
    for(const leg of frames)if(leg)for(const point of leg.line)f.grow(...mapPoint(point));
    // Retain geographic context even for a pair of markers at one address.
    f.grow(-75,-75);f.grow(75,75);
    const a=f.fit(w,h,46),k=a.k*view.zoom;
    const px=q=>{
      const [x,y]=mapPoint(q);
      return [(x*a.k+a.cx-w/2)*view.zoom+w/2+view.x,(y*a.k+a.cy-h/2)*view.zoom+h/2+view.y];
    };
    projection=px;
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
    const selectedTrial=trial&&layers!=="base";
    const chosen=showAlternative?alternative.result:selectedTrial?trial:base;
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
        if(selected===r.way&&!showAlternative){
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
    const showAlt=alternative&&$("streetLayer").value==="alternative";
    const panel=$("streetStats"),status=$("streetOutcome"),current=showAlt?alternative.result:trial||base;
    const path=showAlt?alternative.p:traceVariant;
    $("streetTitle").textContent=focus.p[0]+" → "+label(L.homes[path[0]])+" → "+label(L.ends[path[2]]);
    $("streetAlert").textContent=world.homes.off[path[0]]||world.ends.off[path[2]]?
      "A listing is suspended here. Inspecting the original geography.":"";
    panel.replaceChildren();
    for(const [i,item] of current.legs.entries()){
      const content=one("section");
      content.append(one("p",i?"Second leg":"First leg","cap"),one("strong",item?miles(item.metres):"None in range"));
      if(item)content.append(one("p",meters(item.road)+" on roads · "+meters(item.gap)+" approaches","sub"));
      if(trial)content.append(one("p","Original pair · "+miles(base.legs[i].metres),"sub"));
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
    const delta=total-base.sum;
    status.textContent=(showAlt?"Alternative after closure · ":trial?"After closure · ":"")+
      (total==null?"No trip to these same listings within both leg limits.":
        miles(total)+" total"+(trial?" · "+fmt(Math.abs(delta))+" m "+(delta<0?"shorter":"added"):"")+
        (current.within?" · Fits all distance limits.":" · Over the combined limit."));
    $("streetLayer").disabled=!trial;
    $("streetUndo").disabled=!avoided.size;
    $("streetList").textContent=avoided.size?"Excluded throughout both legs · "+[...avoided].join(", "):"";
    $("streetCheck").textContent="Original trip reconstructed at "+fmt(base.legs[0].metres)+" m and "+
      fmt(base.legs[1].metres)+" m, including all four approaches.";
    $("streetAlternatives").hidden=!trial;
  }
  function ways(){
    const host=$("streetWays"),filter=$("streetFilter").value.trim(),list=Array.from(base.ways.values());
    list.sort((a,b)=>b.cost[0]+b.cost[1]-a.cost[0]-a.cost[1]||a.id-b.id);
    const t=table(["OSM way","First","Second","Exclude"]);
    let count=0;
    for(const {id,kind,cost} of list){
      const name=meta.meta.classes[kind].replaceAll("_"," ");
      if(filter&&!String(id).includes(filter)&&!name.includes(filter.toLowerCase()))continue;
      const chip=action(String(id),()=>highlight(id),"pickWay");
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
  function highlight(id){
    selected=selected===id?null:id;
    for(const b of $("streetWays").querySelectorAll(".pickWay"))b.setAttribute("aria-pressed",String(+b.textContent===selected));
    if($("streetLayer").value==="alternative"){
      $("streetLayer").value="overlay";describe();
    }
    $("streetLeg").value="both";
    resetView();
    if(!selected)return;
    const box=bounds(),canvas=$("streetMap"),w=canvas.clientWidth,h=canvas.clientHeight;
    for(const leg of base.legs)for(const [i,r] of leg.arcs.entries()){
      if(r.way!==selected)continue;
      for(let j=r.point;j<=(leg.arcs[i+1]?.point??leg.line.length-1);j++)box.grow(...projection(leg.line[j]));
    }
    const {k,cx,cy}=box.fit(w,h,64),zoom=Math.max(1,Math.min(80,k));
    view={zoom,x:(w/2-(w/2-cx)/k)*zoom,y:(h/2-(h/2-cy)/k)*zoom};
    paint();
  }
  async function reconsider(option=null){
    const q=++visit,lab=$("streetLab"),panel=$("streetResult"),box=$("streetChoices"),message=$("streetNote");
    lab.setAttribute("aria-busy","true");panel.inert=true;$("streetFile").disabled=true;
    try{
      if(option){
        message.textContent="Checking both legs for this alternative…";
        const [h,a,j,b]=option;
        const u=reader.a+h,v=reader.a+reader.b+j;
        const legs=[await search(reader,focus.idx,u,a,avoided,q),await search(reader,u,v,b,avoided,q)];
        valid(q);
        check(legs[0]?.metres===a&&legs[1]?.metres===b,"Alternative distances differ");
        alternative={p:option,result:summarize(legs)};
        $("streetAlternative").disabled=false;$("streetLayer").value="alternative";$("streetLeg").value="both";
        selected=null;surroundings();describe();ways();resetView();
        $("streetStats").scrollIntoView({block:"center"});
      }else{
        const {rows,before}=await remaining(q);valid(q);
        box.replaceChildren(one("p",before.count?
          fmt(rows.length)+" of "+fmt(before.homes)+" first stops still have an onward trip. "+
          "There were "+fmt(before.count)+" pairs before these road exclusions.":
          "The listing suspensions already removed every pair at this center.","callout"));
        if(rows.length){
          box.append(one("p","Each row uses that listing’s nearest remaining second stop. The top row is the preferred pair under the active choice rule. Distances in metres include approaches.","sub"));
          const t=table(["Funeral listing","Second stop","First","Onward","Total"]);
          for(const {p} of rows){
            const open=action(fmt(total(p)),()=>reconsider(p));
            open.title="Map this alternative";
            insert(t.body,[record(L.homes[p[0]]),record(L.ends[p[2]]),fmt(p[1]),fmt(p[3]),open]);
          }
          const list=one("div",null,"table");list.append(t.table);box.append(list);
        }
        box.dataset.count=String(rows.length);
        $("streetReroute").hidden=true;
        box.scrollIntoView({block:"nearest"});
      }
      message.textContent="Road file connected · Used blocks verified";
    }catch(error){
      if(q!==visit)return;
      reader=null;base=null;panel.hidden=true;
      message.textContent="Could not verify alternatives. Choose roads.fdc from the same CURRENT folder. "+error.message;
      $("streetFile").value="";
    }finally{
      if(q===visit){
        panel.inert=false;$("streetFile").disabled=false;lab.setAttribute("aria-busy","false");
      }
    }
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
        const loaded=await loadFile(file,()=>valid(q));valid(q);reader=loaded;
      }
      if(!base){
        const original=await solve(new Set(),q);
        valid(q);base=original;
      }
      const changed=next.size?await solve(next,q):null;
      valid(q);
      trial=changed;avoided=next;selected=null;alternative=null;
      $("streetAlternative").disabled=true;$("streetChoices").replaceChildren();
      $("streetChoices").dataset.count="";$("streetReroute").hidden=false;
      $("streetLayer").value=trial?"overlay":"base";$("streetLeg").value="both";
      surroundings();describe();ways();body.hidden=false;resetView();
      $("streetNote").textContent="Road file connected · Used blocks verified";
      lab.dataset.run=String(1+Number(lab.dataset.run||0));
    }catch(error){
      if(visit!==q)return;
      reader=null;base=null;body.hidden=true;$("streetFile").value="";
      $("streetNote").textContent="Unable to verify this trip. Choose roads.fdc from the same CURRENT folder. "+error.message;
    }finally{
      if(visit===q){
        body.inert=false;lab.setAttribute("aria-busy","false");$("streetFile").disabled=false;
      }
    }
  }
  async function attach(file,requireActive){
    reader=null;$("streetFile").value="";
    const graph=await loadFile(file,requireActive);
    requireActive();reader=graph;
  }
  async function inspect(ids=[],replacement=null){
    if(!ready()||!traceVariant)return;
    roadTest.stop();
    const lab=$("streetLab"),p=traceVariant;
    const suspended=world.homes.off[p[0]]||world.ends.off[p[2]];
    ++visit;avoided=new Set();base=null;trial=null;selected=null;alternative=null;
    $("streetFilter").value="";$("streetWays").replaceChildren();$("streetResult").hidden=true;
    if(!reader)$("streetFile").value="";
    $("streetFile").disabled=false;$("streetResult").inert=false;
    $("streetTitle").textContent=focus.p[0]+" → "+label(L.homes[p[0]])+" → "+label(L.ends[p[2]]);
    $("streetAlert").textContent=suspended?"A listing is suspended here. Inspecting the original geography.":"";
    lab.setAttribute("aria-busy","false");
    $("streetNote").textContent="Choose roads.fdc from CURRENT once per visit. Only the needed parts are read on this device.";
    lab.showModal();lab.scrollTop=0;
    window.addEventListener("resize",paint);
    if(reader){
      await solveAgain(new Set(ids));
      if(replacement&&lab.open&&reader&&trial&&p===traceVariant)await reconsider(replacement);
    }
  }
  function init(info){
    meta=info;
    $("streetOpen").onclick=()=>inspect();
    $("streetImpact").onclick=()=>{
      $("streetLab").close();roadTest.fromTrace([...avoided]);
    };
    $("streetClose").onclick=()=>$("streetLab").close();
    $("streetLab").onclose=()=>{
      if($("streetLab").open)return;
      window.removeEventListener("resize",paint);
      ++visit;base=null;trial=null;alternative=null;backdrop=[];drag=null;projection=null;
    };
    $("streetFile").onchange=e=>{
      const file=e.target.files[0];
      if(file){
        roadTest.disconnect();
        $("streetFilter").value="";
        solveAgain(new Set(),file);
      }
    };
    $("streetUndo").onclick=()=>solveAgain(new Set());
    $("streetReroute").onclick=()=>reconsider();
    $("streetFilter").oninput=ways;
    $("streetMore").onclick=()=>zoom(1.7);$("streetLess").onclick=()=>zoom(1/1.7);
    $("streetFit").onclick=resetView;
    $("streetLayer").onchange=()=>{describe();resetView()};$("streetLeg").onchange=paint;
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
  }
  return {init,heap,cost,at,bends,attach,current:()=>reader,inspect};
})();
