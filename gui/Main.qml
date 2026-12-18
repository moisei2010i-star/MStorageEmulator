import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import QtQuick.Window
import MechanicalLab 1.0

ApplicationWindow {
 id: win
 function showRootless() {
  exportDisk.currentIndex = 0
  rootlessDialog.open()
 }
 Dialog {
  id: rootlessDialog
  parent: Overlay.overlay
  anchors.centerIn: parent
  width: Math.min(640, parent.width - 32)
  modal: true
  title: "Rootless · NBD"
  palette.windowText: "#e3edf7"
  palette.text: "#e3edf7"
  header: Label { text: rootlessDialog.title; color: "#52dec9"; padding: 16; font.pixelSize: 19 }
  standardButtons: Dialog.Close
  contentItem: ColumnLayout {
   spacing: 12
   Label {
    Layout.fillWidth: true
    wrapMode: Text.Wrap
    color: "#e3edf7"
    text: qsTranslate("MStorage", "Один клиент на диск. Скопируйте адрес для QEMU. Перед закрытием проекта завершите работу клиента.")
   }
   ComboBox {
    id: exportDisk
    Layout.fillWidth: true
    model: win.disks.length
    displayText: (lab.state.kind === "ssd" ? "SSD " : "HDD ") + (currentIndex + 1)
    delegate: ItemDelegate { required property int index; text: String(index + 1); width: exportDisk.width }
   }
   Label {
    Layout.fillWidth: true
    visible: !!win.manifest.raid
    color: "#ffbd78"
    wrapMode: Text.Wrap
    text: qsTranslate("MStorage", "Это отдельный участник RAID. Запись вне массива может повредить данные.")
   }
   RowLayout {
    TextField {
     id: exportUri
     Layout.fillWidth: true
     readOnly: true
     onTextChanged: cursorPosition = 0
     selectByMouse: true
     text: lab.rootlessUri((win.disks[exportDisk.currentIndex] || {}).socket || "")
    }
    Button {
     text: qsTranslate("MStorage", "Копировать")
     onClicked: { exportUri.selectAll(); exportUri.copy() }
    }
   }
  }
 }
 function confirmProjectDeletion(path) {
  deleteDialog.targetPath=path
  deleteDialog.open()
 }
 width: 1440; height: 940; minimumWidth: Math.ceil(1000*(section==="ssd"?ssdScale:uiScale)); minimumHeight: Math.ceil(620*(section==="ssd"?ssdScale:uiScale))
 visible: true; title: "MStorageEmulator"
 color: "#0c121b"
 palette.window: "#0c121b"; palette.base: "#111d29"; palette.button: "#23364a"; palette.buttonText: "#e3edf7"; palette.text: "#e3edf7"; palette.highlight: "#29c7ac"; palette.highlightedText: "#09151a"
 font.family: "Inter"; font.pixelSize: 13
 function localized(text) { return uiLanguage.code && uiLanguage.text(text || "") }
 property string section: "hdd"
 function switchSection(next) {if(next===section)return;if(opened&&!lab.closeProject())return;if(next==="ssd")monitor.close();section=next}
 Connections{target:lab;function onChanged(){if(lab.state.kind=== "ssd"){monitor.close();win.section="ssd"}}}
 SsdPanel{id:ssdLab;objectName:"ssdPanel";visible:win.section==="ssd";x:0;y:0;width:win.width/win.ssdScale;height:win.height/win.ssdScale;scale:win.ssdScale;transformOrigin:Item.TopLeft;onRequestHdd:win.switchSection("hdd")}
 property real ssdScale: Math.max(0.65,Math.min(1.6,Number(lab.preference("ssdScale",1))))
 onSsdScaleChanged:lab.setPreference("ssdScale",ssdScale)
 property real uiScale: Math.max(0.65,Math.min(1.6,Number(lab.preference("scale",1))))
 property bool showGraphs: Boolean(lab.preference("graphs",true))
 onShowGraphsChanged: lab.setPreference("graphs",showGraphs)
 property real monitorScale: Math.max(0.65,Math.min(1.6,Number(lab.preference("monitorScale",1))))
 onMonitorScaleChanged:lab.setPreference("monitorScale",monitorScale)
 function adjustMainScale(value) {if(section==="ssd"){ssdScale=Math.max(0.65,Math.min(1.6,Math.round(value*100)/100));return}uiScale=Math.max(0.65,Math.min(1.6,Math.round(value*100)/100))}
 function adjustMonitorScale(value) {monitorScale=Math.max(0.65,Math.min(1.6,Math.round(value*100)/100))}
 property real cardSize: Math.max(170,Math.min(600,Number(lab.preference("cardSize",300))))
 onUiScaleChanged: lab.setPreference("scale",uiScale)
 onCardSizeChanged: lab.setPreference("cardSize",cardSize)
 property var presets: uiLanguage.code && lab.presets().map(function(p) {
  return Object.assign({}, p, {displayName: uiLanguage.text(p.name), displayCategory: uiLanguage.text(p.category)})
 })
 function phase(v) {return ({idle:qsTranslate("MStorage", "Простой"),seek:qsTranslate("MStorage", "Перемещение"),settle:qsTranslate("MStorage", "Стабилизация"),rotation:qsTranslate("MStorage", "Ожидание сектора"),processing:qsTranslate("MStorage", "Обработка"),read:qsTranslate("MStorage", "Чтение"),write:qsTranslate("MStorage", "Запись"),flush:qsTranslate("MStorage", "Сохранение"),error:qsTranslate("MStorage", "Ошибка"),retry:qsTranslate("MStorage", "Повтор прохода"),switch:qsTranslate("MStorage", "Смена режима")})[v]||v||qsTranslate("MStorage", "Простой")}
 function showMonitor() {if(lab.state.kind==="ssd")return;monitor.show();monitor.raise();monitor.requestActivate()}
 property var disks: lab.state.disks || []
 property var manifest: lab.state.manifest || ({})
 property int selected: 0
 property var checked: []
 LiveState{id:selectedLive;diskId:win.selected;width:1;height:1}
 property var current: disks.length ? disks[Math.min(selected,disks.length-1)] : ({})
 property var cfg: current.config || ({})
 property bool opened: disks.length > 0
 property var hist: lab.history
 property bool healthMap: Boolean(lab.preference("healthMap",false))
 onHealthMapChanged:lab.setPreference("healthMap",healthMap)
 property bool heatEnabled: true
 property real heatSeconds: 10
 function number(text) {return Number(String(text).trim().replace(",", "."))}
 function fmt(v) { return v>=1073741824?(v/1073741824).toFixed(2)+" GiB":(v/1048576).toFixed(1)+" MiB" }
 function speed(v) { return (v/1048576).toFixed(2)+" MiB/s" }
 function total(key) { var n=0; for(var i=0;i<disks.length;i++) n+=disks[i][key]||0; return n }
 function capacity() { var n=0;for(var i=0;i<disks.length;i++)n+=disks[i].config.capacity;return n }
 function queues() {return total("queue")}
 function attached() {for(var i=0;i<disks.length;i++)if(disks[i].connected)return true;return false}
 function raidStatus() {return !manifest.raid?qsTranslate("MStorage", "Одиночные HDD"):lab.storage.raid?qsTranslate("MStorage", "RAID 0 подключён"):attached()?qsTranslate("MStorage", "RAID 0 не собран"):qsTranslate("MStorage", "RAID 0 отключён")}
 function devicePath(index) {var d=(lab.storage.devices||[])[index];return d&&disks[index]&&disks[index].connected?"/dev/nbd"+d.index:""}
 function active() {var n=0;for(var i=0;i<disks.length;i++)if(disks[i].phase!=="idle"&&disks[i].phase!=="error")n++;return n}
 function inspectSectors() {if(lab.state.kind==="ssd"){section="ssd";ssdLab.pageMode=true;ssdLab.fetch();return;}detail.open();mapLevel.currentIndex=2}
 function average() {var n=0,ops=total("ops");for(var i=0;i<disks.length;i++)n+=disks[i].latency*disks[i].ops;return ops?n/ops:0}
 function maximum() {var n=0;for(var i=0;i<disks.length;i++)n=Math.max(n,disks[i].maxLatency);return n}
 onClosing: function(close) {close.accepted=lab.canClose();if(close.accepted)monitor.close()}
 Connections {target:lab;function onErrorChanged(){if(lab.error.length)errorDialog.open()}}
 Shortcut{sequences:["Ctrl++","Ctrl+="];onActivated:adjustMainScale((section==="ssd"?ssdScale:uiScale)+0.05)}
 Shortcut{sequence:"Ctrl+-";onActivated:adjustMainScale((section==="ssd"?ssdScale:uiScale)-0.05)}
 Shortcut{sequence:"Ctrl+0";onActivated:adjustMainScale(1)}
 component ZoomControls: Row {
  property real value:1
  signal requested(real scale)
  spacing:3
  ToolButton{text:"−";width:30;height:32;enabled:parent.value>0.65;onClicked:parent.requested(parent.value-0.05);ToolTip.text:qsTranslate("MStorage", "Уменьшить интерфейс этого окна");ToolTip.visible:hovered}
  Label{text:Math.round(parent.value*100)+"%";width:42;height:32;verticalAlignment:Text.AlignVCenter;horizontalAlignment:Text.AlignHCenter;color:"#e3edf7";font.pixelSize:12}
  ToolButton{text:"+";width:30;height:32;enabled:parent.value<1.6;onClicked:parent.requested(parent.value+0.05);ToolTip.text:qsTranslate("MStorage", "Увеличить интерфейс этого окна");ToolTip.visible:hovered}
  ToolButton{text:"↺";width:30;height:32;onClicked:parent.requested(1);ToolTip.text:qsTranslate("MStorage", "Сбросить масштаб этого окна до 100%");ToolTip.visible:hovered}
 }
 component Muted: Label {color:"#8197ac";font.pixelSize:12}
 component Heading: Label {color:"#e4edf6";font.pixelSize:20;font.weight:Font.DemiBold}
 component Field: ColumnLayout {
  property string caption: ""; property alias text: edit.text; property alias placeholderText: edit.placeholderText
  Layout.fillWidth:true; spacing:5
  Muted{text:parent.caption}
  TextField{id:edit;Layout.fillWidth:true;selectByMouse:true}
 }
 component Panel: Rectangle {color:"#131e2a";radius:12;border.color:"#243344"}
 component Metric: Panel {
  property string caption:"";property string value:"";property color accent:"#e4edf6"
  Layout.fillWidth:true;Layout.preferredHeight:68
  Column {anchors.fill:parent;anchors.margins:10;spacing:4
   Muted{text:parent.parent.caption;font.pixelSize:11}
   Label{text:parent.parent.value;color:parent.parent.accent;font.pixelSize:21;font.weight:Font.DemiBold}
  }
 }
 component Led: Row {property string label:"";property bool lit:false;property color tint:"#3ad8b6";spacing:5
  Rectangle{width:6;height:6;radius:3;anchors.verticalCenter:parent.verticalCenter;color:parent.lit?parent.tint:"#344251"}
  Text{text:parent.label;color:parent.lit?"#c7d8e6":"#647789";font.pixelSize:9}
 }
 component Activity: Row {property var drive:({});property var live:null;property bool full:false;spacing:full?12:9
  Led{label:parent.full?"POWER":"PWR";lit:true}
  Led{label:parent.full?"READY":"RDY";lit:parent.live?parent.live.ready:!!parent.drive.ready}
  Led{label:parent.full?"READ":"R";tint:"#69bfff";lit:parent.live?parent.live.reading:parent.drive.phase==="read"||(parent.drive.activity||[]).indexOf("read")>=0}
  Led{label:parent.full?"WRITE":"W";tint:"#ffb35b";lit:parent.live?parent.live.writing:parent.drive.phase==="write"||(parent.drive.activity||[]).indexOf("write")>=0}
  Led{label:"SEEK";tint:"#bc96ff";lit:parent.live?parent.live.seeking:parent.drive.phase==="seek"}
  Led{label:parent.full?"ERROR":"ERR";tint:"#ff6c7a";lit:parent.live?parent.live.failed:!!parent.drive.error}
 }
 Dialog {
  id:deleteDialog;objectName:"deleteProjectDialog"
  property string targetPath:""
  scale:win.section==="ssd"?win.ssdScale:win.uiScale
  width:550;title:qsTranslate("MStorage", "Переместить проект в корзину?")
  modal:true;parent:Overlay.overlay;popupType:Popup.Item;transformOrigin:Popup.TopLeft
  x:(win.width-width*scale)/2;y:(win.height-height*scale)/2;margins:-1
  standardButtons:Dialog.Cancel|Dialog.Ok
  contentItem:Label {
   text:qsTranslate("MStorage", "Проект и его образы будут перемещены в корзину.")+"\n"+deleteDialog.targetPath
   wrapMode:Text.WrapAnywhere;color:"#dbe9f4"
  }
  onAccepted:lab.deleteProject(deleteDialog.targetPath)
 }
 Item {
  id: workspace
  visible:win.section==="hdd";y:0
  width: win.width / win.uiScale; height: win.height / win.uiScale
  scale: win.uiScale; transformOrigin: Item.TopLeft
 RowLayout {
  anchors.fill:parent;spacing:0
  Rectangle {
   Layout.preferredWidth:218;Layout.fillHeight:true;color:"#101925"
   ColumnLayout {anchors.fill:parent;anchors.margins:12;spacing:6
    Rectangle {width:38;height:38;radius:10;color:"#1a4947";Label{anchors.centerIn:parent;text:"M";color:"#55e5cb";font.pixelSize:24;font.bold:true}}
    Label{text:"MStorageEmulator";color:"#e4edf6";font.pixelSize:17;font.weight:Font.Bold;lineHeight:1.2}
    Muted{text:qsTranslate("MStorage", "Эмулятор HDD и SSD");font.pixelSize:9}
    RowLayout{Layout.fillWidth:true;Button{text:"HDD";checkable:true;checked:true;Layout.fillWidth:true}Button{text:"SSD · NAND";Layout.fillWidth:true;onClicked:win.switchSection("ssd")}}
    Rectangle{Layout.fillWidth:true;height:1;color:"#293444";Layout.topMargin:3;Layout.bottomMargin:2}
    Button{text:qsTranslate("MStorage", "＋  Создать проект");Layout.fillWidth:true;onClicked:wizard.open()}
    Button{text:qsTranslate("MStorage", "Открыть проект…");Layout.fillWidth:true;onClicked:openFolder.open()}
    Button{text:qsTranslate("MStorage", "Показать проект в папке");Layout.fillWidth:true;enabled:!!lab.state.path;onClicked:lab.openProjectFolder(lab.state.path)}
    Button{text:qsTranslate("MStorage", "Удалить проект");Layout.fillWidth:true;enabled:!!lab.state.path&&!lab.busy;onClicked:win.confirmProjectDeletion(lab.state.path)}
    Muted{text:qsTranslate("MStorage", "ПРОЕКТЫ");Layout.topMargin:5;font.pixelSize:10}
    ScrollView {
     id:projectScroll
     Layout.fillWidth:true;Layout.fillHeight:true;clip:true
     contentWidth:availableWidth;rightPadding:10
     Column {width:projectScroll.availableWidth;spacing:4
      Repeater{model:lab.projects
       Rectangle {required property var modelData;width:parent.width;height:46;radius:7;color:lab.state.path===modelData.path?"#203b42":"#162330"
        Column{anchors.left:parent.left;anchors.right:removeRecent.left;anchors.leftMargin:10;anchors.verticalCenter:parent.verticalCenter;spacing:1
         Label{width:parent.width;text:modelData.name;elide:Text.ElideRight;color:"#dce9f4"}
         Muted{text:qsTranslate("MStorage", "Локальный проект");font.pixelSize:10}
        }
        MouseArea{anchors.fill:parent;onClicked:{selected=0;checked=[];lab.openProject(modelData.path)}}
        ToolButton{id:removeRecent;anchors.right:parent.right;anchors.verticalCenter:parent.verticalCenter;text:"×";ToolTip.visible:hovered;ToolTip.text:qsTranslate("MStorage", "Удалить проект");onClicked:win.confirmProjectDeletion(modelData.path)}
       }
      }
     }
    }
    LanguagePicker{objectName:"hddLanguagePicker";Layout.fillWidth:true}
    Button{text:qsTranslate("MStorage", "Настройки интерфейса");Layout.fillWidth:true;onClicked:preferences.open()}
    Muted{text:"v"+Qt.application.version+" · Rust / Qt Quick\nWrite-through · ext4";lineHeight:1.5}
   }
  }
  ColumnLayout {
   Layout.fillWidth:true;Layout.fillHeight:true;Layout.margins:10;spacing:6
   ColumnLayout {Layout.fillWidth:true
    ColumnLayout {spacing:4
     Heading{text:opened?(manifest.name||"MStorageEmulator"):qsTranslate("MStorage", "Эмуляция HDD");font.pixelSize:25}
     Muted{text:opened?(manifest.raid?"RAID 0 · stripe "+manifest.stripe+" KiB":qsTranslate("MStorage", "Одиночный накопитель"))+"  /  "+disks.length+" HDD  /  "+fmt(capacity()):qsTranslate("MStorage", "Настоящие данные. Наблюдаемая механика.")}
    }
    Flow{Layout.fillWidth:true;Layout.preferredHeight:childrenRect.height;spacing:6
    BusyIndicator{running:lab.busy;visible:running;width:30;height:30}
    ZoomControls{objectName:"mainZoom";value:win.uiScale;onRequested:function(value){win.adjustMainScale(value)}}
    Button{text:qsTranslate("MStorage", "Монитор ↗");visible:opened;onClicked:showMonitor()}
    Button{text:qsTranslate("MStorage", "Внести дефекты…");visible:opened;enabled:!lab.busy;onClicked:faultDialog.open()}
    Button{text:qsTranslate("MStorage", "Настроить HDD");visible:opened;onClicked:settings.open()}
    Button{text:"Rootless · NBD";visible:opened&&!lab.storage.devices;enabled:!lab.busy;onClicked:win.showRootless()}
    Button{text:"Native · Linux";visible:opened&&!lab.mountPath&&!attached();enabled:!lab.busy;onClicked:connectDialog.open()}
    Button{text:qsTranslate("MStorage", "Монтировать FS");visible:opened&&!!lab.storage.devices&&attached()&&!lab.mountPath;enabled:!lab.busy;onClicked:lab.mountFilesystems()}
    Button{text:qsTranslate("MStorage", "Разметить в KDE");visible:opened&&!!lab.storage.devices&&attached();enabled:!lab.busy;onClicked:lab.openPartitionManager()}
    Button{text:"Dolphin ↗";visible:!!lab.mountPath;onClicked:lab.openFolder()}
    Button{text:qsTranslate("MStorage", "Безопасно отключить");visible:!!lab.mountPath||!!lab.storage.devices;enabled:!lab.busy;onClicked:lab.disconnectDevices()}
    }
   }
   Panel {visible:!opened;Layout.fillWidth:true;Layout.fillHeight:true
    ColumnLayout{anchors.centerIn:parent;spacing:12
     Label{text:"◎";font.pixelSize:100;color:"#45d5bd";Layout.alignment:Qt.AlignHCenter}
     Heading{text:qsTranslate("MStorage", "Создайте свой первый накопитель");Layout.alignment:Qt.AlignHCenter}
     Muted{text:qsTranslate("MStorage", "Линейная каретка, настоящие сектора и файлы ext4.\nДо ")+lab.maxDisks+qsTranslate("MStorage", " HDD с RAID 0 (лимит mdadm 1.2).");horizontalAlignment:Text.AlignHCenter;lineHeight:1.6;Layout.alignment:Qt.AlignHCenter}
     Button{text:qsTranslate("MStorage", "Создать проект");Layout.alignment:Qt.AlignHCenter;onClicked:wizard.open()}
    }
   }
   RowLayout {visible:opened;Layout.fillWidth:true;spacing:8
    Metric{caption:qsTranslate("MStorage", "ЧТЕНИЕ");value:hist.length?speed(hist[hist.length-1].read):"0";accent:"#69bfff"}
    Metric{caption:qsTranslate("MStorage", "ЗАПИСЬ");value:hist.length?speed(hist[hist.length-1].write):"0";accent:"#ffb35b"}
    Metric{caption:qsTranslate("MStorage", "IOPS / ОЧЕРЕДЬ");value:(hist.length?hist[hist.length-1].iops.toFixed(0):"0")+" / "+queues()}
    Metric{caption:qsTranslate("MStorage", "ЗАДЕРЖКА AVG / MAX");value:(average()*1000).toFixed(1)+" / "+(maximum()*1000).toFixed(1)+" ms"}
   }
   RowLayout {visible:opened;Layout.fillWidth:true;Layout.fillHeight:true;spacing:10
    ColumnLayout {Layout.fillWidth:true;Layout.fillHeight:true;spacing:6
     RowLayout{Layout.fillWidth:true
      Muted{text:qsTranslate("MStorage", "НАКОПИТЕЛИ  /  ")+active()+qsTranslate("MStorage", " АКТИВНЫХ");font.pixelSize:11}
      Item{Layout.fillWidth:true}
      Button{text:qsTranslate("MStorage", "Карта здоровья");checkable:true;checked:win.healthMap;onClicked:win.healthMap=checked}
      ComboBox{id:globalMap;enabled:!win.healthMap;Layout.preferredWidth:260;model:[qsTranslate("MStorage", "История записей"),qsTranslate("MStorage", "Фактически занято (ext4)")];currentIndex:lab.filesystemMode?1:0;onActivated:lab.setFilesystemMap(currentIndex===1)}
     }
     RowLayout{visible:lab.filesystemMode&&!win.healthMap;Layout.fillWidth:true
      Muted{text:win.localized(lab.filesystemMessage);Layout.fillWidth:true;elide:Text.ElideRight}
      Button{text:lab.filesystemBusy?qsTranslate("MStorage", "Обновляется…"):qsTranslate("MStorage", "Обновить");enabled:!lab.filesystemBusy&&!lab.busy;onClicked:lab.refreshFilesystemMap()}
     }
     Muted{visible:win.healthMap;text:qsTranslate("MStorage", "Здоровье поверхности: зелёный — здоровые записи, краснее — сильнее повреждение, 100% — ошибка I/O.");Layout.fillWidth:true;wrapMode:Text.Wrap}
     Flow{Layout.fillWidth:true;Layout.preferredHeight:childrenRect.height;spacing:8
      CheckBox{text:qsTranslate("MStorage", "Тепловая карта");checked:win.heatEnabled;onToggled:win.heatEnabled=checked}
      ComboBox{width:120;enabled:win.heatEnabled;model:[qsTranslate("MStorage", "2 секунды"),qsTranslate("MStorage", "5 секунд"),qsTranslate("MStorage", "10 секунд"),qsTranslate("MStorage", "30 секунд")];currentIndex:2;onActivated:win.heatSeconds=[2,5,10,30][currentIndex]}
      Label{text:qsTranslate("MStorage", "● Чтение");color:"#53b9ff";height:40;verticalAlignment:Text.AlignVCenter}
      Label{text:qsTranslate("MStorage", "● Запись");color:"#ff9b36";height:40;verticalAlignment:Text.AlignVCenter}
     }
     RowLayout {Layout.fillWidth:true
      ToolButton{text:win.checked.length===disks.length?qsTranslate("MStorage", "Снять выбор"):qsTranslate("MStorage", "Выбрать все");onClicked:{var ids=[];if(win.checked.length!==disks.length)for(var i=0;i<disks.length;i++)ids.push(i);win.checked=ids}}
      Muted{text:qsTranslate("MStorage", "Размер HDD")}
      Slider{from:170;to:600;value:win.cardSize;Layout.fillWidth:true;onMoved:win.cardSize=value}
      Muted{text:Math.round(win.cardSize)+" px"}
      ToolButton{text:"↗";onClicked:showMonitor();ToolTip.text:qsTranslate("MStorage", "Все HDD и лампочки в отдельном окне");ToolTip.visible:hovered}
     }
     GridView {
      id:diskGrid;objectName:"diskGrid";Layout.fillWidth:true;Layout.fillHeight:true;clip:true
      property int columns: Math.max(1,Math.floor(width/(win.cardSize+12)))
      cellWidth:width/columns;cellHeight:Math.max(160,Math.min(660,cellWidth+70,height))
      model:disks.length;cacheBuffer:0;reuseItems:true
      ScrollBar.vertical:ScrollBar{}
      delegate:
        Panel {
         id: card;objectName:"diskCard"
         required property int index
         property var drive:disks[index]||({})
         width:diskGrid.cellWidth-12;height:diskGrid.cellHeight-12
         border.color:selected===index?"#42cfb6":"#29394a";border.width:selected===index?2:1
         ColumnLayout{anchors.fill:parent;anchors.margins:12;spacing:4
          RowLayout{Layout.fillWidth:true
           Label{text:"HDD "+String(index+1).padStart(2,"0")+((card.drive.config||{}).heads>1?" · "+card.drive.config.heads+qsTranslate("MStorage", " гол."):"")+(devicePath(index)?" · "+devicePath(index):"");color:"#dbe9f4";font.weight:Font.DemiBold}
           Item{Layout.fillWidth:true}
           CheckBox{checked:win.checked.indexOf(index)>=0;implicitWidth:26;implicitHeight:24;onClicked:{var a=win.checked.slice();var i=a.indexOf(index);if(i>=0)a.splice(i,1);else a.push(index);win.checked=a}}
          }
          Platter{id:cardPlatter;objectName:"diskPlatter";Layout.fillWidth:true;Layout.fillHeight:true;diskId:index;filesystem:lab.filesystemMode;healthMode:win.healthMap;heatEnabled:win.heatEnabled;heatSeconds:win.heatSeconds;heatInterval:disks.length>=20?1000:disks.length>=10?400:150;disk:card.drive}
          RowLayout{Layout.fillWidth:true
           Muted{text:Math.round(cardPlatter.rpm)+" RPM";font.pixelSize:11}
           Item{Layout.fillWidth:true}
           Label{text:win.phase(cardPlatter.phase);color:cardPlatter.phase==="write"?"#ffb35b":cardPlatter.phase==="read"?"#69bfff":"#8da6b9";font.pixelSize:10;elide:Text.ElideRight;Layout.maximumWidth:card.width*.55}
          }
          Activity{drive:card.drive;live:cardPlatter;scale:disks.length>=10?.8:1;transformOrigin:Item.Left}
         }
         MouseArea{anchors.fill:parent;z:-1;onClicked:selected=index;onDoubleClicked:{selected=index;detail.open()}}
         TapHandler{onTapped:selected=index;onDoubleTapped:{selected=index;detail.open()}}
        }
     }
    }
    Panel {visible:workspace.width>1200;Layout.preferredWidth:280;Layout.fillHeight:true
     ScrollView{anchors.fill:parent;anchors.margins:12;clip:true
      ColumnLayout{width:parent.width;spacing:8
       Heading{text:"HDD "+String(selected+1).padStart(2,"0")}
       Muted{text:qsTranslate("MStorage", "Головок: ")+(cfg.heads||1)+qsTranslate("MStorage", " · повреждённых секторов: ")+((current.health||{}).busy?"…":((current.health||{}).bad||0))}
       Muted{text:qsTranslate("MStorage", "Ошибок I/O: ")+(current.errors||0)+qsTranslate("MStorage", " · повторных проходов: ")+(current.retries||0)+qsTranslate("MStorage", "\nРост износа: ")+(cfg.wear_enabled?qsTranslate("MStorage", "включён"):qsTranslate("MStorage", "выключен"));lineHeight:1.5}
       Repeater{model:current.heads||[];Muted{required property var modelData;text:qsTranslate("MStorage", "Головка ")+(modelData.id+1)+": "+win.phase(modelData.phase)+" · LBA "+modelData.lba;font.pixelSize:10}}

       Rectangle{height:1;Layout.fillWidth:true;color:"#2a3a49"}
       Label{text:"LBA "+selectedLive.lba;font.pixelSize:22;color:"#51d8bd";font.family:"monospace"}
       Muted{text:qsTranslate("MStorage", "Дорожка ")+(current.track||0)+" / "+(current.tracks||0)+qsTranslate("MStorage", "\nСектор на дорожке: ")+(current.sectorIndex||0)+qsTranslate("MStorage", "\nПоложение: ")+selectedLive.radius.toFixed(3)+" mm";lineHeight:1.7}
       RowLayout{Layout.fillWidth:true;Muted{text:qsTranslate("MStorage", "Операция")}Item{Layout.fillWidth:true}Label{text:win.phase(selectedLive.phase);color:"#e5edf6"}}
       Muted{text:"R: "+speed((current.rates||{}).read||0)+" · W: "+speed((current.rates||{}).write||0)+"\nIOPS: "+((current.rates||{}).iops||0).toFixed(0);lineHeight:1.6}
       RowLayout{Layout.fillWidth:true;Muted{text:qsTranslate("MStorage", "Прочитано")}Item{Layout.fillWidth:true}Label{text:fmt(current.read||0);color:"#69bfff"}}
       RowLayout{Layout.fillWidth:true;Muted{text:qsTranslate("MStorage", "Записано")}Item{Layout.fillWidth:true}Label{text:fmt(current.written||0);color:"#ffb35b"}}
       Muted{text:qsTranslate("MStorage", "Запросов: ")+(current.ops||0)+qsTranslate("MStorage", " · очередь: ")+(current.queue||0)+"\nAVG: "+((current.latency||0)*1000).toFixed(2)+" ms\nMAX: "+((current.maxLatency||0)*1000).toFixed(2)+" ms";lineHeight:1.7}
       Rectangle{height:1;Layout.fillWidth:true;color:"#2a3a49"}
       Muted{text:qsTranslate("MStorage", "Ёмкость HDD: ")+fmt(cfg.capacity||0)+qsTranslate("MStorage", "\nСектор: ")+(cfg.sector||512)+qsTranslate("MStorage", " B\nКэш чтения: ")+fmt(cfg.cache||0)+" · hit: "+(current.cacheHits||0)+qsTranslate("MStorage", "\nЗапись: write-through\nNBD: ")+(current.connected?qsTranslate("MStorage", "подключён"):qsTranslate("MStorage", "отключён"));lineHeight:1.7}
       Button{text:qsTranslate("MStorage", "Увеличить карту ↗");Layout.fillWidth:true;onClicked:detail.open()}
       Muted{visible:lab.filesystemMode&&!!lab.state.fsAvailable;text:qsTranslate("MStorage", "Занято: ")+fmt(current.allocatedBytes||0)+" / "+fmt(cfg.capacity||0)}
       Row{spacing:8;Rectangle{width:8;height:8;radius:2;color:"#27c9af";anchors.verticalCenter:parent.verticalCenter}Muted{text:lab.filesystemMode?qsTranslate("MStorage", "Занято файлами и системой"):qsTranslate("MStorage", "Записанные сектора")}}
       Row{spacing:8;Rectangle{width:8;height:8;radius:2;color:"#435466";anchors.verticalCenter:parent.verticalCenter}Muted{text:lab.filesystemMode?qsTranslate("MStorage", "Свободно для файлов"):qsTranslate("MStorage", "Без записей")}}
       Muted{text:lab.filesystemMode?qsTranslate("MStorage", "Снимок ext4, включая служебные блоки.\nФайлы в корзине занимают место."):qsTranslate("MStorage", "Записанный сектор не обязательно\nзанят файлом.");lineHeight:1.4}
       Label{visible:!!current.error;text:win.localized(current.error)||"";color:"#ff8490";wrapMode:Text.Wrap;Layout.fillWidth:true}
      }
     }
    }
   }
   Panel {visible:opened&&win.showGraphs&&workspace.height>=700;Layout.fillWidth:true;Layout.preferredHeight:118
    ColumnLayout{anchors.fill:parent;anchors.margins:10;spacing:4
     RowLayout{Layout.fillWidth:true
      Muted{text:qsTranslate("MStorage", "ПРОПУСКНАЯ СПОСОБНОСТЬ · 60 СЕКУНД");font.pixelSize:10}
      Item{Layout.fillWidth:true}
      Muted{text:qsTranslate("MStorage", "● чтение");color:"#69bfff"}
      Muted{text:qsTranslate("MStorage", "● запись");color:"#ffb35b"}
     }
     Canvas{id:graph;Layout.fillWidth:true;Layout.fillHeight:true;property var samples:hist;onSamplesChanged:requestPaint();onPaint:{var c=getContext("2d");c.clearRect(0,0,width,height);var max=1048576;for(var i=0;i<samples.length;i++)max=Math.max(max,samples[i].read,samples[i].write);c.strokeStyle="#253545";c.lineWidth=1;for(var g=0;g<3;g++){c.beginPath();c.moveTo(0,height*g/2);c.lineTo(width,height*g/2);c.stroke()}var keys=["read","write"],colors=["#69bfff","#ffb35b"];for(var k=0;k<2;k++){c.strokeStyle=colors[k];c.lineWidth=2;c.beginPath();for(var j=0;j<samples.length;j++){var x=j/Math.max(1,samples.length-1)*width,y=height-2-samples[j][keys[k]]/max*(height-5);if(j===0)c.moveTo(x,y);else c.lineTo(x,y)}c.stroke()}}}
    }
   }
   RowLayout{visible:opened;Layout.fillWidth:true
    Muted{text:lab.busy?win.localized(lab.systemMessage)+qsTranslate("MStorage", " · записано ")+fmt(total("written")):lab.mountPath?qsTranslate("MStorage", "● FS смонтирована · ")+lab.mountPath:attached()?win.localized(lab.systemMessage):qsTranslate("MStorage", "● Локальные образы · устройства отключены");color:attached()?"#4bd3b8":"#8197ac";Layout.fillWidth:true;elide:Text.ElideRight}
    Item{Layout.fillWidth:true}
    Muted{text:raidStatus()+qsTranslate("MStorage", " · объём устройства: ")+(lab.storage.useful?fmt(lab.storage.useful):qsTranslate("MStorage", "после подключения"))+"  |  CPU "+lab.cpu.toFixed(1)+"%  ·  RAM "+lab.ram.toFixed(0)+" MiB";font.pixelSize:10}
   }
  }
 }
 FolderDialog{id:openFolder;title:qsTranslate("MStorage", "Выберите папку проекта (project.json)");onAccepted:{selected=0;checked=[];lab.openProject(decodeURIComponent(selectedFolder.toString().replace("file://","")))}}
 FolderDialog{id:location;title:qsTranslate("MStorage", "Где хранить новый проект");onAccepted:projectPath.text=decodeURIComponent(selectedFolder.toString().replace("file://",""))+"/"+projectName.text.replace(/[^a-zA-Z0-9а-яА-Я_-]/g,"-")}
 Dialog {
  scale:win.uiScale
  id:wizard;objectName:"creationWizard";title:qsTranslate("MStorage", "Новый проект");modal:true;parent:Overlay.overlay;popupType:Popup.Item;transformOrigin:Popup.TopLeft;x:(win.width-width*scale)/2;y:(win.height-height*scale)/2;margins:-1;width:Math.min(workspace.width-30,850);height:Math.min(workspace.height-50,850)
  property var base:lab.defaults()
  property var selectedPreset:({})
  property var filteredPresets:win.presets.filter(function(p){return (presetCategory.currentIndex===0||p.displayCategory===presetCategory.currentText)&&(p.displayName+" "+p.name).toLowerCase().indexOf(presetSearch.text.toLowerCase())>=0})
  function applyPreset(index) {
   var preset=wizard.filteredPresets[index];if(!preset)return;wizard.selectedPreset=preset;var c=preset.config; base=c;
   cap.text=String(c.capacity/1048576);sector.currentIndex=c.sector===4096?1:0;
   diameter.text=String(c.diameter);inner.text=String(c.inner);pitch.text=String(c.pitch);density.text=String(c.density);
   rpm.text=String(c.rpm);carriage.text=String(c.speed);acceleration.text=String(c.accel);braking.text=String(c.brake);
   wHeads.value=c.heads||1;wWear.checked=!!c.wear_enabled;wLife.text=String(c.wear_limit||10000);wSpread.value=c.wear_spread===undefined?20:c.wear_spread;wWeak.value=c.weak_start||70;wRetries.value=c.weak_retries===undefined?1:c.weak_retries;
   motor.text=String(c.motor_accel);motorBrake.text=String(c.motor_brake);settle.text=String(c.settle*1000);
   rate.text=String(c.head_rate/1048576);queue.text=String(c.queue);cache.text=String(c.cache/1048576);
  }
  onOpened: { projectPath.text=lab.projectRoot()+"/project-"+Date.now();applyPreset(profile.currentIndex) }
  function configuration() {var c=Object.assign({},base);c.capacity=Math.round(win.number(cap.text)*1048576);c.sector=sector.currentText*1;c.diameter=win.number(diameter.text);c.inner=win.number(inner.text);c.pitch=win.number(pitch.text);c.density=win.number(density.text);c.rpm=win.number(rpm.text);c.speed=win.number(carriage.text);c.accel=win.number(acceleration.text);c.brake=win.number(braking.text);c.motor_accel=win.number(motor.text);c.motor_brake=win.number(motorBrake.text);c.settle=win.number(settle.text)/1000;c.head_rate=win.number(rate.text)*1048576;c.queue=win.number(queue.text);c.cache=Math.round(win.number(cache.text)*1048576);c.heads=wHeads.value;c.wear_enabled=wWear.checked;c.wear_limit=win.number(wLife.text);c.wear_spread=wSpread.value;c.weak_start=wWeak.value;c.weak_retries=wRetries.value;return c}
  property var candidate: configuration()
  property var validation: ({ok:false,error:qsTranslate("MStorage", "Проверка параметров…")})
  onCandidateChanged: validationDelay.restart()
  Timer{id:validationDelay;interval:180;onTriggered:wizard.validation=lab.validateConfig(wizard.candidate)}
  function commit() {
   validation=lab.validateConfig(candidate)
   if(!validation.ok)return
   if(lab.createProject(projectPath.text.trim(),projectName.text.trim(),count.value,count.value>1,stripe.currentText*1,candidate)) {selected=0;checked=[];close()}
  }
  footer:Item{implicitHeight:100
   ColumnLayout{anchors.fill:parent;anchors.margins:10;spacing:5
    Label{text:wizard.validation.ok?qsTranslate("MStorage", "Геометрия согласована · дорожек ")+wizard.validation.data.tracks+qsTranslate("MStorage", " · секторов ")+wizard.validation.data.sectors:(win.localized(wizard.validation.error)||qsTranslate("MStorage", "Проверка параметров…"));color:wizard.validation.ok?"#4bd3b8":"#ffb5bb";wrapMode:Text.Wrap;Layout.fillWidth:true;font.pixelSize:11;maximumLineCount:3;elide:Text.ElideRight}
    RowLayout{Layout.alignment:Qt.AlignRight
     Button{text:qsTranslate("MStorage", "Отмена");onClicked:wizard.close()}
     Button{objectName:"createProjectButton";text:qsTranslate("MStorage", "Создать");enabled:!!wizard.validation.ok&&!lab.busy&&projectName.text.trim().length>0&&projectPath.text.trim().length>0;onClicked:wizard.commit()}
    }
   }
  }

  contentItem:ScrollView{clip:true
   ColumnLayout{width:parent.width;spacing:14
    Muted{text:qsTranslate("MStorage", "Пресет HDD · после выбора параметры можно изменить")}
    RowLayout{Layout.fillWidth:true
     ComboBox{id:presetCategory;model:[qsTranslate("MStorage", "Все"),qsTranslate("MStorage", "Учебный"),qsTranslate("MStorage", "Ретро"),qsTranslate("MStorage", "Ноутбук"),qsTranslate("MStorage", "Настольный"),"NAS",qsTranslate("MStorage", "Сервер"),qsTranslate("MStorage", "Архив"),qsTranslate("MStorage", "Современный"),qsTranslate("MStorage", "Большая пластина"),qsTranslate("MStorage", "Лаборатория")];Layout.preferredWidth:180}
     TextField{id:presetSearch;Layout.fillWidth:true;placeholderText:qsTranslate("MStorage", "Поиск по названию, RPM, ёмкости…")}
     Muted{text:wizard.filteredPresets.length+" / "+win.presets.length}
    }
    ComboBox{id:profile;objectName:"diskPreset";Layout.fillWidth:true;model:wizard.filteredPresets;textRole:"displayName";onActivated:wizard.applyPreset(currentIndex)}
    Muted{text:(win.localized(wizard.selectedPreset.description)||qsTranslate("MStorage", "Выберите профиль"))+qsTranslate("MStorage", " Не является спецификацией конкретной коммерческой модели.");wrapMode:Text.Wrap;Layout.fillWidth:true}
    Field{id:projectName;caption:qsTranslate("MStorage", "Название");text:"Storage experiment"}
    RowLayout{Layout.fillWidth:true;Field{id:projectPath;caption:qsTranslate("MStorage", "Новая папка проекта (будет создана)");text:lab.projectRoot()+"/project-"+Date.now()}Button{text:qsTranslate("MStorage", "Выбрать…");onClicked:location.open()}}
    RowLayout{Layout.fillWidth:true
     ColumnLayout{Muted{text:qsTranslate("MStorage", "Количество HDD")}SpinBox{id:count;objectName:"diskCount";from:1;to:lab.maxDisks;value:1;editable:true}}
     Field{id:cap;objectName:"diskCapacity";caption:qsTranslate("MStorage", "Ёмкость одного HDD, MiB");text:"64"}
     ColumnLayout{Muted{text:qsTranslate("MStorage", "Логический сектор")}ComboBox{id:sector;model:["512","4096"]}}
     ColumnLayout{Muted{text:"Stripe RAID 0, KiB"}ComboBox{id:stripe;enabled:count.value>1;model:["4","8","16","32","64","128","256","512","1024"];currentIndex:4}}
    }
    Muted{visible:count.value>40;text:"Большой проект: сократите кэш. Память и лимиты ОС проверяются перед созданием.
Лимит формата RAID 0 — "+lab.maxDisks+"; доступное количество NBD зависит от ядра.";wrapMode:Text.Wrap;Layout.fillWidth:true;color:"#ffbd78"}
    Muted{text:count.value>1?qsTranslate("MStorage", "RAID 0 через mdadm · ")+fmt(win.number(cap.text)*1048576*count.value)+qsTranslate("MStorage", " до служебных данных"):qsTranslate("MStorage", "Одиночный HDD · ext4");color:"#4bd3b8"}
    GridLayout{columns:3;Layout.fillWidth:true;columnSpacing:14;rowSpacing:14
     Field{id:diameter;caption:qsTranslate("MStorage", "Диаметр, mm");text:"95"}
     Field{id:inner;caption:qsTranslate("MStorage", "Внутренний радиус, mm");text:"15"}
     Field{id:pitch;caption:qsTranslate("MStorage", "Шаг дорожки, mm");text:"0.085"}
     Field{id:density;caption:qsTranslate("MStorage", "Плотность, bit/mm");text:"8000"}
     Field{id:rpm;objectName:"diskRpm";caption:"RPM";text:"7200"}
     Field{id:carriage;caption:qsTranslate("MStorage", "Скорость каретки, mm/s");text:"1200"}
     Field{id:acceleration;caption:qsTranslate("MStorage", "Разгон каретки, mm/s²");text:"18000"}
     Field{id:braking;caption:qsTranslate("MStorage", "Торможение каретки, mm/s²");text:"18000"}
     Field{id:motor;caption:qsTranslate("MStorage", "Разгон двигателя, RPM/s");text:"14400"}
     Field{id:motorBrake;caption:qsTranslate("MStorage", "Торможение двигателя, RPM/s");text:"14400"}
     Field{id:settle;caption:qsTranslate("MStorage", "Стабилизация, ms");text:"0.3"}
     Field{id:rate;caption:qsTranslate("MStorage", "Предел головки, MiB/s");text:"286.1"}
     Field{id:queue;caption:qsTranslate("MStorage", "Размер очереди");text:"64"}
     Field{id:cache;caption:qsTranslate("MStorage", "Кэш чтения, MiB (0–256)");text:"0"}
    }
    Heading{text:qsTranslate("MStorage", "Головки и здоровье поверхности");font.pixelSize:16}
    RowLayout{Layout.fillWidth:true
     ColumnLayout{Muted{text:qsTranslate("MStorage", "Независимых головок")}SpinBox{id:wHeads;objectName:"creationHeadCount";from:1;to:8;value:1;editable:true}}
     CheckBox{id:wWear;objectName:"creationWear";text:qsTranslate("MStorage", "Рост износа от перезаписей")}
     Field{id:wLife;objectName:"creationWearLife";caption:qsTranslate("MStorage", "Ресурс, попыток перезаписи");text:"10000"}
    }
    RowLayout{Layout.fillWidth:true
     ColumnLayout{Muted{text:qsTranslate("MStorage", "Разброс ресурса, %")}SpinBox{id:wSpread;from:0;to:90;value:20;editable:true}}
     ColumnLayout{Muted{text:qsTranslate("MStorage", "Слабый сектор от, %")}SpinBox{id:wWeak;from:1;to:99;value:70;editable:true}}
     ColumnLayout{Muted{text:qsTranslate("MStorage", "Повторных оборотов")}SpinBox{id:wRetries;from:0;to:8;value:1;editable:true}}
    }
    Muted{text:"Упрощённая модель износа магнитной поверхности, а не NAND. Первый проход не считается перезаписью.
Состояние необратимо накапливается; выключение роста износа не восстанавливает плохие сектора.";Layout.fillWidth:true;wrapMode:Text.Wrap}
    Panel{Layout.fillWidth:true;Layout.preferredHeight:145
     Muted{anchors.fill:parent;anchors.margins:12;wrapMode:Text.Wrap;lineHeight:1.5
      property var e:wizard.validation.ok?(wizard.validation.data.estimates||{}):({})
      text:wizard.validation.ok?qsTranslate("MStorage", "Дорожек: ")+(e.tracks||0)+qsTranslate("MStorage", " · секторов: ")+(e.sectors||0)+qsTranslate("MStorage", " · шаг ")+(e.trackPitchNm||0).toFixed(1)+qsTranslate("MStorage", " нм")+
       qsTranslate("MStorage", "\nОборот ")+(e.revolutionMs||0).toFixed(2)+qsTranslate("MStorage", " мс · среднее вращательное ожидание ")+(e.averageRotationMs||0).toFixed(2)+qsTranslate("MStorage", " мс")+
       qsTranslate("MStorage", "\nПеремещение через рабочую зону + стабилизация: ")+(e.fullSeekMs||0).toFixed(2)+qsTranslate("MStorage", " мс · разгон шпинделя: ")+(e.spinupSeconds||0).toFixed(2)+qsTranslate("MStorage", " с")+
       qsTranslate("MStorage", "\nРасчётный предел передачи: ")+speed(e.outerBytesPerSecond||0)+qsTranslate("MStorage", " снаружи / ")+speed(e.innerBytesPerSecond||0)+qsTranslate("MStorage", " внутри")+
       qsTranslate("MStorage", "\nПредел без учёта переходов и flush; запись подтверждается после сохранения. Геометрия фиксируется при создании."):qsTranslate("MStorage", "Характеристики появятся после исправления параметров.")
     }
    }
   }
  }
 }
 Dialog {
  scale:win.uiScale
  id:settings;objectName:"physicalSettings";title:checked.length>8?qsTranslate("MStorage", "Физические параметры · выбрано HDD: ")+checked.length:qsTranslate("MStorage", "Физические параметры · HDD ")+(checked.length?checked.map(x=>x+1).join(", "):selected+1);modal:true;parent:Overlay.overlay;popupType:Popup.Item;transformOrigin:Popup.TopLeft;x:(win.width-width*scale)/2;y:(win.height-height*scale)/2;margins:-1;width:740;height:Math.min(workspace.height-60,860)
  footer:Item{implicitHeight:50;Row{anchors.right:parent.right;anchors.rightMargin:12;spacing:8
   Button{text:qsTranslate("MStorage", "Применить");onClicked:settings.applied()}
   Button{text:qsTranslate("MStorage", "Закрыть");onClicked:settings.close()}
  }}
  onOpened:{sRpm.text=cfg.rpm;sSpeed.text=cfg.speed;sAccel.text=cfg.accel;sBrake.text=cfg.brake;sMotor.text=cfg.motor_accel;sMotorBrake.text=cfg.motor_brake;sSettle.text=cfg.settle*1000;sRate.text=cfg.head_rate/1048576;sHeads.value=cfg.heads||1;sWear.checked=!!cfg.wear_enabled;sLife.text=String(cfg.wear_limit||10000);sSpread.value=cfg.wear_spread===undefined?20:cfg.wear_spread;sWeak.value=cfg.weak_start||70;sRetries.value=cfg.weak_retries===undefined?1:cfg.weak_retries}
  onApplied:lab.command({cmd:"configure",ids:checked.length?checked:[selected],values:{rpm:win.number(sRpm.text),speed:win.number(sSpeed.text),accel:win.number(sAccel.text),brake:win.number(sBrake.text),motor_accel:win.number(sMotor.text),motor_brake:win.number(sMotorBrake.text),settle:win.number(sSettle.text)/1000,head_rate:win.number(sRate.text)*1048576,heads:sHeads.value,wear_enabled:sWear.checked,wear_limit:win.number(sLife.text),wear_spread:sSpread.value,weak_start:sWeak.value,weak_retries:sRetries.value}})
  contentItem:ScrollView{clip:true;ColumnLayout{width:parent.width;spacing:16
   Muted{text:qsTranslate("MStorage", "Изменения влияют на следующие фазы обслуживания.\nШпиндель плавно достигает нового RPM. Геометрия защищена.");lineHeight:1.6}
   GridLayout{columns:2;Layout.fillWidth:true;columnSpacing:14
    Field{id:sRpm;caption:"RPM"}Field{id:sSpeed;caption:qsTranslate("MStorage", "Скорость каретки, mm/s")}
    Field{id:sAccel;caption:qsTranslate("MStorage", "Разгон каретки, mm/s²")}Field{id:sBrake;caption:qsTranslate("MStorage", "Торможение каретки, mm/s²")}
    Field{id:sMotor;caption:qsTranslate("MStorage", "Разгон двигателя, RPM/s")}Field{id:sMotorBrake;caption:qsTranslate("MStorage", "Торможение двигателя, RPM/s")}
    Field{id:sSettle;caption:qsTranslate("MStorage", "Стабилизация, ms")}Field{id:sRate;caption:qsTranslate("MStorage", "Предел головки, MiB/s")}
   }
   Heading{text:qsTranslate("MStorage", "Независимые каретки и модель износа");font.pixelSize:16}
   RowLayout{Layout.fillWidth:true
    ColumnLayout{Muted{text:qsTranslate("MStorage", "Головок на HDD")}SpinBox{id:sHeads;objectName:"liveHeadCount";from:1;to:8;value:1;editable:true}}
    CheckBox{id:sWear;objectName:"liveWear";text:qsTranslate("MStorage", "Растёт износ")}
    Field{id:sLife;caption:qsTranslate("MStorage", "Ресурс, перезаписей");text:"10000"}
   }
   RowLayout{Layout.fillWidth:true
    ColumnLayout{Muted{text:qsTranslate("MStorage", "Разброс, %")}SpinBox{id:sSpread;from:0;to:90;value:20;editable:true}}
    ColumnLayout{Muted{text:qsTranslate("MStorage", "Слабый от, %")}SpinBox{id:sWeak;from:1;to:99;value:70;editable:true}}
    ColumnLayout{Muted{text:qsTranslate("MStorage", "Повторных оборотов")}SpinBox{id:sRetries;from:0;to:8;value:1;editable:true}}
   }
   Muted{text:"Добавленные головки обслуживают новые запросы. Убираемые заканчивают текущий проход.
Ресурс — модель, а не паспорт HDD. Старые перезаписи не восстанавливаются задним числом.
Уже возникшее повреждение сохраняется при отключении роста износа и повышении ресурса.";Layout.fillWidth:true;wrapMode:Text.Wrap;lineHeight:1.5}
  }
  }
 }
 Dialog {
  scale:win.uiScale
  id:detail;objectName:"sectorDetail";title:"HDD "+(selected+1)+qsTranslate("MStorage", " · карта реальных секторов");modal:true;parent:Overlay.overlay;popupType:Popup.Item;transformOrigin:Popup.TopLeft;x:(win.width-width*scale)/2;y:(win.height-height*scale)/2;margins:-1;width:Math.min(workspace.width-80,1100);height:workspace.height-80
  footer:Item{implicitHeight:50;Button{anchors.right:parent.right;anchors.rightMargin:12;text:qsTranslate("MStorage", "Закрыть");onClicked:detail.close()}}
  contentItem:ColumnLayout{spacing:12
   RowLayout{Layout.fillWidth:true
    ComboBox{id:mapLevel;objectName:"sectorMode";Layout.preferredWidth:210;model:[qsTranslate("MStorage", "Общий вид"),qsTranslate("MStorage", "Дорожки"),qsTranslate("MStorage", "Микроскоп · каждый сектор")];onCurrentIndexChanged:zoom.value=[1,3,12][currentIndex]}
    Button{text:qsTranslate("MStorage", "Здоровье");checkable:true;checked:win.healthMap;onClicked:win.healthMap=checked}
    ComboBox{id:mapKind;enabled:!win.healthMap;Layout.preferredWidth:190;model:[qsTranslate("MStorage", "История записей"),qsTranslate("MStorage", "Занятость ext4")];currentIndex:lab.filesystemMode?1:0;onActivated:lab.setFilesystemMap(currentIndex===1)}
    Muted{text:mapLevel.currentIndex===2?qsTranslate("MStorage", "Размер клеток"):qsTranslate("MStorage", "Масштаб")}
    Slider{id:zoom;from:1;to:20;value:1;Layout.fillWidth:true;onValueChanged:Qt.callLater(function(){var scale=Math.min(viewport.contentWidth,viewport.contentHeight)/((cfg.diameter||95)*1.22);var target=viewport.contentWidth/2+(zoom.value>1?(current.radius||0)*scale:0);viewport.contentX=Math.max(0,Math.min(viewport.contentWidth-viewport.width,target-viewport.width/2));viewport.contentY=Math.max(0,(viewport.contentHeight-viewport.height)/2)})}
    Label{text:mapLevel.currentIndex===2?sectorGrid.cellSize+" px":zoom.value.toFixed(1)+"×";color:"#dbe9f4"}
   }
   Flickable{id:viewport;visible:mapLevel.currentIndex!==2;Layout.fillWidth:true;Layout.fillHeight:true;clip:true;contentWidth:width*zoom.value;contentHeight:height*zoom.value;boundsBehavior:Flickable.StopAtBounds
    Platter{id:large;visible:detail.opened;width:viewport.contentWidth;height:viewport.contentHeight;diskId:selected;detail:mapLevel.currentIndex;filesystem:lab.filesystemMode;healthMode:win.healthMap;heatEnabled:win.heatEnabled;heatSeconds:win.heatSeconds;viewport:Qt.rect(viewport.contentX,viewport.contentY,viewport.width,viewport.height);disk:current}
    ScrollBar.vertical:ScrollBar{}
    ScrollBar.horizontal:ScrollBar{}
   }
   RowLayout{visible:mapLevel.currentIndex===2;Layout.fillWidth:true
    Label{text:"LBA";color:"#dbe9f4"}
    TextField{id:lbaInput;objectName:"sectorLbaInput";Layout.preferredWidth:150;text:"0";inputMethodHints:Qt.ImhDigitsOnly;validator:DoubleValidator{bottom:0;top:Math.max(0,sectorGrid.total-1);decimals:0;notation:DoubleValidator.StandardNotation}
     onAccepted:sectorGrid.goTo(Math.max(0,Math.floor(win.number(text))))}
    Button{text:qsTranslate("MStorage", "Перейти");enabled:lbaInput.acceptableInput&&sectorGrid.total>0;onClicked:sectorGrid.goTo(Math.max(0,Math.floor(win.number(lbaInput.text))))}
    Button{text:"◀";enabled:sectorGrid.total>0;onClicked:sectorGrid.goTo(Math.max(0,sectorGrid.firstLba-sectorGrid.pageSize))}
    Button{text:"▶";enabled:sectorGrid.total>0;onClicked:sectorGrid.goTo(Math.min(sectorGrid.total-1,sectorGrid.firstLba+sectorGrid.pageSize))}
    Button{text:qsTranslate("MStorage", "Следующий записанный");enabled:!sectorGrid.busy;onClicked:sectorGrid.nextWritten()}
    Button{text:qsTranslate("MStorage", "Головка");onClicked:sectorGrid.goTo(selectedLive.lba)}
    Item{Layout.fillWidth:true}
   }
   Connections{target:sectorGrid;function onChanged(){if(!lbaInput.activeFocus&&sectorGrid.loadedCount>0)lbaInput.text=String(sectorGrid.firstLba)}}
   Muted{visible:mapLevel.currentIndex===2;text:qsTranslate("MStorage", "1 клетка = 1 сектор без объединения · LBA ")+sectorGrid.firstLba+"…"+(sectorGrid.firstLba+sectorGrid.loadedCount-1)+" / "+sectorGrid.total+qsTranslate("MStorage", " · колесо прокручивает строки");Layout.fillWidth:true;wrapMode:Text.Wrap}
   Rectangle{visible:mapLevel.currentIndex===2;Layout.fillWidth:true;Layout.fillHeight:true;color:"#0d1721";clip:true
    SectorView{id:sectorGrid;objectName:"exactSectorGrid";anchors.fill:parent;diskId:win.selected;identity:win.current.socket||"";filesystem:lab.filesystemMode;healthMode:win.healthMap;heatEnabled:win.heatEnabled;heatSeconds:win.heatSeconds;cellSize:Math.round(12+zoom.value*4)}
    Repeater{model:sectorGrid.cellSize>=48?sectorGrid.loadedCount:0
     Label{required property int index;x:(index%sectorGrid.columns)*sectorGrid.cellSize+3;y:Math.floor(index/sectorGrid.columns)*sectorGrid.cellSize+3;width:sectorGrid.cellSize-6;height:sectorGrid.cellSize-6;text:"LBA\n"+(sectorGrid.firstLba+index);font.pixelSize:10;color:"#eff6ff";style:Text.Outline;styleColor:"#152432";elide:Text.ElideRight;verticalAlignment:Text.AlignVCenter;horizontalAlignment:Text.AlignHCenter}
    }
   }
   Muted{visible:mapLevel.currentIndex===2;Layout.fillWidth:true;Layout.minimumHeight:44;wrapMode:Text.Wrap
    property var s:sectorGrid.selectedInfo
    text:s.lba!==undefined?qsTranslate("MStorage", "Выбран LBA ")+s.lba+qsTranslate("MStorage", " · дорожка ")+s.track+qsTranslate("MStorage", " · сектор ")+s.sector+" · "+s.bytes+qsTranslate("MStorage", " байт · радиус ")+s.radius.toFixed(5)+qsTranslate("MStorage", " мм · угол ")+s.angle.toFixed(6)+"°\n"+(s.written?qsTranslate("MStorage", "Есть история записи"):qsTranslate("MStorage", "Без истории записи"))+(s.filesystemAvailable?(s.allocated?qsTranslate("MStorage", " · занят ext4"):qsTranslate("MStorage", " · свободен ext4")):qsTranslate("MStorage", " · карта ext4 недоступна"))+qsTranslate("MStorage", " · повреждение: ")+(s.damage||0)+qsTranslate("MStorage", "% · перезаписей: ")+(s.rewrites||0)+qsTranslate("MStorage", " · последнее обращение: ")+win.localized(s.last):qsTranslate("MStorage", "Нажмите клетку для точных координат.")
   }
   Muted{visible:mapLevel.currentIndex===2;text:win.localized(sectorGrid.hoverText)||win.localized(sectorGrid.message)||(win.healthMap?qsTranslate("MStorage", "Здоровье: чем краснее, тем хуже; 100% — невосстановимая ошибка. Рамка — выбранный сектор."):qsTranslate("MStorage", "Бирюзовый — записан, серый — без записи, синий/оранжевый — недавнее чтение/запись, жёлтый — выбранный сектор."));Layout.fillWidth:true;wrapMode:Text.Wrap}
   Muted{visible:mapLevel.currentIndex!==2;text:win.localized(large.hoverText)||qsTranslate("MStorage", "Наведите курсор для точного LBA. Сектора мельче пикселя объединены. Перетаскивайте карту для просмотра.");font.family:"monospace";Layout.fillWidth:true;wrapMode:Text.Wrap}
   Muted{text:lab.filesystemMode?win.localized(lab.filesystemMessage)+qsTranslate("MStorage", " · занятость включает служебные блоки ext4/RAID"):qsTranslate("MStorage", "Бирюзовый — история записей · синий — чтение · янтарный — запись.");font.pixelSize:11;wrapMode:Text.Wrap;Layout.fillWidth:true}
  }
 }
 Dialog {
  scale:win.uiScale
  id:connectDialog;objectName:"connectDialog";title:qsTranslate("MStorage", "Подключение виртуального хранилища");modal:true;parent:Overlay.overlay;popupType:Popup.Item;transformOrigin:Popup.TopLeft;x:(win.width-width*scale)/2;y:(win.height-height*scale)/2;margins:-1;width:620
  property bool virgin:false
  onOpened:{virgin=lab.isVirginProject();connectMode.currentIndex=virgin?2:0}
  footer:Item{implicitHeight:55
   Row{anchors.right:parent.right;anchors.rightMargin:12;spacing:8
    Button{text:qsTranslate("MStorage", "Отмена");onClicked:connectDialog.reject()}
    Button{text:connectMode.currentIndex===2?(manifest.raid?qsTranslate("MStorage", "Создать RAID 0 и ext4"):qsTranslate("MStorage", "Создать ext4")):qsTranslate("MStorage", "Подключить");enabled:!(connectDialog.virgin&&connectMode.currentIndex===0);onClicked:connectDialog.accept()}
   }
  }
  contentItem:ColumnLayout{spacing:16
   Label{text:qsTranslate("MStorage", "Будут подключены только образы этого проекта через Linux NBD.\nДля системных действий появится запрос polkit.");wrapMode:Text.Wrap;Layout.fillWidth:true;color:"#dbe9f4";lineHeight:1.6}
   Label{visible:connectDialog.virgin;text:manifest.raid?qsTranslate("MStorage", "Новый проект: все HDD пустые. Сначала создайте RAID 0 и файловую систему либо подключите чистые диски для ручной подготовки."):qsTranslate("MStorage", "Новый HDD пустой. Сначала создайте файловую систему либо подключите чистый диск для ручной разметки.");wrapMode:Text.Wrap;Layout.fillWidth:true;color:"#ffbd78"}
   ComboBox{id:connectMode;objectName:"connectMode";Layout.fillWidth:true;model:[qsTranslate("MStorage", "Подключить и смонтировать существующую FS"),qsTranslate("MStorage", "Только блочные устройства — разметка вручную"),qsTranslate("MStorage", "Создать ext4 на новых образах (форматирование)")]}
   Label{text:connectMode.currentIndex===1?qsTranslate("MStorage", "Появятся устройства /dev/nbdN. Разделы и файловую систему можно создать через KDE Partition Manager."):connectMode.currentIndex===2?qsTranslate("MStorage", "Подтверждая этот режим, вы создаёте новую ext4 и RAID, если он выбран. Форматирование разрешено только на новых образах без записей."):qsTranslate("MStorage", "Тип файловой системы определяется автоматически. Поддержка зависит от драйверов и инструментов Linux.");wrapMode:Text.Wrap;Layout.fillWidth:true;color:connectMode.currentIndex===2?"#ffbd78":"#9ab1c6";lineHeight:1.4}
  }
  onAccepted:lab.connectDevices(connectMode.currentIndex===2,connectMode.currentIndex===1)
 }
 Dialog {
  id:faultDialog;objectName:"mediaFaultDialog";scale:win.uiScale;title:qsTranslate("MStorage", "Дефекты виртуальной поверхности");modal:true;parent:Overlay.overlay;popupType:Popup.Item;transformOrigin:Popup.TopLeft;x:(win.width-width*scale)/2;y:(win.height-height*scale)/2;margins:-1;width:680
  property var ids:[]
  onOpened:{ids=win.checked.length?win.checked.slice():[win.selected];faultFirst.text=String(selectedLive.lba);faultConfirm.checked=false}
  contentItem:ColumnLayout{spacing:14
   Muted{text:qsTranslate("MStorage", "Выбрано HDD: ")+faultDialog.ids.length+qsTranslate("MStorage", ". Будет повреждён один и тот же диапазон LBA каждого выбранного диска.");Layout.fillWidth:true;wrapMode:Text.Wrap}
   RowLayout{Layout.fillWidth:true
    Field{id:faultFirst;objectName:"mediaFaultFirst";caption:qsTranslate("MStorage", "Первый LBA");text:"0"}
    Field{id:faultCount;objectName:"mediaFaultCount";caption:qsTranslate("MStorage", "Число секторов (до 1 млн)");text:"1"}
    ColumnLayout{Muted{text:qsTranslate("MStorage", "Повреждение, %")}SpinBox{id:faultDamage;objectName:"mediaFaultDamage";from:1;to:100;value:100;editable:true}}
   }
   Label{text:qsTranslate("MStorage", "100% — реальная ошибка чтения/записи виртуального сектора. Слабые сектора вызывают повторные проходы. Повреждение сохраняется после перезапуска и действует на следующие проходы; уже начатый пакет завершается. Это может привести к ошибкам виртуальной файловой системы и RAID 0.");wrapMode:Text.Wrap;color:"#ffb5bb";Layout.fillWidth:true}
   CheckBox{id:faultConfirm;objectName:"mediaFaultConfirm";text:qsTranslate("MStorage", "Подтверждаю изменение виртуальных образов")}
   RowLayout{Layout.alignment:Qt.AlignRight
    Button{text:qsTranslate("MStorage", "Отмена");onClicked:faultDialog.close()}
    Button{text:qsTranslate("MStorage", "Применить повреждения");objectName:"applyMediaFault";enabled:faultConfirm.checked&&!lab.busy;onClicked:{lab.markHealth(faultDialog.ids,win.number(faultFirst.text),win.number(faultCount.text),faultDamage.value);win.healthMap=true;faultDialog.close()}}
   }
  }
 }
 Dialog{scale:win.section==="ssd"?win.ssdScale:win.uiScale;id:errorDialog;objectName:"mainErrorDialog";title:qsTranslate("MStorage", "Операция не выполнена");modal:true;parent:Overlay.overlay;popupType:Popup.Item;transformOrigin:Popup.TopLeft;x:(win.width-width*scale)/2;y:(win.height-height*scale)/2;margins:-1;width:660;standardButtons:Dialog.Ok;onAccepted:lab.clearError();contentItem:Label{text:win.localized(lab.error);wrapMode:Text.Wrap;color:"#ffb5bb"}}
 Dialog{scale:win.uiScale;id:preferences;title:qsTranslate("MStorage", "Настройки интерфейса");modal:true;parent:Overlay.overlay;popupType:Popup.Item;transformOrigin:Popup.TopLeft;x:(win.width-width*scale)/2;y:(win.height-height*scale)/2;margins:-1;width:520;standardButtons:Dialog.Close;contentItem:ColumnLayout{spacing:16;
  Label{text:qsTranslate("MStorage", "Главное окно: ")+Math.round(win.uiScale*100)+"%";color:"#e3edf7"}
  Slider{Layout.fillWidth:true;from:0.65;to:1.6;stepSize:0.05;value:win.uiScale;onMoved:win.uiScale=value}
  Label{text:qsTranslate("MStorage", "Окно монитора: ")+Math.round(win.monitorScale*100)+"%";color:"#e3edf7"}
  Slider{Layout.fillWidth:true;from:0.65;to:1.6;stepSize:0.05;value:win.monitorScale;onMoved:win.adjustMonitorScale(value)}
  Muted{text:"Каждое окно имеет собственный масштаб.
Ctrl + / − / 0 также меняют масштаб активного окна.";lineHeight:1.5}
  Label{text:qsTranslate("MStorage", "Размер карточек HDD: ")+Math.round(win.cardSize)+" px";color:"#e3edf7"}
  Slider{Layout.fillWidth:true;from:170;to:600;value:win.cardSize;onMoved:win.cardSize=value}
  Button{text:qsTranslate("MStorage", "Сбросить оба масштаба и размер HDD");onClicked:{win.uiScale=1;win.monitorScale=1;win.cardSize=300}}
  Button{text:qsTranslate("MStorage", "Открыть монитор проекта ↗");enabled:win.opened;onClicked:showMonitor()}
 Muted{text:qsTranslate("MStorage", "Тёмная тема · аппаратный Qt Quick\nСтатистика: 1 Hz · механика до 60 Hz\nМеханика исполняется независимо от GUI.");lineHeight:1.7}CheckBox{text:qsTranslate("MStorage", "Показывать графики (при достаточной высоте окна)");checked:win.showGraphs;onToggled:win.showGraphs=checked}}}
 }
 ApplicationWindow {
  palette:win.palette; font:win.font
  id:monitor;objectName:"projectMonitor";property bool compactView:disks.length>=10;title:qsTranslate("MStorage", "Монитор проекта · ")+(manifest.name||"MStorageEmulator")
  width:1280;height:780;minimumWidth:Math.ceil(920*win.monitorScale);minimumHeight:Math.ceil(440*win.monitorScale);color:"#0c121b"
  transientParent:win
  Shortcut{sequences:["Ctrl++","Ctrl+="];onActivated:win.adjustMonitorScale(win.monitorScale+0.05)}
  Shortcut{sequence:"Ctrl+-";onActivated:win.adjustMonitorScale(win.monitorScale-0.05)}
  Shortcut{sequence:"Ctrl+0";onActivated:win.adjustMonitorScale(1)}
  Item {width:monitor.width/win.monitorScale;height:monitor.height/win.monitorScale;scale:win.monitorScale;transformOrigin:Item.TopLeft
   ColumnLayout{anchors.fill:parent;anchors.margins:20;spacing:12
    RowLayout{Layout.fillWidth:true
     Heading{text:qsTranslate("MStorage", "Монитор · ")+(manifest.name||qsTranslate("MStorage", "Проект не открыт"));Layout.fillWidth:true;elide:Text.ElideRight}
     ZoomControls{objectName:"monitorZoom";value:win.monitorScale;onRequested:function(value){win.adjustMonitorScale(value)}}
    }
    Muted{text:disks.length+" HDD · "+fmt(capacity())+" · "+raidStatus()+qsTranslate("MStorage", " · активных ")+active()+qsTranslate("MStorage", " · очередь ")+queues()}
    RowLayout{Layout.fillWidth:true
     Metric{caption:qsTranslate("MStorage", "ЧТЕНИЕ");value:hist.length?speed(hist[hist.length-1].read):"0";accent:"#69bfff"}
     Metric{caption:qsTranslate("MStorage", "ЗАПИСЬ");value:hist.length?speed(hist[hist.length-1].write):"0";accent:"#ffb35b"}
     Metric{caption:"IOPS";value:hist.length?hist[hist.length-1].iops.toFixed(0):"0"}
     Metric{caption:"CPU / RAM";value:lab.cpu.toFixed(1)+"% / "+lab.ram.toFixed(0)+" MiB"}
    }
    RowLayout{Layout.fillWidth:true
     Button{text:qsTranslate("MStorage", "Подробный список");checkable:true;checked:!monitor.compactView;onClicked:monitor.compactView=false}
     Button{text:qsTranslate("MStorage", "Плитки индикаторов");checkable:true;checked:monitor.compactView;onClicked:monitor.compactView=true}
     Item{Layout.fillWidth:true}
     Muted{text:monitor.compactView?qsTranslate("MStorage", "Все шесть индикаторов каждого HDD"):qsTranslate("MStorage", "Скорости, LBA и задержки каждого HDD")}
    }
    Muted{visible:!monitor.compactView;text:qsTranslate("MStorage", "HDD / УСТРОЙСТВО     POWER · READY · READ · WRITE · SEEK · ERROR       RPM / ОПЕРАЦИЯ / СКОРОСТЬ / ЗАДЕРЖКА");font.pixelSize:11;Layout.fillWidth:true;wrapMode:Text.Wrap}
    ListView{id:monitorList;objectName:"monitorList";visible:!monitor.compactView;Layout.fillWidth:true;Layout.fillHeight:true;clip:true;model:disks.length;reuseItems:true;spacing:4;ScrollBar.vertical:ScrollBar{}
     delegate:Panel{required property int index;property var drive:disks[index]||({});width:monitorList.width;height:100
      LiveState{id:rowLive;diskId:index;anchors.fill:parent}
      border.color:selected===index?"#42cfb6":"#243344"
      ColumnLayout{anchors.fill:parent;anchors.margins:10;spacing:5
       RowLayout{Layout.fillWidth:true
        Label{text:"HDD "+(index+1)+" · "+(devicePath(index)||qsTranslate("MStorage", "отключён"));color:"#e3edf7";Layout.preferredWidth:150;elide:Text.ElideRight}
        Activity{full:true;drive:parent.parent.parent.drive;live:rowLive}
        Item{Layout.fillWidth:true}
        Label{text:Math.round(rowLive.rpm)+" RPM · "+win.phase(rowLive.phase);color:"#4bd3b8";Layout.fillWidth:true;elide:Text.ElideRight}
        ToolButton{text:qsTranslate("MStorage", "Карта ↗");onClicked:{win.selected=index;win.raise();detail.open()}}
       }
       Muted{text:qsTranslate("MStorage", "Чтение ")+speed((drive.rates||{}).read||0)+qsTranslate("MStorage", " · запись ")+speed((drive.rates||{}).write||0)+" · IOPS "+((drive.rates||{}).iops||0).toFixed(0)+qsTranslate("MStorage", " · очередь ")+(drive.queue||0)+" · AVG "+((drive.latency||0)*1000).toFixed(2)+qsTranslate("MStorage", " мс · LBA ")+(drive.lba||0);Layout.fillWidth:true;elide:Text.ElideRight}
       Label{visible:!!drive.error;text:win.localized(drive.error)||"";color:"#ff8490";Layout.fillWidth:true;elide:Text.ElideRight}
      }
     }
    }
    GridView{id:monitorGrid;objectName:"monitorGrid";visible:monitor.compactView;Layout.fillWidth:true;Layout.fillHeight:true;clip:true;model:disks.length;reuseItems:true
     property int columns:Math.max(1,Math.floor(width/220))
     cellWidth:width/columns;cellHeight:94;ScrollBar.vertical:ScrollBar{}
     delegate:Panel{required property int index;property var drive:disks[index]||({});width:monitorGrid.cellWidth-6;height:monitorGrid.cellHeight-6;border.color:selected===index?"#42cfb6":"#243344"
      LiveState{id:tileLive;diskId:index;anchors.fill:parent}
      ColumnLayout{anchors.fill:parent;anchors.margins:9;spacing:5
       RowLayout{Layout.fillWidth:true
        Label{text:"HDD "+(index+1);color:"#e3edf7";font.bold:true}
        Item{Layout.fillWidth:true}
        Muted{text:Math.round(tileLive.rpm)+" RPM";font.pixelSize:10}
       }
       Activity{drive:parent.parent.drive;live:tileLive}
       Muted{text:win.phase(tileLive.phase)+" · R "+((drive.rates||{}).read/1048576||0).toFixed(1)+" / W "+((drive.rates||{}).write/1048576||0).toFixed(1)+" MiB/s";font.pixelSize:10;Layout.fillWidth:true;elide:Text.ElideRight}
      }
      TapHandler{onTapped:win.selected=index;onDoubleTapped:{win.selected=index;win.raise();detail.open()}}
     }
    }
    Muted{text:lab.busy?win.localized(lab.systemMessage):lab.mountPath?qsTranslate("MStorage", "Смонтировано: ")+lab.mountPath:qsTranslate("MStorage", "Монитор использует тот же движок. Закрытие этого окна не отключает HDD.");Layout.fillWidth:true;elide:Text.ElideRight}
   }
  }
 }
}
