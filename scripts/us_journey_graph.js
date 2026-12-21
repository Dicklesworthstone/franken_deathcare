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
