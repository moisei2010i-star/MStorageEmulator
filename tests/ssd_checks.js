var path="/tmp/msl05-ssd-ui-"+Date.now();
function assert(ok,message){if(!ok)throw new Error(message);}
function stage(n){
 if(n===0){
  assert(window.title==="MStorageEmulator","application title");
  assert(lab.projectRoot().indexOf("MechanicalStorageLab05")>=0,"isolated project root");
  window.switchSection("ssd");ui.ssdPanel.exactPages=false;window.ssdScale=0.65;
  assert(window.uiScale!==undefined,"independent HDD scale retained");
  var cfg=lab.command({cmd:"ssd_defaults"}).data;
  cfg.capacity=8*1048576;cfg.page=4096;cfg.pages_per_block=256;cfg.blocks=12;cfg.channels=2;
  assert(lab.createSsdProject(path,"GUI SSD",1,false,64,cfg),"create SSD");
 }
 if(n===1){
  assert(lab.state.kind==="ssd"&&lab.state.disks.length===1,"SSD snapshot");
  assert(window.section==="ssd"&&ui.ssdPanel.visible,"SSD view active");
  var cfg=JSON.parse(JSON.stringify(lab.state.disks[0].config));cfg.program_us=1234;lab.configureSsd(0,cfg);
 }
 if(n===2){
  assert(!lab.busy,"async SSD settings finished");assert(lab.state.disks[0].config.program_us===1234,"settings applied");
  assert(lab.closeProject(),"close SSD flush");lab.openProject(path);
 }
 if(n===3){
  assert(lab.state.disks[0].config.program_us===1234,"settings persisted in NAND metadata");
  assert(lab.state.disks[0].written===0,"no fake writes");
  window.ssdScale=1.6;ui.ssdPanel.fetch();ui.ssdWizard.open();
 }
 if(n===4){
  assert(ui.ssdWizard.visible,"creation wizard visible");assert(ui.ssdWizard.width*window.ssdScale<=window.width&&ui.ssdWizard.height*window.ssdScale<=window.height,"SSD wizard fits at 160%");
  assert(ui.nandMap.cells.length===3072,"entire NAND page map fits in one view");
  assert(ui.nandMap.width>0&&ui.nandMap.height>0,"GPU map laid out");
  assert(ui.nandMap.cells[0].state==="free","map reports actual free NAND");
  assert(ui.ssdCapacityPreset.model.length===15,"14 doubling capacities and custom option");
  for(var ci=1;ci<ui.ssdCapacityPreset.model.length;ci++){
   ui.ssdCapacityPreset.activated(ci);
   var mib=128*Math.pow(2,ci-1);
   assert(Number(ui.ssdCapacity.text)===mib,"capacity doubling preset "+ci);
   assert(Number(ui.ssdPhysicalBlocks.text)===Math.ceil(mib*1.25)+2,"NAND block count matches capacity and 25% reserve");
  }
  assert(Number(ui.ssdCapacity.text)===1048576,"1 TiB endpoint");
  ui.ssdReserveCapacity.value=7;
  assert(Number(ui.ssdPhysicalBlocks.text)===Math.ceil(1048576*1.07)+2,"reserve percentage recalculates geometry");
  ui.ssdCapacityPreset.activated(1);ui.ssdReserveCapacity.value=25;
  ui.ssdPageBytes.text="4096";
  assert(Number(ui.ssdPhysicalBlocks.text)===642,"changing page size recalculates NAND");
  ui.ssdPageBytes.text="16384";
  assert(ui.ssdPanel.filteredPresets.length===47,"47 SSD profiles");
  ui.ssdBrandFilter.currentIndex=ui.ssdBrandFilter.model.indexOf("ADATA");assert(ui.ssdPanel.filteredPresets.length===6,"ADATA filter includes XPG");
  ui.ssdBrandFilter.currentIndex=ui.ssdBrandFilter.model.indexOf("Micron");assert(ui.ssdPanel.filteredPresets.length===12,"Micron filter includes Crucial");
  ui.ssdBrandFilter.currentIndex=ui.ssdBrandFilter.model.indexOf("Samsung");ui.ssdTierFilter.currentIndex=3;ui.ssdBusFilter.currentIndex=4;
  assert(ui.ssdPanel.filteredPresets.length===1&&ui.ssdPanel.filteredPresets[0].name==="Samsung 9100 PRO","combined brand/tier/interface filters");
  ui.ssdBrandFilter.currentIndex=0;ui.ssdTierFilter.currentIndex=0;ui.ssdBusFilter.currentIndex=0;
  ui.ssdPresetSearch.text="9100";
  assert(ui.ssdPanel.filteredPresets.length===1,"model search");
  ui.ssdPanel.applyPreset(ui.ssdPanel.filteredPresets[0]);
  assert(ui.ssdPanel.chosenPreset.name==="Samsung 9100 PRO","apply named preset");
  assert(ui.ssdPanel.chosenPreset.source.indexOf("samsung.com")>=0,"official provenance");
  ui.ssdPresetSearch.text="not-a-real-ssd";
  assert(ui.ssdPanel.filteredPresets.length===0,"empty search safe");
  assert(ui.ssdPanel.overview,"whole SSD is default");
  assert(ui.ssdPanel.mapInfo.covered_end===3072,"last NAND page included");
  assert(ui.nandMap.height<window.height/window.ssdScale,"map fits viewport without scrolling");
  ui.ssdExpandMap.clicked();assert(ui.ssdPanel.mapExpanded,"expand map hides panels");
  ui.ssdExpandMap.clicked();assert(!ui.ssdPanel.mapExpanded,"restore panels");
  ui.ssdPresetSearch.text="Micron";assert(ui.ssdPanel.filteredPresets.length>=10,"Micron and Crucial searchable");
  ui.ssdPresetSearch.text="ADATA";assert(ui.ssdPanel.filteredPresets.length===6,"ADATA and XPG searchable");
  ui.ssdPresetSearch.text="";
  assert(window.ssdScale===1.6,"independent SSD scale state");
  assert(ui.nandMap.cells[0].temperature!==undefined,"physical NAND thermal node in map");
  ui.ssdCapacity.text="0";ui.ssdCreateButton.clicked();
  assert(ui.ssdWizard.visible&&ui.ssdCapacity.text==="0","invalid SSD creation retains the open form and input");
  assert(lab.error.length>0,"Russian validation error shown");
  ui.mainErrorDialog.close();lab.clearError();ui.ssdCapacity.text="128";
  ui.ssdPanel.zoomCell(100);assert(!ui.ssdPanel.overview&&ui.ssdPanel.first===100,"exact click zoom retains physical address");
  ui.ssdOverviewButton.clicked();assert(ui.ssdPanel.overview&&ui.ssdPanel.first===0,"whole NAND restored without scroll");
  ui.ssdWizard.close();ui.ssdTemperatures.open();
 }
 if(n===5){
  assert(ui.ssdTemperatures.visible,"component temperatures dialog");
  assert(lab.state.disks[0].stats.package_temps.length===2,"two physical NAND package temperatures");
  ui.ssdTemperatures.close();
  assert(lab.closeProject(),"close before profile creation");
  ui.ssdWizard.open();ui.ssdProjectPath.text=path+"-profile";
  ui.ssdCreateButton.clicked();
  assert(!ui.ssdWizard.visible,"wizard preset actually creates SSD");
  assert(lab.state.disks[0].config.profile_name==="Samsung 9100 PRO","preset provenance persisted");
  assert(lab.state.disks[0].config.channels===8&&lab.state.disks[0].config.program_us===450,"preset affects engine parameters");
  assert(lab.closeProject(),"close preset SSD");lab.openProject(path+"-profile");
  assert(lab.state.disks[0].config.profile_name==="Samsung 9100 PRO","preset survives reopen");
  ui.ssdPanel.overview=true;window.ssdScale=1;window.uiScale=1;window.switchSection("hdd");assert(window.section==="hdd","HDD/SSD switch");assert(!lab.state.disks,"project closed safely");
  assert(lab.presets().length===60,"HDD profiles preserved");
  print("PASS: isolated SSD GUI, create, settings/reopen, GPU map, no synthetic data, HDD switch");
 }
}
