import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import MechanicalLab 1.0
import "SsdPresets.js" as Presets

Item {
 id: root
 signal requestHdd()
 property var drives: lab.state.kind==="ssd"?(lab.state.disks||[]):[]
 property int selected: 0
 Shortcut{sequence:"Escape";enabled:root.visible&&root.mapExpanded;onActivated:root.mapExpanded=false}
 property bool exactPages: true
 onExactPagesChanged:if(exactPages){pageMode=true;lastGridKey="";fetch()}
 property real pagePixels: Math.max(0,Math.min(128,Number(lab.preference("ssdPagePixels",0))))
 onPagePixelsChanged:lab.setPreference("ssdPagePixels",pagePixels)
 property real panRemainder: 0
 property double gridFirst: 0
 property var gridInfo: ({})
 property string lastGridKey: ""
 property double gridInspectedAddress: -1
 property bool gridPinned: false
 property string inspectedKey: ""
 property double physicalPages: Number(cfg.blocks||0)*Number(cfg.pages_per_block||0)
 property int gridColumns: Math.max(1,Math.min(4096,pagePixels>0?Math.floor(nandMap.width/pagePixels):Math.ceil(Math.sqrt(Math.min(physicalPages,524288)*Math.max(1,nandMap.width)/Math.max(1,nandMap.height)))))
 property int gridCount: Math.max(1,Math.min(524288,pagePixels>0?gridColumns*Math.ceil(nandMap.height/pagePixels):physicalPages))
 function gridKey(){return mapKey()+":"+gridFirst+":"+gridCount}
 function fetchGrid(){
  if(gridCount>0&&lastGridKey!==gridKey())lab.requestSsdGrid(selected,gridFirst,gridCount);
  var key=mapKey()+":"+gridInspectedAddress;
  if(gridInspectedAddress>=0&&inspectedKey!==key)lab.requestSsdMap(selected,gridInspectedAddress,1,true,false);
 }
 function inspectGrid(i,pin){
  if(Number(gridInfo.first)!==gridFirst||gridPinned&&!pin)return;if(pin)gridPinned=true;
  var n=(gridInfo.states||"").length;if(i<0||i>=n)return;
  var address=Number(gridInfo.first)+i;if(address!==gridInspectedAddress){gridInspectedAddress=address;inspectedKey="";inspected=({})}fetchGrid();
 }
 function zoomPages(delta){
  var size=pagePixels>0?pagePixels:Math.min(nandMap.width/Math.max(1,nandMap.columns),nandMap.height/Math.max(1,Math.ceil(Math.max(1,physicalPages)/Math.max(1,nandMap.columns))));
  if(!exactPages){gridFirst=root.inspected.index!==undefined?(pageMode?root.inspected.index:root.inspected.index*cfg.pages_per_block):first;}
  exactPages=true;pagePixels=Math.max(2,Math.min(128,size*Math.pow(1.25,delta/120)));fetch();
 }
 function panPages(pixels){if(!exactPages)return;var size=pagePixels>0?pagePixels:Math.max(2,nandMap.height/Math.max(1,Math.ceil(Math.min(physicalPages,524288)/gridColumns)));
  panRemainder+=pixels;var rows=Math.trunc(panRemainder/size);if(!rows)return;panRemainder-=rows*size;gridFirst=Math.max(0,Math.min(Math.max(0,physicalPages-gridCount),gridFirst+rows*gridColumns));fetch();}
 onGridCountChanged:if(exactPages)fetch()
 onGridFirstChanged:{gridPinned=false;inspectedKey="";lastGridKey="";gridInspectedAddress=-1;inspected=({})}
 property bool overview: true
 property bool mapExpanded: false
 property bool showDetails: false
 property int mapBudget: 16384
 property int mapCount: overview?mapBudget:2048
 property var mapInfo: ({})
 property string lastMapKey: ""
 property string mapError: ""
 property double totalAddresses: pageMode?Number(cfg.blocks||0)*Number(cfg.pages_per_block||0):Number(cfg.blocks||0)
 onOverviewChanged:{lastMapKey="";first=0;inspected=({});cells=[];fetch()}
 onMapBudgetChanged:fetch()
 function phase(v){return ({idle:qsTranslate("MStorage", "Простой"),read:qsTranslate("MStorage", "Чтение"),write:qsTranslate("MStorage", "Запись"),flush:qsTranslate("MStorage", "Сохранение"),trim:"TRIM",error:qsTranslate("MStorage", "Ошибка"),erase:qsTranslate("MStorage", "Стирание"),"gc-read":qsTranslate("MStorage", "GC: чтение"),"gc-write":qsTranslate("MStorage", "GC: запись")})[v]||v||qsTranslate("MStorage", "Простой")}
 function stateText(v){return ({free:qsTranslate("MStorage", "Свободно"),valid:qsTranslate("MStorage", "Действующие данные"),stale:qsTranslate("MStorage", "Устаревшие данные"),mixed:qsTranslate("MStorage", "Смешанный блок / диапазон"),bad:qsTranslate("MStorage", "Неисправно")})[v]||v}
 function inspectText(){var c=inspected;if(c.index===undefined)return root.exactPages?qsTranslate("MStorage", "Наведите на страницу для точного адреса. Клик закрепляет выбор; колесо меняет масштаб, перетаскивание перемещает карту."):qsTranslate("MStorage", "Наведите на диапазон для адреса и состава. Клик открывает каждую страницу в этой же карте.");
  return (pageMode?qsTranslate("MStorage", "Страницы "):qsTranslate("MStorage", "Блоки "))+c.index+(c.end>c.index+1?"…"+(c.end-1):"")+" · "+stateText(c.state)+
  qsTranslate("MStorage", " · действующих ")+c.valid_pages+qsTranslate("MStorage", " / устаревших ")+c.stale_pages+qsTranslate("MStorage", " / свободных ")+c.free_pages+" / bad "+c.bad_pages+
  " · T "+Number((root.stats.package_temps||[])[c.thermal_node]||c.temperature).toFixed(1)+" °C · P/E max "+c.cycles+qsTranslate("MStorage", " · износ ")+Number(c.wear*100).toFixed(1)+"%"+
  (c.lpn!==null&&c.lpn!==undefined?" · LPN "+c.lpn+" / LBA "+c.lpn*cfg.page/cfg.sector:"");}
 function zoomCell(i){exactPages=false;showCell(i);if(i<0||i>=cells.length)return;var c=cells[i];var address=pageMode?c.index:c.index*cfg.pages_per_block;
  overview=false;pageMode=true;first=address;firstAddress.text=String(first);fetch();}
 property var filteredPresets: uiLanguage.code && Presets.catalog.map(function(p) {
  return Object.assign({}, p, {displayName: uiLanguage.text(p.name), displayBrand: uiLanguage.text(p.brand), displayTier: uiLanguage.text(p.tier), displayNote: uiLanguage.text(p.note)})
 }).filter(function(p){var q=search.text.toLowerCase();return (brandFilter.currentIndex===0||p.displayBrand===brandFilter.currentText||(brandFilter.currentText==="ADATA"&&p.brand==="ADATA / XPG")||(brandFilter.currentText==="Micron"&&p.brand==="Crucial"))&&(tierFilter.currentIndex===0||p.displayTier===tierFilter.currentText)&&(busFilter.currentIndex===0||p.bus===busFilter.currentText)&&(p.displayName+" "+p.name+" "+p.displayBrand+" "+p.nand+" "+p.displayNote).toLowerCase().indexOf(q)>=0})
 property var chosenPreset: null
 property bool presetModified: chosenPreset!==null && (channels.value!==chosenPreset.channels||nand.currentText!==chosenPreset.nand||root.number(readTime.text)!==chosenPreset.read||root.number(writeTime.text)!==chosenPreset.write||root.number(eraseTime.text)!==chosenPreset.erase||root.number(life.text)!==chosenPreset.pe||iface.currentIndex!==["SATA","Gen3","Gen4","Gen5"].indexOf(chosenPreset.bus))
 function recalculateCapacity(){
  if(!autoCapacity||!autoCapacity.checked||!reserveCapacity||!cap||!page||!ppb||!blocks)return;
  var n=Presets.blocksFor(root.number(cap.text),root.number(page.text),root.number(ppb.text),reserveCapacity.value);
  if(n>0)blocks.text=String(n);
 }
 Component.onCompleted:recalculateCapacity()
 function applyPreset(p){
  chosenPreset=p;channels.value=p.channels;nand.currentIndex=nand.model.indexOf(p.nand);
  iface.currentIndex=["SATA","Gen3","Gen4","Gen5"].indexOf(p.bus);
  bus.text=[550,3500,7000,14000][iface.currentIndex];readTime.text=p.read;writeTime.text=p.write;eraseTime.text=p.erase;life.text=p.pe;
  name.text=p.name;
 }

 property var disk: drives[Math.min(selected,drives.length-1)]||({})
 property var cfg: disk.config||({})
 property var stats: disk.stats||({})
 property var cells: []
 property var inspected: ({})
 property double first: 0
 onFirstChanged:firstAddress.text=String(first)
 property string mapSocket: disk.socket||""
 onMapSocketChanged:{gridInfo=({});lastGridKey="";gridFirst=0;gridInspectedAddress=-1;lastMapKey="";mapError="";cells=[];inspected=({});mapInfo=({});first=0;fetch()}
 property bool pageMode: true
 property bool mapBusy: false
 function number(v){return Number(String(v).trim().replace(",","."))}
 function fmt(v){return (Number(v||0)/1048576).toFixed(2)+" MiB"}
 function showCell(i){inspected=(i>=0&&i<cells.length)?cells[i]:({})}
 function mapKey(){return [mapSocket,first,mapCount,pageMode,overview,stats.host_write,stats.trimmed,stats.erase_count,stats.bad_blocks,cfg.pe_limit,cfg.wear_spread,cfg.seed,colors.currentIndex===3?Math.floor(Number(disk.time||0)):0].join(":")}
 function fetch(){if(!visible||!drives.length)return;if(exactPages){fetchGrid();return}if(lastMapKey===mapKey())return;lab.requestSsdMap(selected,first,mapCount,pageMode,overview)}
 onSelectedChanged:{lastMapKey="";first=0;cells=[];inspected=({});mapInfo=({});fetch()}
 onPageModeChanged:{lastMapKey="";first=0;cells=[];fetch()}
 Connections{target:lab;
 function onSsdGridChanged(){var r=lab.ssdGridState;if(!exactPages||r._id!==selected||Number(r._first)!==gridFirst||r._count!==gridCount)return;
  if(r.ok&&r.data){gridInfo=r.data;mapError="";lastGridKey=JSON.stringify(r.data.state_stamp)===JSON.stringify([stats.host_write,stats.trimmed,stats.erase_count,stats.bad_blocks,cfg.pe_limit,cfg.wear_spread,cfg.seed])?gridKey():"";}else mapError=r.error||qsTranslate("MStorage", "Не удалось обновить страницы NAND");
 }
 function onSsdMapChanged(){var r=lab.ssdMapState;
 if(exactPages){if(r._id===selected&&Number(r._first)===gridInspectedAddress&&r._count===1&&r.ok&&r.data&&r.data.cells){inspected=r.data.cells[0]||({});inspectedKey=JSON.stringify(r.data.state_stamp)===JSON.stringify([stats.host_write,stats.trimmed,stats.erase_count,stats.bad_blocks,cfg.pe_limit,cfg.wear_spread,cfg.seed])?mapKey()+":"+gridInspectedAddress:"";}return;}
if(r._id!==selected||Number(r._first)!==first||r._pages!==pageMode||r._count!==mapCount||r._overview!==overview)return;if(r.ok&&r.data&&!r.data.busy){lastMapKey=JSON.stringify(r.data.state_stamp)===JSON.stringify([stats.host_write,stats.trimmed,stats.erase_count,stats.bad_blocks,cfg.pe_limit,cfg.wear_spread,cfg.seed])?mapKey():"";mapError="";mapInfo=r.data;var oldIndex=inspected.index;cells=r.data.cells||[];inspected=({});for(var i=0;i<cells.length;i++)if(cells[i].index===oldIndex){inspected=cells[i];break}mapBusy=false}else {mapBusy=false;mapError=r.error||qsTranslate("MStorage", "Карта временно недоступна; выполняется повтор запроса")}}}
 Timer{interval:500;running:root.visible&&root.drives.length>0;repeat:true;onTriggered:root.fetch()}
 component Caption:Label{color:"#8da5ba";font.pixelSize:12;wrapMode:Text.Wrap}
 component Field:ColumnLayout{property string caption:"";property alias text:input.text;Layout.fillWidth:true;Layout.minimumWidth:0;Caption{text:parent.caption}TextField{id:input;Layout.fillWidth:true;Layout.minimumWidth:0;selectByMouse:true}}
 component Card:Rectangle{color:"#142230";radius:8;border.color:"#2b4356"}
 RowLayout{
  anchors.fill:parent;anchors.margins:10;spacing:8
  ColumnLayout{
   spacing:4;visible:!root.mapExpanded;Layout.preferredWidth:260;Layout.minimumWidth:260;Layout.maximumWidth:260;Layout.fillHeight:true
   Label{text:"SSD · NAND";color:"#50d6ce";font.pixelSize:22;font.bold:true}
   RowLayout{Button{text:"HDD";onClicked:root.requestHdd()}Button{text:"SSD · NAND";checkable:true;checked:true}}
   LanguagePicker{objectName:"ssdLanguagePicker";Layout.fillWidth:true}
   Caption{Layout.fillWidth:true;Layout.minimumWidth:0;text:qsTranslate("MStorage", "Физические страницы и FTL\nОбщий транспорт Linux NBD")}
   RowLayout{Layout.fillWidth:true;Layout.minimumWidth:0;Button{Layout.fillWidth:true;Layout.minimumWidth:0;text:"−";onClicked:win.adjustMainScale(win.ssdScale-0.05)}Button{Layout.fillWidth:true;Layout.minimumWidth:0;text:Math.round(win.ssdScale*100)+"%";onClicked:win.ssdScale=1}Button{Layout.fillWidth:true;Layout.minimumWidth:0;text:"＋";onClicked:win.adjustMainScale(win.ssdScale+0.05)}}
   Caption{Layout.fillWidth:true;Layout.minimumWidth:0;text:qsTranslate("MStorage", "Масштаб SSD · Ctrl + / − / 0")}
   Button{text:qsTranslate("MStorage", "＋ Создать SSD-проект");Layout.fillWidth:true;Layout.minimumWidth:0;onClicked:create.open()}
   Button{text:qsTranslate("MStorage", "Открыть проект…");Layout.fillWidth:true;Layout.minimumWidth:0;onClicked:openProject.open()}
   Button{text:qsTranslate("MStorage", "Показать проект в папке");Layout.fillWidth:true;Layout.minimumWidth:0;enabled:drives.length>0;onClicked:lab.openProjectFolder(lab.state.path)}
   Button{text:qsTranslate("MStorage", "Удалить проект");Layout.fillWidth:true;Layout.minimumWidth:0;enabled:drives.length>0&&!lab.busy;onClicked:win.confirmProjectDeletion(lab.state.path)}
   Button{text:qsTranslate("MStorage", "Настроить выбранный SSD");Layout.fillWidth:true;Layout.minimumWidth:0;enabled:drives.length>0;onClicked:tune.open()}
   ListView{Layout.fillWidth:true;Layout.minimumWidth:0;Layout.fillHeight:true;clip:true;model:root.drives;spacing:4
    delegate:Card{required property int index;required property var modelData;width:ListView.view.width;height:56;border.color:root.selected===index?"#50d6ce":"#2b4356"
     Column{anchors.fill:parent;anchors.margins:7;spacing:3;Label{text:"SSD "+(index+1)+" · "+(modelData.config.nand||"");color:"#e0edf7"}Caption{text:root.fmt(modelData.config.capacity)+" · "+root.phase(modelData.phase)}}
     MouseArea{anchors.fill:parent;onClicked:root.selected=index}
    }
   }
   Button{text:qsTranslate("MStorage", "Температуры компонентов");Layout.fillWidth:true;Layout.minimumWidth:0;enabled:drives.length>0;onClicked:temperatures.open()}
   Caption{Layout.fillWidth:true;Layout.minimumWidth:0;text:root.cfg.profile_name?qsTranslate("MStorage", "Профиль: ")+win.localized(root.cfg.profile_name):qsTranslate("MStorage", "Пользовательская модель")}
   Caption{Layout.fillWidth:true;Layout.minimumWidth:0;text:qsTranslate("MStorage", "Контроллер v0.5: FIFO, одна команда на SSD. Каналы NAND параллельны внутри команды. DRAM/SLC-кэш и другие FTL ещё не реализованы.")}
  }
  ColumnLayout{
   Layout.fillWidth:true;Layout.fillHeight:true;spacing:6
   Label{visible:!root.mapExpanded;text:drives.length?(lab.state.manifest.name||qsTranslate("MStorage", "SSD-проект")):qsTranslate("MStorage", "Эмуляция SSD");color:"#e3edf7";font.pixelSize:24}
   Flow{visible:!root.mapExpanded;Layout.fillWidth:true;Layout.preferredHeight:childrenRect.height;spacing:8
    Button{text:"Rootless · NBD";enabled:drives.length>0&&!lab.busy&&!lab.storage.devices;onClicked:win.showRootless()}
    Button{text:"Native · Linux";enabled:drives.length>0&&!lab.busy&&!win.attached();onClicked:connectDialog.open()}
    Button{text:qsTranslate("MStorage", "Монтировать FS");enabled:!!lab.storage.devices&&!lab.mountPath&&!lab.busy;onClicked:lab.mountFilesystems()}
    Button{text:"Dolphin ↗";enabled:!!lab.mountPath;onClicked:lab.openFolder()}
    Button{text:qsTranslate("MStorage", "Разметить в KDE");enabled:!!lab.storage.devices&&!lab.busy;onClicked:lab.openPartitionManager()}
    Button{text:qsTranslate("MStorage", "Безопасно отключить");enabled:!!lab.storage.devices&&!lab.busy;onClicked:lab.disconnectDevices()}
    Button{text:qsTranslate("MStorage", "Закрыть проект");enabled:drives.length>0&&!lab.busy;onClicked:lab.closeProject()}
   }
   Caption{visible:!root.mapExpanded;text:lab.busy?win.localized(lab.systemMessage):lab.mountPath?qsTranslate("MStorage", "Смонтировано: ")+lab.mountPath:drives.length?win.localized(disk.transport):qsTranslate("MStorage", "Создайте новый SSD. Старые проекты 0.1 здесь не открываются на запись.");Layout.fillWidth:true}
   Caption{visible:!!win.localized(root.disk.error);Layout.fillWidth:true;color:"#ff7c85";text:win.localized(root.disk.error)||""}
   GridLayout{visible:root.showDetails&&!root.mapExpanded&&drives.length>0&&root.height>=680;Layout.fillWidth:true;columns:root.width>1300?3:2;rowSpacing:6;columnSpacing:12
    Label{Layout.fillWidth:true;wrapMode:Text.Wrap;text:"R/W: "+root.fmt((root.disk.rates||{}).read)+"/s · "+root.fmt((root.disk.rates||{}).write)+"/s · "+Number((root.disk.rates||{}).iops||0).toFixed(1)+" IOPS";color:"#e0edf7"}
    Label{Layout.fillWidth:true;wrapMode:Text.Wrap;text:"HOST READ  "+root.fmt(disk.read);color:"#6fbaff"}
    Label{Layout.fillWidth:true;wrapMode:Text.Wrap;text:"HOST WRITE  "+root.fmt(disk.written);color:"#ffb768"}
    Label{Layout.fillWidth:true;wrapMode:Text.Wrap;text:"NAND WRITE  "+root.fmt(stats.nand_write);color:"#a4d4da"}
    Label{Layout.fillWidth:true;wrapMode:Text.Wrap;text:"WAF  "+Number(disk.waf||0).toFixed(2);color:"#a4d4da"}
    Label{Layout.fillWidth:true;wrapMode:Text.Wrap;text:"p50/p95/p99  "+[disk.p50||0,disk.p95||0,disk.p99||0].map(function(v){return (v*1000).toFixed(2)}).join(" / ")+" ms";color:"#c9d8e5"}
    Label{Layout.fillWidth:true;wrapMode:Text.Wrap;text:"GC: "+(stats.gc_moved||0)+qsTranslate("MStorage", " страниц · стираний ")+(stats.erase_count||0);color:"#c9d8e5"}
    Label{Layout.fillWidth:true;wrapMode:Text.Wrap;text:"P/E max  "+(stats.max_cycles||0)+" · bad "+(stats.bad_blocks||0);color:"#c9d8e5"}
    Label{Layout.fillWidth:true;wrapMode:Text.Wrap;text:qsTranslate("MStorage", "T контроллер/NAND (модель): ")+Number(stats.controller_temp||0).toFixed(1)+" / "+Number(stats.nand_temp||0).toFixed(1)+" °C";color:"#d9af78"}
    Label{Layout.fillWidth:true;wrapMode:Text.Wrap;text:qsTranslate("MStorage", "Превышение NAND-deadline, сумма: ")+Number((stats.simulation_lag||0)*1000).toFixed(1)+" ms";color:"#849bad"}
   }
   Caption{visible:!root.mapExpanded&&drives.length>0&&(!root.showDetails||root.height<680);Layout.fillWidth:true;text:"R/W "+root.fmt((root.disk.rates||{}).read)+"/s · "+root.fmt((root.disk.rates||{}).write)+"/s · GC "+(root.stats.erase_count||0)+qsTranslate("MStorage", " · записано ")+root.fmt(root.stats.host_write)+" · T "+Number(root.stats.controller_temp||0).toFixed(1)+qsTranslate("MStorage", " °C (модель)")}
   Card{visible:root.showDetails&&!root.mapExpanded&&drives.length>0&&root.height>=720;Layout.fillWidth:true;Layout.preferredHeight:100
    RowLayout{anchors.fill:parent;anchors.margins:12
     Rectangle{Layout.preferredWidth:150;Layout.fillHeight:true;color:"#234854";radius:6;Column{anchors.centerIn:parent;Label{text:qsTranslate("MStorage", "КОНТРОЛЛЕР");color:"#76e2d5";font.bold:true}Caption{text:root.phase(root.disk.phase)}Caption{text:"FTL · page-level"}Caption{text:Number(root.stats.controller_temp||0).toFixed(1)+qsTranslate("MStorage", " °C (модель)")}}}
     Flow{Layout.fillWidth:true;Layout.preferredHeight:childrenRect.height;spacing:6
      Repeater{model:(root.disk.channels||[]).slice(0,32)
       Rectangle{required property int index;required property var modelData;property string shownPhase:modelData.phase==="idle"?(modelData.recent||"idle"):modelData.phase;width:80;height:32;radius:4;color:shownPhase==="write"||shownPhase==="gc-write"?"#ac733c":shownPhase==="read"||shownPhase==="gc-read"?"#315e96":shownPhase==="erase"?"#7f4f92":"#273c4d";Label{anchors.centerIn:parent;text:"CH "+index+" · "+(modelData.phase==="idle"?(modelData.recent?"◦":"—"):"●");color:"#e4edf6";font.pixelSize:11}}
      }
     }
     Caption{text:root.cfg.channels+qsTranslate("MStorage", " каналов\n")+(root.cfg.channels*root.cfg.chips_per_channel)+qsTranslate("MStorage", " микросхем\n● сейчас · ◦ недавно\n")+(root.stats.readonly?qsTranslate("MStorage", "ТОЛЬКО ЧТЕНИЕ"):"Write-through")}
    }
   }
   Flow{visible:drives.length>0;Layout.fillWidth:true;Layout.preferredHeight:childrenRect.height;spacing:6
    Button{objectName:"ssdOverviewButton";text:qsTranslate("MStorage", "Весь SSD");highlighted:!root.exactPages&&root.overview;onClicked:{root.exactPages=false;root.overview=true;root.lastMapKey="";root.fetch()}}
    Button{objectName:"ssdExactPages";text:qsTranslate("MStorage", "Каждая страница");highlighted:root.exactPages;onClicked:{root.exactPages=true;root.pagePixels=0;root.gridFirst=0;root.lastGridKey="";root.fetch()}}
    ComboBox{id:level;visible:!root.exactPages;width:185;currentIndex:root.pageMode?1:0;model:[qsTranslate("MStorage", "Блоки стирания"),qsTranslate("MStorage", "Страницы NAND")];onActivated:root.pageMode=currentIndex===1}
    ComboBox{id:colors;width:155;model:[qsTranslate("MStorage", "Состав данных"),qsTranslate("MStorage", "Износ"),qsTranslate("MStorage", "Каналы"),qsTranslate("MStorage", "Температура"),qsTranslate("MStorage", "Чтение / запись")]}
    ComboBox{id:density;visible:!root.exactPages;objectName:"ssdDensity";width:175;model:[qsTranslate("MStorage", "512 плиток"),qsTranslate("MStorage", "2 048 плиток"),qsTranslate("MStorage", "8 192 плитки"),qsTranslate("MStorage", "16 384 плитки")];currentIndex:3;onActivated:root.mapBudget=[512,2048,8192,16384][currentIndex]}
    TextField{id:firstAddress;visible:!root.exactPages&&!root.overview;text:"0";width:140;placeholderText:qsTranslate("MStorage", "Физический адрес");onAccepted:{root.first=Math.min(Math.max(0,root.totalAddresses-1),Math.max(0,Math.floor(Number(text)||0)));text=String(root.first);root.fetch()}}
    Button{visible:!root.exactPages&&!root.overview;text:"◀";width:42;onClicked:{root.first=Math.max(0,root.first-root.mapCount);firstAddress.text=root.first;root.fetch()}}
    Button{visible:!root.exactPages&&!root.overview;text:"▶";width:42;onClicked:{root.first=Math.min(Math.max(0,root.totalAddresses-root.mapCount),root.first+root.mapCount);firstAddress.text=root.first;root.fetch()}}
    Button{visible:root.exactPages;text:"−";onClicked:root.zoomPages(-120)}
    Slider{id:pageSize;objectName:"ssdPageZoom";visible:root.exactPages;width:145;from:2;to:128;stepSize:1;value:root.pagePixels>0?root.pagePixels:Math.max(2,nandMap.width/Math.max(1,root.gridColumns));onMoved:{root.pagePixels=value;root.fetch()}}
    Button{visible:root.exactPages;text:"＋";onClicked:root.zoomPages(120)}
    TextField{id:gridAddress;objectName:"ssdGridAddress";visible:root.exactPages;width:145;placeholderText:qsTranslate("MStorage", "Номер страницы");onAccepted:{root.gridFirst=Math.min(Math.max(0,root.physicalPages-1),Math.max(0,Math.floor(Number(text)||0)));root.fetch()}}
    Button{visible:root.exactPages;text:"◀";onClicked:{root.gridFirst=Math.max(0,root.gridFirst-root.gridCount);root.fetch()}}
    Button{visible:root.exactPages;text:"▶";onClicked:{root.gridFirst=Math.min(Math.max(0,root.physicalPages-root.gridCount),root.gridFirst+root.gridCount);root.fetch()}}
    Button{visible:root.exactPages&&root.gridPinned;text:qsTranslate("MStorage", "Следить за указателем");onClicked:root.gridPinned=false}
    Button{objectName:"ssdExpandMap";text:root.mapExpanded?qsTranslate("MStorage", "Вернуть панели"):qsTranslate("MStorage", "Карта во всё окно");onClicked:root.mapExpanded=!root.mapExpanded}
    Button{visible:!root.mapExpanded;text:root.showDetails?qsTranslate("MStorage", "Скрыть показатели"):qsTranslate("MStorage", "Показатели и контроллер");onClicked:root.showDetails=!root.showDetails}
   }
   Caption{visible:drives.length>0;Layout.fillWidth:true;text:win.localized(root.mapError)?win.localized(root.mapError):root.mapBusy?qsTranslate("MStorage", "Обновление карты…"):(root.exactPages?qsTranslate("MStorage", "Каждая плитка — одна физическая страница · ")+Number(root.gridInfo.first||0)+"…"+(Number(root.gridInfo.first||0)+Number(root.gridInfo.count||0)-1)+" / "+root.physicalPages+qsTranslate("MStorage", " · колесо — масштаб, перетаскивание — перемещение · ")+(root.pagePixels>0?root.pagePixels.toFixed(1)+" px":qsTranslate("MStorage", "под размер окна")):((root.overview?qsTranslate("MStorage", "Вся NAND: "):qsTranslate("MStorage", "Участок: "))+root.mapInfo.first+"…"+(Number(root.mapInfo.covered_end||0)-1)+" / "+root.totalAddresses+" · "+root.cells.length+qsTranslate("MStorage", " плиток · ")+(root.mapInfo.stride>1?qsTranslate("MStorage", "одна плитка = до ")+root.mapInfo.stride+(root.pageMode?qsTranslate("MStorage", " страниц"):qsTranslate("MStorage", " блоков"))+qsTranslate("MStorage", " (агрегация)"):(root.pageMode?qsTranslate("MStorage", "каждая плитка — отдельная страница"):qsTranslate("MStorage", "каждая плитка — отдельный блок")))+qsTranslate("MStorage", " · без прокрутки")))}
   Card{Layout.fillWidth:true;Layout.fillHeight:true;Layout.minimumHeight:140
    NandView{id:nandMap;objectName:"nandMap";anchors.fill:parent;anchors.margins:3;clip:true;cells:root.exactPages?[]:root.cells;grid:root.exactPages?root.gridInfo:({});cellPixels:root.exactPages?root.pagePixels:0;columns:root.exactPages?root.gridColumns:Math.max(1,Math.ceil(Math.sqrt(root.cells.length*Math.max(1,width)/Math.max(1,height))));activity:root.disk.events||[];clock:Number(root.disk.time||0);mode:["state","wear","channel","temperature","activity"][colors.currentIndex];onSelected:function(i){if(root.exactPages)root.inspectGrid(i,true);else{root.showCell(i);root.gridFirst=root.pageMode?root.inspected.index:root.inspected.index*root.cfg.pages_per_block;root.pagePixels=32;root.exactPages=true;root.fetch()}};onHovered:function(i){if(root.exactPages)root.inspectGrid(i,false);else root.showCell(i)};onZoomed:function(delta){root.zoomPages(delta)};onPanned:function(pixels){root.panPages(pixels)}
     Rectangle{property double localIndex:root.gridInspectedAddress-Number(root.gridInfo.first||0);property real pw:root.pagePixels>0?root.pagePixels:nandMap.width/root.gridColumns;property real ph:root.pagePixels>0?root.pagePixels:nandMap.height/Math.max(1,Math.ceil((root.gridInfo.states||"").length/root.gridColumns));visible:root.exactPages&&root.gridPinned&&localIndex>=0&&localIndex<(root.gridInfo.states||"").length;x:(localIndex%root.gridColumns)*pw;y:Math.floor(localIndex/root.gridColumns)*ph;width:pw;height:ph;color:"transparent";border.color:"#f4f8ff";border.width:1;z:3}
     Repeater{model:root.exactPages&&root.pagePixels>=32?Math.min(1200,(root.gridInfo.states||"").length):0
      delegate:Text{required property int index;x:(index%root.gridColumns)*root.pagePixels+2;y:Math.floor(index/root.gridColumns)*root.pagePixels+2;width:root.pagePixels-4;height:root.pagePixels-4;text:String(Number(root.gridInfo.first||0)+index);font.pixelSize:Math.min(13,root.pagePixels/4);color:"#edf6ff";elide:Text.ElideRight;verticalAlignment:Text.AlignVCenter;horizontalAlignment:Text.AlignHCenter}
     }
    }
    ScrollBar{visible:root.exactPages;anchors.right:parent.right;anchors.top:parent.top;anchors.bottom:parent.bottom;orientation:Qt.Vertical;size:Math.min(1,root.gridCount/Math.max(1,root.physicalPages));position:root.gridFirst/Math.max(1,root.physicalPages);onPositionChanged:if(pressed){root.gridFirst=Math.floor(position*root.physicalPages);root.fetch()}}

    Label{visible:!root.drives.length;anchors.centerIn:parent;text:qsTranslate("MStorage", "Создайте или откройте SSD-проект");color:"#8da5ba"}
   }
   Flow{visible:drives.length>0;Layout.fillWidth:true;Layout.preferredHeight:childrenRect.height;spacing:14
    Repeater{model:[{c:"#29c7ae",t:qsTranslate("MStorage", "Действующие"),n:"valid_pages"},{c:"#b58b48",t:qsTranslate("MStorage", "Устаревшие"),n:"stale_pages"},{c:"#26394b",t:qsTranslate("MStorage", "Свободные"),n:"free_pages"},{c:"#ed5965",t:qsTranslate("MStorage", "Неисправные"),n:"bad_pages"}];delegate:Row{required property var modelData;spacing:5;Rectangle{width:10;height:10;anchors.verticalCenter:parent.verticalCenter;color:modelData.c}Caption{text:modelData.t+": "+Number((root.exactPages?root.gridInfo:root.mapInfo)[modelData.n]||0)}}}
    Caption{text:qsTranslate("MStorage", "Синий — чтение · яркий янтарный — запись · фиолетовый — стирание (события NAND, след 0,65 с)")}
   }
   Caption{Layout.fillWidth:true;text:root.inspectText()}
   Caption{visible:colors.currentIndex===3;Layout.fillWidth:true;text:qsTranslate("MStorage", "Температура микросхемы, к которой относится блок/страница: синий ≤25°C → жёлтый 55°C → красный ≥85°C. Это RC-расчёт, не датчик.")}
   Canvas{id:ssdGraph;visible:root.showDetails&&!root.mapExpanded&&root.height>=760;Layout.fillWidth:true;Layout.preferredHeight:65
    onPaint:{var ctx=getContext("2d");ctx.clearRect(0,0,width,height);var data=lab.history||[];var maximum=1;for(var i=0;i<data.length;i++)maximum=Math.max(maximum,data[i].read,data[i].write);var keys=["read","write"],colors=["#69bfff","#ffb768"];for(var k=0;k<2;k++){ctx.strokeStyle=colors[k];ctx.lineWidth=2;ctx.beginPath();for(var j=0;j<data.length;j++){var x=j*width/Math.max(1,data.length-1),y=height-4-(data[j][keys[k]]||0)/maximum*(height-8);if(j)ctx.lineTo(x,y);else ctx.moveTo(x,y);}ctx.stroke();}}
   }
   Connections{target:lab;function onHistoryChanged(){ssdGraph.requestPaint()}}
  }
 }
 FolderDialog{id:openProject;title:qsTranslate("MStorage", "Открыть SSD-проект 0.5");onAccepted:lab.openProject(decodeURIComponent(selectedFolder.toString().replace(/^file:\/\//,"")))}
 Dialog{
  id:create;objectName:"ssdWizard";parent:Overlay.overlay;scale:root.scale;transformOrigin:Popup.TopLeft;modal:true;title:qsTranslate("MStorage", "Новый SSD · настоящая NAND и FTL");width:Math.min(root.width-30,1000);height:Math.min(root.height-20,800);x:(parent.width-width*scale)/2;y:(parent.height-height*scale)/2
  onOpened:path.text=lab.projectRoot()+"/ssd-"+Date.now()
  footer:DialogButtonBox{Button{objectName:"ssdCreateButton";text:qsTranslate("MStorage", "Создать SSD-проект");DialogButtonBox.buttonRole:DialogButtonBox.ActionRole;onClicked:{var c=lab.command({cmd:"ssd_defaults"}).data;c.capacity=root.number(cap.text)*1048576;c.sector=Number(sector.currentText);c.page=root.number(page.text);c.pages_per_block=root.number(ppb.text);c.blocks=root.number(blocks.text);c.channels=channels.value;c.chips_per_channel=chips.value;c.dies_per_chip=dies.value;c.planes_per_die=planes.value;c.nand=nand.currentText;c.interface=iface.currentText;c.interface_mib=root.number(bus.text);c.read_us=root.number(readTime.text);c.program_us=root.number(writeTime.text);c.erase_us=root.number(eraseTime.text);c.wear_enabled=wear.checked;c.pe_limit=root.number(life.text);c.experimental=experiment.checked;c.profile_name=root.chosenPreset?root.chosenPreset.name+(root.presetModified?" (изменён пользователем)":""):"";c.profile_note=root.chosenPreset?root.chosenPreset.note:"";c.profile_source=root.chosenPreset?root.chosenPreset.source:"";if(root.chosenPreset){c.write_watts=root.chosenPreset.power;c.read_watts=root.chosenPreset.power*0.45;c.controller_mib=Number(bus.text);c.channel_mib=iface.currentIndex===0?200:iface.currentIndex===3?1200:800;}c.thermal_resistance=Number(cooling.currentValue);if(lab.createSsdProject(path.text,name.text,count.value,count.value>1,256,c)){root.selected=0;root.cells=[];create.close();root.fetch()}}}Button{text:qsTranslate("MStorage", "Отмена");DialogButtonBox.buttonRole:DialogButtonBox.RejectRole;onClicked:create.close()}}
  contentItem:ScrollView{clip:true;ColumnLayout{width:parent.width;spacing:12
   Caption{text:qsTranslate("MStorage", "Новые файлы NAND создаются отдельно. Подключение к Linux и создание файловой системы выполняются отдельными действиями.");Layout.fillWidth:true}
   TextField{id:search;objectName:"ssdPresetSearch";Layout.fillWidth:true;placeholderText:qsTranslate("MStorage", "Поиск SSD: модель, NAND, описание…")}
   RowLayout{Layout.fillWidth:true
    ComboBox{id:brandFilter;objectName:"ssdBrandFilter";model:uiLanguage.code && Presets.brands.map(function(brand) { return uiLanguage.text(brand) });Layout.fillWidth:true}
    ComboBox{id:tierFilter;objectName:"ssdTierFilter";model:[qsTranslate("MStorage", "Все классы"),qsTranslate("MStorage", "Бюджет"),qsTranslate("MStorage", "Массовый"),qsTranslate("MStorage", "Флагман"),qsTranslate("MStorage", "Серверный"),qsTranslate("MStorage", "Эксперимент")];Layout.fillWidth:true}
    ComboBox{id:busFilter;objectName:"ssdBusFilter";model:[qsTranslate("MStorage", "Все интерфейсы"),"SATA","Gen3","Gen4","Gen5"];Layout.fillWidth:true}
   }
   ComboBox{id:presetPicker;objectName:"ssdPresetPicker";Layout.fillWidth:true;model:root.filteredPresets;textRole:"displayName";displayText:currentIndex>=0?currentText:qsTranslate("MStorage", "Нет подходящих профилей");onActivated:root.applyPreset(root.filteredPresets[currentIndex])}
   Button{text:qsTranslate("MStorage", "Применить выбранный профиль");enabled:presetPicker.currentIndex>=0;onClicked:root.applyPreset(root.filteredPresets[presetPicker.currentIndex])}
   Caption{Layout.fillWidth:true;text:root.chosenPreset?(root.presetModified?qsTranslate("MStorage", "ПРОФИЛЬ ИЗМЕНЁН. "):"")+win.localized(root.chosenPreset.note):qsTranslate("MStorage", "Каталог: ")+Presets.catalog.length+qsTranslate("MStorage", " профилей. Выберите и примените профиль; ёмкость песочницы остаётся вашей.")}
   Caption{Layout.fillWidth:true;text:qsTranslate("MStorage", "Это профили по мотивам реальных семейств, не точная эмуляция SSD. Тайминги NAND, P/E, топология и тепло — учебные оценки. Нет DRAM/HMB/pSLC: рекламные пиковые скорости не воспроизводятся. Число каналов — параметр модели, не обещание производителя.")}
   Button{visible:!!root.chosenPreset&&!!root.chosenPreset.source;text:qsTranslate("MStorage", "Официальный источник ↗");onClicked:Qt.openUrlExternally(root.chosenPreset.source)}
   Caption{Layout.fillWidth:true;text:qsTranslate("MStorage", "Тайминги NAND, топология, P/E и тепловые параметры приблизительны.")}
   RowLayout{Caption{text:qsTranslate("MStorage", "Охлаждение (модель):")}ComboBox{id:cooling;textRole:"text";valueRole:"value";model:[{text:qsTranslate("MStorage", "Без радиатора · 12 K/W"),value:12},{text:qsTranslate("MStorage", "Радиатор · 6 K/W"),value:6},{text:qsTranslate("MStorage", "Обдув · 3 K/W"),value:3}]}}
   RowLayout{Layout.fillWidth:true;Field{id:name;caption:qsTranslate("MStorage", "Название");text:qsTranslate("MStorage", "SSD-эксперимент")}Field{id:path;objectName:"ssdProjectPath";caption:qsTranslate("MStorage", "Новая папка проекта")}}
   RowLayout{Layout.fillWidth:true
    ColumnLayout{Layout.fillWidth:true;Caption{text:qsTranslate("MStorage", "Готовый объём SSD · от 128 МиБ до 1 ТиБ")}
     ComboBox{id:capacityPreset;objectName:"ssdCapacityPreset";Layout.fillWidth:true;model:uiLanguage.code && Presets.capacities.map(function(capacity) { return {displayText: uiLanguage.text(capacity.text), mib: capacity.mib} });textRole:"displayText";currentIndex:{var value=root.number(cap.text);for(var i=1;i<Presets.capacities.length;i++)if(Presets.capacities[i].mib===value)return i;return 0}
      onActivated:function(index){if(index>0){autoCapacity.checked=true;cap.text=String(Presets.capacities[index].mib);root.recalculateCapacity()}}}
    }
    CheckBox{id:autoCapacity;objectName:"ssdAutoCapacity";text:qsTranslate("MStorage", "Автоматически рассчитать NAND");checked:true;onCheckedChanged:root.recalculateCapacity()}
    ColumnLayout{Caption{text:qsTranslate("MStorage", "Резерв сверх ёмкости, % + 2 блока")}SpinBox{id:reserveCapacity;objectName:"ssdReserveCapacity";from:0;to:100;value:25;editable:true;onValueChanged:root.recalculateCapacity()}}
   }
   Caption{Layout.fillWidth:true;text:qsTranslate("MStorage", "Объём задаётся в двоичных единицах: 1 ГиБ = 1024 МиБ. Пресет меняет число физических блоков и резерв; тип NAND, каналы и времена операций выбираются независимо. Образ растёт по мере записи, весь выбранный объём заранее не выделяется.")}
   GridLayout{columns:4;Layout.fillWidth:true
    Field{id:cap;objectName:"ssdCapacity";caption:qsTranslate("MStorage", "Логическая ёмкость, МиБ (свой объём)");text:"128";onTextChanged:root.recalculateCapacity()}
    ColumnLayout{Caption{text:qsTranslate("MStorage", "Сектор, байт")}ComboBox{id:sector;model:["512","4096"]}}
    Field{id:page;objectName:"ssdPageBytes";caption:qsTranslate("MStorage", "Страница NAND, байт");text:"16384";onTextChanged:root.recalculateCapacity()}
    Field{id:ppb;objectName:"ssdPagesPerBlock";caption:qsTranslate("MStorage", "Страниц в блоке стирания");text:"64";onTextChanged:root.recalculateCapacity()}
    Field{id:blocks;objectName:"ssdPhysicalBlocks";caption:qsTranslate("MStorage", "Физических блоков NAND");text:"162";enabled:!autoCapacity.checked}
    ColumnLayout{Caption{text:qsTranslate("MStorage", "Каналов")}SpinBox{id:channels;from:1;to:4096;value:4;editable:true}}
    ColumnLayout{Caption{text:qsTranslate("MStorage", "Микросхем на канал")}SpinBox{id:chips;from:1;to:1024;value:1;editable:true}}
    ColumnLayout{Caption{text:qsTranslate("MStorage", "Кристаллов на микросхему")}SpinBox{id:dies;from:1;to:128;value:1;editable:true}}
    ColumnLayout{Caption{text:qsTranslate("MStorage", "Плоскостей на кристалл")}SpinBox{id:planes;from:1;to:128;value:2;editable:true}}
    ColumnLayout{Caption{text:qsTranslate("MStorage", "Накопителей")}SpinBox{id:count;from:1;to:40;value:1;editable:true}}
    ColumnLayout{Caption{text:qsTranslate("MStorage", "Тип NAND · учебные профили")}ComboBox{id:nand;model:["SLC","MLC","TLC","QLC","PLC",qsTranslate("MStorage", "Пользовательский")];currentIndex:2;onActivated:{if(currentIndex<5){readTime.text=[20,40,50,80,120][currentIndex];writeTime.text=[150,350,600,1500,3000][currentIndex];eraseTime.text=[1500,2000,3000,5000,7000][currentIndex];life.text=[100000,10000,3000,1000,300][currentIndex]}}}}
    ColumnLayout{Caption{text:qsTranslate("MStorage", "Модель интерфейса")}ComboBox{id:iface;model:["SATA","NVMe PCIe 3.0 ×4","NVMe PCIe 4.0 ×4","NVMe PCIe 5.0 ×4",qsTranslate("MStorage", "Пользовательский")];currentIndex:1;onActivated:if(currentIndex<4)bus.text=[550,3500,7000,14000][currentIndex]}}
    Field{id:readTime;caption:qsTranslate("MStorage", "Чтение страницы, µs");text:"50"}
    Field{id:writeTime;caption:qsTranslate("MStorage", "Программирование страницы, µs");text:"600"}
    Field{id:eraseTime;caption:qsTranslate("MStorage", "Стирание блока, µs");text:"3000"}
    Field{id:bus;caption:qsTranslate("MStorage", "Предел интерфейса, MiB/s");text:"3500"}
    Field{id:life;caption:qsTranslate("MStorage", "Ресурс блока, P/E циклов");text:"3000"}
    CheckBox{id:wear;text:qsTranslate("MStorage", "Износ от стирания");checked:false}
    CheckBox{id:experiment;text:qsTranslate("MStorage", "Пометить экспериментальным");checked:false}
   }
   RowLayout{Button{text:qsTranslate("MStorage", "Пересчитать NAND");onClicked:{autoCapacity.checked=true;root.recalculateCapacity()}}Caption{text:qsTranslate("MStorage", "Физическая NAND: ")+root.fmt(root.number(blocks.text)*root.number(ppb.text)*root.number(page.text))+qsTranslate("MStorage", " · логически доступно ")+root.fmt(root.number(cap.text)*1048576)+qsTranslate("MStorage", " · при нескольких SSD создаётся RAID 0, полоса 256 KiB.");Layout.fillWidth:true}}
   Caption{text:qsTranslate("MStorage", "NBD остаётся NBD: SATA/PCIe — пределы модели, а не аппаратная эмуляция NVMe. Очередь команд пока FIFO ×1; страницы одной команды могут обслуживаться несколькими каналами. Кэш — write-through, подтверждение после NAND и атомарного сохранения FTL.");Layout.fillWidth:true}
  }}
 }
 Dialog{
  id:tune;property bool applying:false;parent:Overlay.overlay;scale:root.scale;transformOrigin:Popup.TopLeft;modal:true;title:qsTranslate("MStorage", "Настройки SSD ")+(root.selected+1);width:Math.min(root.width-40,850);height:Math.min(root.height-20,720);x:(parent.width-width*scale)/2;y:(parent.height-height*scale)/2
  onOpened:{tr.text=root.cfg.read_us;tw.text=root.cfg.program_us;te.text=root.cfg.erase_us;tc.text=root.cfg.channel_mib;tctl.text=root.cfg.controller_mib;tb.text=root.cfg.interface_mib;tcmd.text=root.cfg.command_us;tl.text=root.cfg.pe_limit;tspread.text=root.cfg.wear_spread;ti.text=root.cfg.idle_watts;tread.text=root.cfg.read_watts;ta.text=root.cfg.ambient;tp.text=root.cfg.write_watts;thr.text=root.cfg.thermal_resistance;thc.text=root.cfg.heat_capacity;ts.text=root.cfg.throttle_start;tf.text=root.cfg.throttle_end;twear.checked=root.cfg.wear_enabled}
  footer:DialogButtonBox{Button{text:tune.applying?qsTranslate("MStorage", "Применяется…"):qsTranslate("MStorage", "Применить");enabled:!lab.busy;DialogButtonBox.buttonRole:DialogButtonBox.ActionRole;onClicked:{var c=JSON.parse(JSON.stringify(root.cfg));c.read_us=root.number(tr.text);c.program_us=root.number(tw.text);c.erase_us=root.number(te.text);c.channel_mib=root.number(tc.text);c.controller_mib=root.number(tctl.text);c.interface_mib=root.number(tb.text);c.command_us=root.number(tcmd.text);c.pe_limit=root.number(tl.text);c.wear_spread=root.number(tspread.text);c.wear_enabled=twear.checked;c.idle_watts=root.number(ti.text);c.read_watts=root.number(tread.text);c.ambient=root.number(ta.text);c.write_watts=root.number(tp.text);c.thermal_resistance=root.number(thr.text);c.heat_capacity=root.number(thc.text);c.throttle_start=root.number(ts.text);c.throttle_end=root.number(tf.text);tune.applying=true;lab.configureSsd(root.selected,c)}}Button{text:qsTranslate("MStorage", "Закрыть");DialogButtonBox.buttonRole:DialogButtonBox.RejectRole;onClicked:tune.close()}}
  contentItem:ScrollView{clip:true;GridLayout{width:parent.width;columns:3
   Field{id:tr;caption:qsTranslate("MStorage", "Чтение страницы, µs")}Field{id:tw;caption:qsTranslate("MStorage", "Программирование, µs")}Field{id:te;caption:qsTranslate("MStorage", "Стирание, µs")}
   Field{id:tc;caption:qsTranslate("MStorage", "Канал NAND, MiB/s")}Field{id:tctl;caption:qsTranslate("MStorage", "Контроллер, MiB/s")}Field{id:tb;caption:qsTranslate("MStorage", "Интерфейс, MiB/s")}
   Field{id:tcmd;caption:qsTranslate("MStorage", "Обработка команды, µs")}Field{id:tl;caption:qsTranslate("MStorage", "Ресурс P/E")}Field{id:tspread;caption:qsTranslate("MStorage", "Разброс ресурса, %")}
   Field{id:ti;caption:qsTranslate("MStorage", "Мощность простоя, W")}Field{id:tread;caption:qsTranslate("MStorage", "Мощность чтения, W")}
   Field{id:ta;caption:qsTranslate("MStorage", "Окружение, °C (модель)")}Field{id:tp;caption:qsTranslate("MStorage", "Мощность записи, W")}Field{id:thr;caption:qsTranslate("MStorage", "Тепловое сопротивление, K/W")}
   Field{id:thc;caption:qsTranslate("MStorage", "Теплоёмкость, J/K")}Field{id:ts;caption:qsTranslate("MStorage", "Начало throttling, °C")}Field{id:tf;caption:qsTranslate("MStorage", "Полный throttling, °C")}
   CheckBox{id:twear;text:qsTranslate("MStorage", "Модель износа")}
   Caption{Layout.columnSpan:3;Layout.fillWidth:true;text:qsTranslate("MStorage", "Геометрия и число каналов защищены после создания. Изменения применяются между командами; уже начатый проход завершится по прежним параметрам. Тепло рассчитывается RC-моделью, а не датчиком ноутбука.")}
  }}
 }
 Dialog{
  id:temperatures;objectName:"ssdTemperatures";parent:Overlay.overlay;scale:root.scale;transformOrigin:Popup.TopLeft;modal:true;title:qsTranslate("MStorage", "Температуры компонентов · расчётная RC-модель");width:Math.min(root.width-30,760);height:Math.min(root.height-30,640);x:(parent.width-width*scale)/2;y:(parent.height-height*scale)/2;standardButtons:Dialog.Close
  contentItem:ColumnLayout{
   Label{text:qsTranslate("MStorage", "Контроллер: ")+Number(root.stats.controller_temp||0).toFixed(2)+" °C";color:"#ffb768"}
   Caption{Layout.fillWidth:true;text:"NAND max: "+Number(root.stats.nand_temp||0).toFixed(2)+qsTranslate("MStorage", " °C · начало ограничения: ")+root.cfg.throttle_start+qsTranslate("MStorage", " °C. Самый горячий узел влияет на реальную задержку. Нагрев распределяется по выполненным NAND-операциям.")}
   Caption{Layout.fillWidth:true;text:root.cfg.channels*root.cfg.chips_per_channel>256?qsTranslate("MStorage", "Большая топология: до 256 тепловых групп. Микросхемы объединены по (CH + chip × channels) modulo 256."):qsTranslate("MStorage", "Каждая микросхема NAND имеет отдельное тепловое состояние. Кристаллы и плоскости внутри неё используют её температуру.")}
   ListView{Layout.fillWidth:true;Layout.fillHeight:true;clip:true;model:root.stats.package_temps||[];delegate:Label{required property int index;required property var modelData;width:ListView.view.width;height:32;color:Number(modelData)>=root.cfg.throttle_start?"#ff746c":"#86d5cc";text:(root.cfg.channels*root.cfg.chips_per_channel>256?qsTranslate("MStorage", "Тепловая группа ")+index:"CH "+(index%root.cfg.channels)+" · NAND chip "+Math.floor(index/root.cfg.channels))+"   "+Number(modelData).toFixed(2)+" °C"}}
   Caption{Layout.fillWidth:true;text:qsTranslate("MStorage", "Собственных температур DRAM/кэша нет: эти компоненты пока не моделируются. Все температуры здесь рассчитаны, а не измерены на компьютере.")}
  }
 }
 Dialog{
  id:connectDialog;parent:Overlay.overlay;scale:root.scale;transformOrigin:Popup.TopLeft;title:qsTranslate("MStorage", "Подключение SSD / RAID");modal:true;width:570;x:(parent.width-width*scale)/2;y:(parent.height-height*scale)/2
  onOpened:{mode.currentIndex=lab.isVirginProject()?1:0;confirm.checked=false}
  contentItem:ColumnLayout{ComboBox{id:mode;Layout.fillWidth:true;model:[qsTranslate("MStorage", "Подключить существующую FS / RAID"),qsTranslate("MStorage", "Только NBD — разметить вручную"),qsTranslate("MStorage", "Создать ext4 на новых SSD")]}CheckBox{id:confirm;visible:mode.currentIndex===2;text:qsTranslate("MStorage", "Подтверждаю создание ext4 на новых виртуальных SSD")}Caption{Layout.fillWidth:true;text:qsTranslate("MStorage", "Физические накопители не выбираются. Помощник использует только сокеты этого проекта 0.5.")}}
  footer:DialogButtonBox{Button{text:qsTranslate("MStorage", "Подключить");enabled:mode.currentIndex!==2||confirm.checked;DialogButtonBox.buttonRole:DialogButtonBox.ActionRole;onClicked:{lab.connectDevices(mode.currentIndex===2,mode.currentIndex===1);connectDialog.close()}}Button{text:qsTranslate("MStorage", "Отмена");DialogButtonBox.buttonRole:DialogButtonBox.RejectRole;onClicked:connectDialog.close()}}
 }
}
