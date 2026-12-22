// Compare all complete journeys after removing whole mapped ways. Read only verified graph blocks.
const roadImpact=(()=>{
  const unit=1000000,step=8192,upper=m=>m*unit+499999,rounded=d=>Math.floor((d+500000)/unit);
  let index,detail,decoded;
  function init(lookup,info){index=lookup;detail=info}
  async function directory(){
    if(decoded)return decoded;
    const {meta}=index;
    check(globalThis.crypto?.subtle&&meta.bytes<=128*1024**2,"Unable to check the road lookup");
    const raw=await unpack(index.data).arrayBuffer();
    const hash=new Uint8Array(await crypto.subtle.digest("SHA-256",raw));
    check(raw.byteLength===meta.bytes&&Array.from(hash,x=>x.toString(16).padStart(2,"0")).join("")===meta.sha256,
      "The road lookup differs from the measured edition");
    const [shift,n,buckets,hits,links,arcs]=new Uint32Array(raw,8,6);
    check(new TextDecoder().decode(new Uint8Array(raw,0,8))==="FDCWAY01"&&shift===10&&n===detail.blocks.length
      &&arcs===detail.meta.directed_arcs&&step===detail.meta.step&&buckets>0&&buckets<=4194304
      &&[n,buckets,hits,links].join() === [meta.blocks,meta.buckets,meta.candidates,meta.links].join()
      &&32+4*(buckets+n+2)+2*(hits+links)===raw.byteLength,"Wrong lookup dimensions");
    const p=new Uint32Array(raw,32,buckets+n+2),items=new Uint16Array(raw,32+4*p.length);
    function table(ptr,data){
      check(!ptr[0]&&ptr.at(-1)===data.length,"Incomplete road lookup");
      for(let i=1;i<ptr.length;i++)if(ptr[i]<ptr[i-1])throw Error("Unordered road lookup");
      for(const v of data)if(v>=n)throw Error("Road block outside the file");
      return k=>k+1<ptr.length?data.subarray(ptr[k],ptr[k+1]):[];
    }
    decoded={blocks:table(p.subarray(0,buckets+1),items.subarray(0,hits)),
      forward:table(p.subarray(buckets+1),items.subarray(hits))};
    index=null;
    return decoded;
  }
  async function cuts(graph,d,blocked,valid){
    const keys=new Set(),up=[],down=[],found=new Map(),lines=[];
    for(const id of blocked)for(const b of d.blocks(id>>>10))keys.add(b);
    for(const key of [...keys].sort((a,b)=>a-b)){
      const b=graph.cache.get(key)||await graph.load(key);valid();
      const a=b.arcs;
      for(let v=0;v<b.n;v++)for(let k=6*b.ptr[v];k<6*b.ptr[v+1];k+=6){
        const id=a[k+3];
        if(!blocked.has(id))continue;
        if(!found.has(id))found.set(id,{way:id,arcs:0,length_um:0,classes:new Set(),segments:new Map()});
        const row=found.get(id),distance=street.cost(a,k),tail=a[k],head=key*step+v,span=a[k+4];
        const kind=detail.meta.classes[(a[k+2]>>>16)&255];
        check(kind,"Unrecognized road class");
        row.arcs++;row.classes.add(kind);
        up.push([distance,tail]);down.push([0,head]);
        if(row.segments.has(span)){
          check(row.segments.get(span)===distance,"Inconsistent shared road distance");
        }else{
          row.length_um+=distance;row.segments.set(span,distance);
          const other=graph.cache.get(tail>>>13)||await graph.load(tail>>>13);valid();
          const line=[street.at(other,tail)];
          street.bends(b,k,line);line.push(street.at(b,head));lines.push({id,line});
        }
      }
    }
    const missing=[...blocked].filter(id=>!found.has(id));
    check(!missing.length,"No mapped road for way "+missing.slice(0,3).join(", ")+". Check the IDs.");
    const exclusions=[...found.values()].sort((a,b)=>a.way-b.way).map(row=>({
      way:row.way,arcs:row.arcs,spans:row.segments.size,length_um:row.length_um,classes:[...row.classes].sort()}));
    return {exclusions,lines,up,down};
  }

  function searches(graph,d,blocked,valid){
    const adjacency=new Map();
    async function transpose(key){
      // The file stores incoming arcs. Only a tail in this exact block contributes.
      const out=new Array(step);
      for(const k of d.forward(key)){
        const b=graph.cache.get(k)||await graph.load(k);valid();
        const a=b.arcs;
        for(let v=0;v<b.n;v++)for(let e=6*b.ptr[v];e<6*b.ptr[v+1];e+=6){
          const u=a[e];
          if((u>>>13)!==key||blocked.has(a[e+3]))continue;
          const row=out[u%step]??=[];
          row.push(k*step+v,street.cost(a,e));
        }
      }
      if(adjacency.size>=48)adjacency.delete(adjacency.keys().next().value);
      adjacency.set(key,out);
      return out;
    }
    async function search(seeds,cap,reverse,waiting=null){
      const distances=new Map(),queue=street.heap();
      function offer(v,x){
        if(x<=cap&&x<(distances.get(v)??Infinity)){distances.set(v,x);queue.push(x,v)}
      }
      for(const [cost,v] of seeds)offer(v,cost);
      let count=0;
      while(queue.ids.length){
        const [x,v]=queue.pop();
        if(distances.get(v)!==x)continue;
        if(waiting&&waiting.delete(v)&&!waiting.size)break;
        const key=v>>>13,i=v%step;
        if(reverse){
          const b=graph.cache.get(key)||await graph.load(key);valid();
          for(let k=6*b.ptr[i];k<6*b.ptr[i+1];k+=6){
            if(!blocked.has(b.arcs[k+3]))offer(b.arcs[k],x+street.cost(b.arcs,k));
          }
        }else{
          const rows=adjacency.get(key)||await transpose(key),a=rows[i];
          if(a)for(let k=0;k<a.length;k+=2)offer(a[k],x+a[k+1]);
        }
        if(++count%60000===0){await pause();valid()}
      }
      valid();return distances;
    }
    return search;
  }

  function screening(graph,search,up,down,valid){
    const v=i=>graph.links[2*i],gap=i=>graph.links[2*i+1];
    const prefix=i=>(up.get(v(i))??Infinity)+gap(i),suffix=i=>(down.get(v(i))??Infinity)+gap(i);
    async function measure(requests,limit){
      const sources=new Set(),targets=new Set(),groups=new Map();
      for(const q of requests){sources.add(q.s);targets.add(q.t)}
      const reverse=targets.size<=sources.size;
      for(const q of requests){
        const key=reverse?q.t:q.s;
        if(!groups.has(key))groups.set(key,[]);
        groups.get(key).push(q);
      }
      let n=0;
      for(const [start,row] of groups){
        const other=q=>reverse?q.s:q.t;
        const bound=upper(limit)-gap(start);
        const result=await search([[0,v(start)]],bound,reverse,new Set(row.map(q=>v(other(q)))));
        for(const q of row){
          const k=other(q),um=(result.get(v(k))??Infinity)+gap(k);
          q.distance=um<=bound?um+gap(start):null;
        }
        if(++n%16===0){await pause();valid()}
      }
    }
    async function revise(rows,offset,limit){
      const requests=[],ties=[],seen=new Map(),changes=new Map();
      for(const [s,choices] of rows){
        const cost=prefix(s);
        // A path using any exclusions includes a prefix through the first one
        // and a suffix after the last. The two bounds cannot overstate that sum.
        for(const [id,m] of choices){
          const t=offset+id;
          if(cost+suffix(t)>upper(m))continue;
          if(!seen.has(s))seen.set(s,new Map());
          const q={s,t};requests.push(q);seen.get(s).set(t,q);
        }
      }
      await measure(requests,limit);
      for(const [s,known] of seen){
        const metres=new Set();
        for(const q of known.values())if(q.distance!==null)metres.add(rounded(q.distance));
        // If an unchanged measurement ties a revised one, recover both exact
        // costs. The original table preserves order but only displays metres.
        for(const [id,m] of rows.get(s)){
          const t=offset+id;
          if(metres.has(m)&&!known.has(t)){
            const q={s,t,tie:true};known.set(t,q);ties.push(q);
          }
        }
      }
      await measure(ties,limit);
      for(const [s,known] of seen){
        const row=rows.get(s),rank=[];
        for(let i=0;i<row.length;i++){
          const [id,m]=row[i],q=known.get(offset+id);
          if(!q)rank.push([id,m,0,i]);
          else if(q.distance===null)check(!q.tie,"A retained path disappeared");
          else{
            const revised=rounded(q.distance);
            check(revised>=m&&revised<=limit&&(!q.tie||revised===m),"Inconsistent replacement distance");
            rank.push([id,revised,q.distance,id]);
          }
        }
        rank.sort((a,b)=>a[1]-b[1]||a[2]-b[2]||a[3]-b[3]);
        if(rank.length!==row.length||rank.some(([id,m],i)=>id!==row[i][0]||m!==row[i][1])){
          changes.set(s,rank.map(([id,m])=>[id,m]));
        }
      }
      return [changes,{possible:requests.length,ties:ties.length,changed_rows:changes.size}];
    }
    return {revise,prefix};
  }

  function entries(w,row){
    const values=[],r=w.r;
    if(row.link&&row.link[0]<=r.cap){
      for(let k=first.ptr[row.idx];k<first.ptr[row.idx+1]&&first.m[k]<=r.first;k++){
        const h=first.id[k];
        if(includesHome(w,h,row.state))values.push([h,first.m[k]]);
      }
    }
    return values;
  }
  function transfersAt(w,h){
    const rows=[];
    for(let j=w.t.offset[h];j<w.t.offset[h+1];j++){
      const k=w.t.valid[j];rows.push([second.id[k],second.m[k]]);
    }
    return rows;
  }
  async function patches(w,graph,blocked,valid,note){
    const r=w.r,limit=upper(Math.max(r.first,r.second));
    note("Checking the mapped ways…");
    const d=await directory();valid();
    const roads=await cuts(graph,d,blocked,valid),search=searches(graph,d,blocked,valid);
    note("Locating approaches on both sides of the exclusions…");
    const up=await search(roads.up,limit,true),down=await search(roads.down,limit,false);
    const {revise,prefix}=screening(graph,search,up,down,valid);
    const onward=new Map(),initial=new Map();
    for(let h=0;h<L.homes.length;h++){
      if(w.t.offset[h]!==w.t.offset[h+1]&&prefix(graph.a+h)<=upper(r.second)){
        onward.set(graph.a+h,transfersAt(w,h));
      }
    }
    // Keep the changes outside the requested area too. A later test of room
    // must reserve all national incumbents before assigning displaced residents.
    const points=L.points[r.level];
    for(let i=0;i<points.length;i++){
      const [idx,link]=entry(r,i);
      if(link&&prefix(idx)<=upper(r.first)){
        initial.set(idx,entries(w,{idx,link,state:L.states[points[i][0].slice(0,2)]}));
      }
    }
    note("Rechecking directed transfers from "+fmt(onward.size)+" possible first stops…");
    const [changed,b]=await revise(onward,graph.a+graph.b,r.second);
    note("Rechecking trips from "+fmt(initial.size)+" possible origins…");
    const [incoming,a]=await revise(initial,graph.a,r.first);
    const outgoing=new Map();
    for(const [id,rows] of changed)outgoing.set(id-graph.a,rows);
    return {incoming,outgoing,lines:roads.lines,exclusions:roads.exclusions,
      search:{first:a,second:b,upstream:up.size,downstream:down.size}};
  }

  const cases=["intact","listings","roads","combined"];
  const causes=["listings_only","roads_only","either_alone","joint_only"];
  const legs=["first_only","second_only","either_leg","both_legs"];
  const metrics=["centers","residents",...cases,...cases.map(k=>k+"_pairs"),...cases.map(k=>k+"_single"),
    ...causes,...legs,"lost","switched","detour","unchanged","fewer","newly_exposed","one_left",
    "longer","shorter","equal","extra_resident_m","saved_resident_m"];
  const empty=()=>Object.fromEntries(metrics.map(k=>[k,0]));
  const exact=(p,q)=>p===q||!!(same(p,q)&&p[1]===q[1]&&p[3]===q[3]);
  const equal=(a,b)=>a.pairs===b.pairs&&a.first===b.first&&a.singleEnd===b.singleEnd&&exact(a.p,b.p);
  const effect=(a,b)=>!a.p?"already_out":!b.p?"lost":!same(a.p,b.p)?"switched":exact(a.p,b.p)?"unchanged":"detour";

  // Keep the existing ranked table. A prefix count handles arbitrary listing exclusions
  // with a binary search, even when a center has millions of possible combinations.
  function choices(w,patch){
    const {r,t,homes,ends}=w,filtered=ends.counts.removed>0;
    const live=filtered?new Uint32Array(t.offset.at(-1)+1):null;
    if(filtered)for(let i=0;i<live.length-1;i++)live[i+1]=live[i]+1-ends.off[second.id[t.valid[i]]];
    const revised=new Map();
    for(const [h,row] of patch.outgoing){
      revised.set(h,[row,filtered?row.filter(([j])=>!ends.off[j]):row]);
    }
    return (incoming,closed,suspended)=>{
      let p=null,pairs=0,first=0,multiple=false;
      for(const [h,a] of incoming){
        if(suspended&&homes.off[h])continue;
        const row=closed&&revised.get(h)?.[+suspended],limit=r.budget-a;
        let count,j,b;
        if(row){
          let lo=0,hi=row.length;
          while(lo<hi){
            const mid=(lo+hi)>>>1;
            if(row[mid][1]<=limit)lo=mid+1;else hi=mid;
          }
          if(!lo)continue;
          count=lo;[j,b]=row[0];
        }else{
          const start=t.offset[h],stop=t.offset[h+1];
          if(start===stop)continue;
          const nearest=suspended?t.live[h]:t.valid[start];
          if(nearest<0||second.m[nearest]>limit)continue;
          let lo=start,hi=stop;
          while(lo<hi){
            const mid=(lo+hi)>>>1;
            if(second.m[t.valid[mid]]<=limit)lo=mid+1;else hi=mid;
          }
          count=suspended&&filtered?live[lo]-live[start]:lo-start;
          j=second.id[nearest];b=second.m[nearest];
          check(count>0,"Missing first reachable transfer");
        }
        pairs+=count;first++;
        if(count>1||p&&p[2]!==j)multiple=true;
        if(!p||r.total&&a+b<total(p))p=[h,a,j,b];
      }
      return {p,pairs,first,singleEnd:!!first&&!multiple,single:first===1||!!first&&!multiple};
    };
  }

  function account(t){
    const sum=keys=>keys.reduce((n,k)=>n+t[k],0);
    check(t.combined+sum(causes)===t.intact&&t.intact<=t.residents&&t.combined+t.lost===t.listings
      &&t.combined+t.listings_only+t.joint_only===t.roads&&sum(legs)===t.lost&&t.lost===t.roads_only+t.joint_only
      &&t.unchanged+t.switched+t.detour===t.combined&&t.longer+t.shorter+t.equal===t.combined
      &&Math.max(t.one_left,t.newly_exposed)<=t.fewer-t.lost&&t.fewer<=t.listings
      &&t.combined_single-t.newly_exposed<=t.listings_single&&t.listings_single<=t.combined_single-t.newly_exposed+t.lost
      &&cases.every(k=>t[k+"_single"]<=t[k])&&metrics.every(k=>Number.isSafeInteger(t[k])&&t[k]>=0),
      "The road impact counts do not balance");
  }

  function track(a,b,group,pos,n,dependence,activity){
    const before=pos?a.singleEnd:a.first===1,after=pos?b.singleEnd:b.first===1;
    function item(records,key){
      const rows=records[group];
      if(!rows.has(key))rows.set(key,{key,before:0,overlap:0,after:0,joint_only:0,left:0,arrived:0,lost:0,net:0});
      return rows.get(key);
    }
    if(before){
      const v=item(dependence,a.p[pos]);v.before+=n;
      if(!b.p)v.overlap+=n;
      else check(after&&b.p[pos]===a.p[pos],"Necessary listing changed");
    }
    if(after){
      const v=item(dependence,b.p[pos]);v.after+=n;
      if(!before)v.joint_only+=n;
    }
    if(a.p&&(!b.p||a.p[pos]!==b.p[pos])){
      const old=item(activity,a.p[pos]);old.left+=n;old.net-=n;
      if(!b.p)old.lost+=n;
      else{
        const received=item(activity,b.p[pos]);received.arrived+=n;received.net+=n;
      }
    }
  }

  function count(t,n,c,reason){
    const a=c.listings,b=c.combined,action=effect(a,b);
    let cause=null;
    t.centers++;t.residents+=n;
    for(const k of cases){
      t[k]+=n*!!c[k].p;t[k+"_pairs"]+=c[k].pairs;t[k+"_single"]+=n*c[k].single;
    }
    check(b.pairs<=Math.min(a.pairs,c.roads.pairs)&&Math.max(a.pairs,c.roads.pairs)<=c.intact.pairs,
      "Road exclusions added qualifying journeys");
    if(c.intact.p&&!b.p){
      cause=a.p?(c.roads.p?"joint_only":"roads_only"):(c.roads.p?"listings_only":"either_alone");
      t[cause]+=n;
    }
    const exposed=!!b.p&&b.single&&!a.single;
    if(a.p){
      t[action]+=n;
      if(b.pairs<a.pairs)t.fewer+=n;
      if(!b.p)t[reason]+=n;
      else{
        if(exposed)t.newly_exposed+=n;
        if(b.pairs===1&&a.pairs>1)t.one_left+=n;
        const diff=total(b.p)-total(a.p);
        check(!same(a.p,b.p)||a.p[1]<=b.p[1]&&a.p[3]<=b.p[3],"A road closure shortened a fixed pair");
        t[diff>0?"longer":diff<0?"shorter":"equal"]+=n;
        t[diff>0?"extra_resident_m":"saved_resident_m"]+=Math.abs(diff)*n;
      }
    }
    return {effect:action,loss:cause,road_stage:reason,newly_exposed:exposed};
  }

  function assessImpact(w,row,patch,pick){
    const orig=entries(w,row),incoming=patch.incoming.get(row.idx)||orig;
    const mixed=w.homes.counts.removed>0||w.ends.counts.removed>0;
    const sameRoads=incoming===orig&&!orig.some(([h])=>patch.outgoing.has(h));
    const intact=pick(orig,false,false),listings=mixed?pick(orig,false,true):intact;
    const roads=sameRoads?intact:pick(incoming,true,false);
    const combined=mixed?(sameRoads?listings:pick(incoming,true,true)):roads;
    check(exact(intact.p,row.main)&&exact(listings.p,row.after),"Road comparison differs from the applied journey");
    let reason=null;
    if(listings.p&&!combined.p){
      const a=!!pick(incoming,false,true).p,b=!!pick(orig,true,true).p;
      reason=legs[stages.indexOf(stage(a,b))];
    }
    return {intact,listings,roads,combined,reason};
  }

  async function analyze(w,graph,ids,valid,note){
    const blocked=new Set(ids);
    check(ids.length&&ids.length===blocked.size&&ids.every(k=>Number.isInteger(k)&&k>0&&k<4294967296),
      "Choose distinct positive way IDs.");
    const patch=await patches(w,graph,blocked,valid,note);
    const pick=choices(w,patch);
    const counties=new Map(),changed=[],groups=["homes","ends"],dependence={homes:new Map(),ends:new Map()};
    const movement={homes:new Map(),ends:new Map()};
    let i=0;
    for(const row of w.rows){
      if(i%25000===0){
        note("Checking both stages · "+fmt(i)+" of "+fmt(w.rows.length)+" centers");
        await pause();valid();
      }
      i++;
      const k=row.county,n=row.p[1],c=assessImpact(w,row,patch,pick);
      if(!counties.has(k))counties.set(k,empty());
      const result=count(counties.get(k),n,c,c.reason);
      if(c.listings.p)for(let q=0;q<groups.length;q++){
        track(c.listings,c.combined,groups[q],q*2,n,dependence,movement);
      }
      if(!equal(c.intact,c.roads)||!equal(c.listings,c.combined))changed.push({row,...c,...result});
    }
    const totals=empty(),dependencies={},movements={};
    for(const t of counties.values()){
      account(t);
      for(const k of metrics)totals[k]+=t[k];
    }
    account(totals);
    check(totals.intact===w.stats.a.covered&&totals.listings===w.stats.a.after&&totals.residents===w.stats.a.residents,
      "The road experiment covers a different population");
    for(const group of groups){
      const byId=(a,b)=>L[group][a.key][0]<L[group][b.key][0]?-1:L[group][a.key][0]===L[group][b.key][0]?0:1;
      dependencies[group]=[...dependence[group].values()].filter(v=>v.joint_only||v.overlap)
        .sort((a,b)=>b.joint_only-a.joint_only||b.overlap-a.overlap||byId(a,b));
      movements[group]=[...movement[group].values()].sort((a,b)=>b.net-a.net||byId(a,b));
      check(movements[group].reduce((n,v)=>n+v.net,0)===-totals.lost
        &&movements[group].reduce((n,v)=>n+v.lost,0)===totals.lost
        &&dependencies[group].every(v=>v.before-v.overlap===v.after-v.joint_only),
        "The listing changes do not balance");
    }
    const weights={};
    for(const key of ["lost","joint_only","switched","newly_exposed","combined"]){
      let lower=0,upper=0,proportional=0;
      for(const [k,t] of counties){
        const d=L.deaths[k][w.r.year-2021];
        if(t[key]===t.residents)lower+=d;
        if(t[key])upper+=d;
        proportional+=d*t[key]/t.residents;
      }
      weights[key]={lower,upper,proportional:Math.round(proportional*1000)/1000};
    }
    function inspect(row){
      const summary=assessImpact(w,row,patch,pick);
      return {row,...summary,...count(empty(),row.p[1],summary,summary.reason)};
    }
    return {patch,totals,counties,dependencies,movements,changed,weights,inspect};
  }

  function witness(w,v,patch){
    const graph=new Map(),costs=new Map(),best=[],r=w.r;
    for(const [h,a] of patch.incoming.get(v.row.idx)||entries(w,v.row)){
      if(w.homes.off[h])continue;
      const row=new Map();
      for(const [j,b] of patch.outgoing.get(h)||transfersAt(w,h)){
        if(a+b>r.budget)break;
        if(!w.ends.off[j])row.set(j,b);
      }
      if(row.size){
        graph.set(h,row);costs.set(h,a);
        best.push({p:[h,a,...row.entries().next().value],choices:row.size});
      }
    }
    if(r.total)best.sort((a,b)=>total(a.p)-total(b.p));
    const {pairs,cut}=independent(graph);
    check(best.length===v.combined.first&&best.reduce((n,k)=>n+k.choices,0)===v.combined.pairs
      &&exact(best[0]?.p??null,v.combined.p)&&(pairs.length===1)===v.combined.single,"Closure witness differs");
    return {best,cut,pairs:pairs.map(([h,j])=>[h,costs.get(h),j,graph.get(h).get(j)])};
  }
  return {init,analyze,witness,cases,entries,transfersAt,patches};
})();
