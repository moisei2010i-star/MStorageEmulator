function require(value,message){if(!value)throw new Error(message);}
function visit(node,fn){fn(node);var children=node.children||[];for(var i=0;i<children.length;i++)visit(children[i],fn);}
function stage(n){
 if(n===0){ui.creationWizard.open();ui.creationHeadCount.value=8;ui.creationWear.checked=true;ui.creationWearLife.text="5";
  var config=ui.creationWizard.candidate;require(config.heads===8&&config.wear_enabled&&config.wear_limit===5,"Creation controls missing");require(lab.validateConfig(config).ok,"New settings invalid");ui.creationWizard.close();
  require(lab.command({cmd:"configure",ids:[0,1],values:{heads:8,wear_enabled:true,wear_limit:5,wear_spread:0,weak_start:50,weak_retries:0}}).ok,"Live config failed");window.healthMap=true;
 }else if(n===1){
  var seen=0;visit(ui.diskGrid.contentItem,function(node){if(node.objectName==="diskPlatter"){require(node.healthMode,"Health toggle did not affect all visible disks");require(node.renderedHeads===8,"Eight mechanisms not drawn");seen++;}});require(seen===2,"Expected two visible test disks");
  window.checked=[0,1];ui.mediaFaultDialog.open();require(!ui.mediaFaultConfirm.checked,"Fault injection not explicitly confirmed");ui.mediaFaultFirst.text="8";ui.mediaFaultCount.text="4";ui.mediaFaultDamage.value=100;ui.mediaFaultConfirm.checked=true;ui.applyMediaFault.clicked();
 }else if(n===2){
  require(!lab.busy,"Fault map did not finish saving");require(lab.state.disks[0].health.bad===4&&lab.state.disks[1].health.bad===4,"Faults missing on selected disks");
  for(var id=0;id<2;id++){var map=lab.command({cmd:"health_map",id:id,maxRows:8});require(map.ok,"Health map failed");var red=false;for(var r=0;r<map.data.length;r++)for(var c=0;c<map.data[r].health.length;c++)if(map.data[r].health[c]===1)red=true;require(red,"Bad sector not red on HDD "+id);}
  ui.sectorDetail.open();ui.sectorMode.currentIndex=2;ui.exactSectorGrid.goTo(8);
 }else if(n===3){require(ui.exactSectorGrid.healthMode,"Microscope health view inactive");require(ui.exactSectorGrid.selectedInfo.damage===100,"Wrong exact sector health");require(ui.exactSectorGrid.selectedInfo.rewrites===0,"Manual damage invented rewrite counts");
 }else if(n===4){ui.sectorDetail.close();ui.physicalSettings.open();ui.liveHeadCount.value=2;ui.liveWear.checked=false;ui.physicalSettings.applied();ui.physicalSettings.close();
 }else if(n===5){require(lab.state.disks[0].config.heads===2&&!lab.state.disks[0].config.wear_enabled,"Live head/wear change failed");require(lab.state.disks[0].health.bad===4,"Disabling wear healed bad sectors");
  visit(ui.diskGrid.contentItem,function(node){if(node.objectName==="diskPlatter")require(node.renderedHeads===2,"Old heads still drawn while idle");});
  require(lab.canClose(),"Unexpected attached devices");console.log("PASS: creation/live head and wear settings, 8->2 rendered mechanisms, explicit multi-disk fault confirmation, persistent red health maps and exact damaged sector view");}
}
