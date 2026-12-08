var gridPath="/tmp/msl05-inline-grid-ui-"+Date.now();
function assert(ok,message){if(!ok)throw new Error(message);}
function stage(n){
 if(n===0){
  window.switchSection("ssd");window.ssdScale=1;
  var cfg=lab.command({cmd:"ssd_defaults"}).data;
  cfg.capacity=8*1048576;cfg.page=4096;cfg.pages_per_block=64;cfg.blocks=40;cfg.channels=2;
  assert(lab.createSsdProject(gridPath,"Inline NAND",1,false,64,cfg),"create isolated grid fixture");
  ui.ssdPanel.exactPages=true;ui.ssdPanel.pagePixels=0;ui.ssdPanel.fetch();
 }
 if(n===1){
  assert(ui.ssdPanel.gridInfo.states.length===2560,"all physical pages, no aggregate tiles");
  assert(ui.nandMap.grid.states.length===2560,"GPU uses compact physical states");
  ui.ssdPanel.pagePixels=2;ui.ssdPanel.fetch();
 }
 if(n===2){
  assert(ui.nandMap.cellPixels===2,"actual 2 pixel page size");
  assert(ui.ssdPanel.gridInfo.states.length===2560,"zoom out invents no extra pages");
  ui.ssdPanel.pagePixels=48;ui.ssdPanel.gridFirst=100;ui.ssdPanel.fetch();
 }
 if(n===3){
  assert(ui.ssdPanel.gridInfo.first===100,"viewport follows exact physical address");
  assert(ui.ssdPanel.gridInfo.count<=ui.ssdPanel.gridCount,"only visible pages loaded");
  assert(ui.nandMap.cellPixels===48,"zoom in changes GPU page size");
  ui.ssdPanel.inspectGrid(0,true);
 }
 if(n===4){
  assert(ui.ssdPanel.inspected.index===100&&ui.ssdPanel.inspected.state==="free","hover resolves exact page metadata");
  ui.ssdPanel.zoomPages(-120);assert(Math.abs(ui.ssdPanel.pagePixels-38.4)<0.001,"wheel zoom");
  ui.ssdPanel.panPages(100);assert(ui.ssdPanel.gridFirst>100,"drag pans physical pages");
  ui.ssdOverviewButton.clicked();assert(!ui.ssdPanel.exactPages&&ui.ssdPanel.overview,"whole SSD returns in same canvas");
 }
 if(n===5){
  assert(ui.nandMap.cells.length===2560,"overview covers whole NAND");
  assert(lab.closeProject(),"close grid project safely");
  print("PASS: inline exact NAND, 2px pages, zoom, pan, physical hover, bounded viewport, same-canvas overview");
 }
}
