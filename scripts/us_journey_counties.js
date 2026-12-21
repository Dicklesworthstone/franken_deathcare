// One additional service county at a time, conditional on the current suspensions.
// Only counties touched by the chosen surviving pair can break all of a center's options.
const countyRisk=(()=>{
  const metrics=["affected","rerouted","lost","additional","outside","other_state",...stages];
  const empty=()=>Object.fromEntries(metrics.map(key=>[key,0]));
  const sortNames={lost:"Most losing access",additional:"Loss despite backups",outside:"From other counties",
    other_state:"From other states",joint_only:"Only both stages together",rerouted:"Most reassigned",affected:"Most using either stop"};
  let active;
  function start(w){
    const sites=new Map(Object.keys(L.counties).map(k=>[k,empty()])),flows=new Map();
    const {t,homes,ends}=w;
    const another=new Int32Array(t.live.length).fill(-1),outside=new Int32Array(t.live.length).fill(-1);
    for(let h=0;h<t.live.length;h++){
      const best=t.live[h];
      if(best<0||homes.off[h])continue;
      const k=L.ends[second.id[best]][3];
      for(let z=t.offset[h];z<t.offset[h+1];z++){
        const v=t.valid[z],j=second.id[v];
        if(v===best||ends.off[j])continue;
        if(another[h]<0)another[h]=second.m[v];
        if(L.ends[j][3]!==k){outside[h]=second.m[v];break}
      }
    }
    w.countyLoss={sites,flows,another,outside};
  }
  function recordShock(w,row,k,mask){
    const {sites,flows}=w.countyLoss,home=row.county,n=row.p[1];
    if(!flows.has(k))flows.set(k,new Map());
    const origins=flows.get(k);
    if(!origins.has(home))origins.set(home,empty());
    const flow=origins.get(home),lost=!(mask&4);
    const status=lost?stage(mask&1,mask&2):"rerouted";
    for(const tally of [sites.get(k),flow]){
      tally.affected+=n;tally[status]+=n;
      if(lost){
        tally.lost+=n;
        if(!row.ctySingle)tally.additional+=n;
        if(k!==home)tally.outside+=n;
        if(k.slice(0,2)!==home.slice(0,2))tally.other_state+=n;
      }
    }
    const rank=status==="joint_only"?0:!lost?3:row.ctySingle?2:1;
    if(flow.example===undefined||rank<flow.rank||rank===flow.rank&&(n>flow.size||n===flow.size&&row.p[0]<flow.example)){
      flow.example=row.p[0];flow.rank=rank;flow.size=n;
    }
    if(!lost)return;
    if(row.ctyLoss)row.ctyDouble=true;
    row.ctyLoss=true;
    (row.ctyBreaks??=[]).push(k);
    if(status==="joint_only")row.ctyJoint=true;
    if(home!==k)row.ctyOut=true;
    if(home.slice(0,2)!==k.slice(0,2))row.ctyFar=true;
  }
  function assessRisk(w,row){
    if(!row.after)return;
    const {t,r,homes,countyLoss:c}=w,[u,,v]=row.after,a=L.homes[u][3],b=L.ends[v][3];
    let extraHome=false,extraEnd=false,left=0,right=0;
    // Three bits record whether some pair survives removing homes, ends or both.
    function flags(k,x,y,other){
      const home=k!==x,end=k!==y||other;
      return (home?1:0)|(end?2:0)|(home&&end?4:0);
    }
    for(let i=first.ptr[row.idx];i<first.ptr[row.idx+1]&&first.m[i]<=r.first;i++){
      const h=first.id[i],j=t.live[h],limit=r.budget-first.m[i];
      if(j<0||homes.off[h]||second.m[j]>limit||!includesHome(w,h,row.state))continue;
      const x=L.homes[h][3],y=L.ends[second.id[j]][3],other=c.outside[h]>=0&&c.outside[h]<=limit;
      extraHome||=h!==u;
      extraEnd||=second.id[j]!==v||c.another[h]>=0&&c.another[h]<=limit;
      left|=flags(a,x,y,other);
      if(a!==b)right|=flags(b,x,y,other);
      if(left===7&&(a===b||right===7)&&extraHome&&extraEnd)break;
    }
    row.ctySingle=!extraHome||!extraEnd;
    recordShock(w,row,a,left);
    if(a!==b)recordShock(w,row,b,right);
    check(!row.ctySingle||row.ctyLoss,"Missing county dependency");
  }
  function finish(w){
    const {sites,flows}=w.countyLoss,a=w.stats.a;
    let lost=0;
    for(const [k,unit] of sites){
      check(unit.lost+unit.rerouted===unit.affected&&unit.affected<=a.after
        &&unit.lost===stages.reduce((s,key)=>s+unit[key],0)&&unit.joint_only<=unit.additional,
        "County outcomes differ");
      lost+=unit.lost;
      if(!flows.has(k))continue;
      const aggregate=empty();
      for(const row of flows.get(k).values())for(const key of metrics)aggregate[key]+=row[key];
      check(metrics.every(key=>aggregate[key]===unit[key]),"County flows differ");
    }
    check(a.ctySingle+a.ctyAdditional===a.ctyLoss&&a.ctyLoss+a.ctyDouble===lost
      &&a.ctyFar<=a.ctyOut&&a.ctyOut<=a.ctyLoss&&a.ctyLoss<=a.after,"County exposures differ");
  }

  function test(k,code){
    if(!ready())return;
    const expected=world.stats.a.lost+world.countyLoss.sites.get(k).lost;
    $("drop").value=k;expand("shock",true);enableShocks();
    $("measure").value="lost";$("countyPanel").open=false;
    run({prefer:code}).then(()=>{
      if($("app").hidden)return;
      if(world.r.drop!==k||world.stats.a.lost!==expected){
        errorState(new Error("Replayed county loss differs"));return;
      }
      $("mapCard").scrollIntoView({block:"start"});
    }).catch(errorState);
  }
  function show(k,scroll=false){
    active=k;
    const detail=$("countyImpact"),{r,countyLoss:c}=world,d=c.sites.get(k);
    detail.replaceChildren();
    for(const btn of $("countyRanking").querySelectorAll("[data-county]")){
      btn.setAttribute("aria-pressed",String(btn.dataset.county===k));
    }
    if(!d){detail.append(one("p","No matching service county.","sub"));return}
    const flows=[...(c.flows.get(k)||[])].sort((a,b)=>b[1].lost-a[1].lost||b[1].affected-a[1].affected||a[0].localeCompare(b[0]));
    detail.append(one("p","Remove both stages in "+k,"kicker"),one("h3",place(k)));
    if(!d.affected){
      detail.append(one("p","No chosen pair here uses a listing in this county.","sub"));
    }else{
      const text=one("p");
      text.append(one("strong",fmt(d.lost)+" lose all pairs")," and "+fmt(d.rerouted)+" switch. Of those lost, "+
        fmt(d.outside)+" live elsewhere, including "+fmt(d.other_state)+" in another state.");
      const grid=table(["County of residence","Lost","Reassigned","Example"]);
      for(const [home,v] of flows){
        insert(grid.body,[place(home),fmt(v.lost),fmt(v.rerouted),
          action(v.example,()=>choose(world.stats.byCode.get(v.example),true),"link")]);
      }
      const host=one("div",null,"table");host.append(grid.table);
      detail.append(text,one("p",fmt(d.first_only)+" lose all options from the first stage alone, "+
        fmt(d.second_only)+" from the second alone, "+fmt(d.either_alone)+" from either, "+
        fmt(d.joint_only)+" only when both go.","sub"),host);
      const intro=one("p","Select a GEOID to inspect the current pair before removing this county.","sub");
      detail.append(intro);
      if(!r.drop&&r.stages==="both"){
        detail.append(action("Apply this county loss",()=>{
          const p=focus?.after,current=p&&(L.homes[p[0]][3]===k||L.ends[p[2]][3]===k);
          test(k,current?focus.p[0]:flows[0][1].example);
        },"primary"));
      }else detail.append(one("p","The current county or single-stage setting already uses the disruption controls. "+
        "Clear it to apply this separate county loss on the map.","sub"));
    }
    if(scroll)detail.scrollIntoView({block:"nearest"});
  }
  function list(reset=false){
    if(!world)return;
    const q=clean($("countySearch").value),key=$("countyOrder").value;
    const candidates=[...world.countyLoss.sites].filter(([k,d])=>q?clean(place(k)+" "+k).includes(q):d.affected>0);
    candidates.sort(([a,x],[b,y])=>y[key]-x[key]||y.lost-x.lost||a.localeCompare(b));
    const headings={lost:"Lost",additional:"With backups",outside:"From elsewhere",joint_only:"Joint only",
      other_state:"Other states",rerouted:"Reassigned",affected:"Using a stop"};
    const fields=[...new Set([key,"lost","additional","outside","joint_only"])];
    const grid=table(["Service county",...fields.map(k=>headings[k])]);
    grid.table.tHead.rows[0].cells[1].setAttribute("aria-sort","descending");
    const host=$("countyRanking"),more=action("Show more",page);
    let position=0;
    function page(){
      const end=Math.min(position+40,candidates.length);
      while(position<end){
        const [k,d]=candidates[position++],chooseCounty=action(place(k),()=>show(k,true),"link");
        chooseCounty.dataset.county=k;
        chooseCounty.setAttribute("aria-pressed",String(k===active));
        insert(grid.body,[chooseCounty,...fields.map(field=>fmt(d[field]))]);
      }
      more.hidden=position===candidates.length;
      $("countyShown").textContent=fmt(position)+" of "+fmt(candidates.length)+
        (candidates.length===1?" service county":" service counties");
    }
    host.replaceChildren(grid.table,more);host.scrollTop=0;
    page();
    show(reset||!candidates.some(([k])=>k===active)?candidates[0]?.[0]:active);
  }
  function display(){
    const a=world.stats.a;
    $("countyLabel").textContent=fmt(a.ctyAdditional)+" exposed despite individual backups";
    const items=[["ctyLoss","Lose all pairs under at least one county loss"],["ctyAdditional","Of these, survive any one listing loss"],
      ["ctyOut","Depend on a different county"],["ctyFar","Depend on another state"]];
    const figures=$("countyFigures");figures.replaceChildren();
    for(const [key,label] of items){
      const button=action("",()=>{
        if(!ready())return;
        savedView.clear();$("measure").value=key;drawMap();switchRank(world.r.county?"centers":"counties");
        $("mapCard").scrollIntoView({block:"start"});
      });
      button.append(one("strong",fmt(a[key])),one("span",label));figures.append(button);
    }
    $("countySummary").textContent="Start from "+fmt(a.after)+" residents with a pair under the current settings. "+
      fmt(a.ctySingle)+" already rely on a single listing. "+(a.ctyDouble?fmt(a.ctyDouble)+
      " would lose access if either of two counties went offline. ":"")+
      "Each figure counts residents once. Select a figure to map where they live.";
    $("countySearch").value="";
    if($("countyPanel").open)list(true);
    else $("countyImpact").replaceChildren();
  }
  function explain(row){
    const box=$("countyStory");
    box.replaceChildren();
    if(!row.after)return;
    if(!row.ctyLoss){
      box.textContent="At least one pair survives any single service county loss.";
      return;
    }
    box.append(row.ctyDouble?"All pairs require listings in both counties. Removing either breaks every pair. Choose ":
      "All remaining pairs depend on ");
    for(const [i,k] of row.ctyBreaks.entries()){
      if(i)box.append(" or ");
      box.append(action(place(k),()=>{
        if(!ready())return;
        $("countyPanel").open=true;
        $("countySearch").value=k;
        list(true);
        $("countyPanel").scrollIntoView({block:"start"});
      },"link"));
    }
    box.append(".");
  }
  function init(){
    selectOptions($("countyOrder"),Object.entries(sortNames));
    $("countySearch").oninput=()=>list(true);
    $("countyOrder").onchange=()=>list(true);
    $("countyPanel").ontoggle=()=>{if($("countyPanel").open)list(true)};
  }
  return {start,assessRisk,finish,display,explain,init};
})();
