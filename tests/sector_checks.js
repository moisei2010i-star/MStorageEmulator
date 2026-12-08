function require(v,message){if(!v)throw new Error(message);}
function stage(n){
 var grid=ui.exactSectorGrid;
 if(n===0){window.uiScale=1;ui.sectorDetail.open();ui.sectorMode.currentIndex=2;grid.goTo(0);}
 else if(n===1){require(grid.loadedCount>0,"Sector map did not load");require(grid.total>1,"Missing actual capacity");grid.goTo(grid.total-1);}
 else if(n===2){require(grid.loadedCount===1,"Final LBA was aggregated with neighbours");require(grid.selectedInfo.lba===grid.total-1,"Wrong final LBA");require(grid.selectedInfo.written===true,"Real final-sector data invisible");require(grid.selectedInfo.sector===grid.total-1,"Dense fixture single-track geometry mismatch");}
 else if(n===3){grid.cellSize=160;grid.goTo(7);}
 else if(n===4){require(grid.firstLba===7,"LBA navigation failed");require(!grid.selectedInfo.written,"Unwritten sector reported as written");grid.nextWritten();}
 else if(n===5){require(grid.firstLba===grid.total-1,"Next-written search missed final LBA");require(grid.selectedInfo.written,"Written sector not selected");ui.sectorDetail.close();console.log("PASS: exact sector microscope loads real final LBA, respects single-sector geometry, zooms, navigates and finds recorded data without aggregation");}
}
