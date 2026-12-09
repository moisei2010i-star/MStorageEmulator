// Exercises the real QML controls and Rust validator using local, unattached images.
function require(condition, message) { if (!condition) throw new Error(message); }
function stage(n) {
    var wizard = ui.creationWizard, profile = ui.diskPreset;
    if (n === 0) {
        ui.projectMonitor.compactView=false;
        wizard.open();
        require(profile.count === 60, "Expected 60 selectable presets");
        for (var i = 0; i < profile.count; i++) {
            profile.currentIndex = i; profile.activated(i);
            var result = lab.validateConfig(wizard.candidate);
            require(result.ok, "Invalid preset in visible form: " + i + " " + result.error);
        }
        ui.diskCapacity.text = "0,1";
        require(!lab.validateConfig(wizard.candidate).ok, "Invalid capacity accepted");
        wizard.commit();
        require(wizard.visible, "Invalid form closed and lost input");
        profile.currentIndex = 0; profile.activated(0);
        ui.diskRpm.text = "3600,5";
        require(wizard.candidate.rpm === 3600.5, "Russian decimal comma not parsed");
        require(lab.validateConfig(wizard.candidate).ok, "Valid decimal RPM rejected");
        require(ui.diskCount.to === 1920, "Wizard still limits HDD count");
        ui.diskCount.value = 1920;
        require(ui.diskCount.value === 1920, "1920 count cannot be selected");
        window.uiScale = 0.65; window.cardSize = 170;
        var mainScale=window.uiScale;
        ui.monitorZoom.requested(1.25);
        require(window.monitorScale===1.25 && window.uiScale===mainScale, "Monitor zoom changes main window");
        ui.mainZoom.requested(0.75);
        require(window.uiScale===0.75 && window.monitorScale===1.25, "Main zoom changes monitor");
        window.uiScale=0.65;
        window.showMonitor();
    } else if (n === 1) {
        require(wizard.width * window.uiScale <= window.width, "Wizard outside window at 65%");
        wizard.close();
        require(ui.projectMonitor.visible, "Monitor did not open");
        require(ui.monitorList.count === window.disks.length, "Monitor omits disks");
        ui.projectMonitor.close(); require(!ui.projectMonitor.visible, "Monitor close failed");
        window.showMonitor(); require(ui.projectMonitor.visible, "Monitor reopen failed");
        window.uiScale = 1.6; window.monitorScale=1.6; window.cardSize = 190;
    } else if (n === 2) {
        require(ui.diskGrid.width > 0 && ui.diskGrid.height >= 160, "Disk view lost at 160%");
        require(ui.projectMonitor.visible, "Scaling closed monitor");
        var items = ui.diskGrid.contentItem.children, rendered = 0;
        for (var j=0; j<items.length; j++) if(items[j].objectName === "diskCard") rendered++;
        require(rendered > 0 && (window.disks.length <= 20 || rendered < window.disks.length), "Main grid creates all HDD graphics");
        ui.diskGrid.positionViewAtEnd(); ui.monitorList.positionViewAtEnd();
    } else if (n === 3) {
        require(ui.monitorList.atYEnd, "Cannot reach final HDD in monitor");
        require(ui.diskGrid.atYEnd, "Cannot reach final HDD in main grid");
        window.uiScale = 1; window.monitorScale=1; window.cardSize = 300;
        ui.projectMonitor.compactView=true;
        require(ui.monitorGrid.count===window.disks.length, "Indicator tiles omit HDD");
        ui.projectMonitor.close();
        ui.connectDialog.open();
        require(ui.connectMode.currentIndex===(lab.isVirginProject()?2:0), "Wrong connection mode for new/existing project");
        ui.connectDialog.close();
        require(lab.canClose(), "Closing monitor changed device ownership");
        var path = lab.projectRoot() + "/delete-check-" + Date.now();
        var config = lab.defaults();
        config.capacity = 64 * 1048576;
        require(lab.createProject(path, "Disposable deletion check", 1, false, 65536, config),
                "Deletion fixture failed: " + lab.error);
        window.confirmProjectDeletion(path);
        require(ui.deleteProjectDialog.targetPath === path, "Confirmation lost the project path");
        ui.deleteProjectDialog.reject();
        require(lab.state.path === path, "Cancel affected the active project");
        window.confirmProjectDeletion(path);
        ui.deleteProjectDialog.accept();
        require(!lab.state.path && !lab.error, "Confirmed deletion failed: " + lab.error);
        lab.openProject(path);
        require(!lab.state.path && lab.error, "Deleted project is still openable");
        lab.clearError();
        console.log("PASS: cancel preserves a project and confirmation moves a format-5 project to trash");
        console.log("PASS: 60 presets, Russian decimals, invalid input retained, 65/160% independent window scales and zoom controls, monitor lifecycle and all HDD, virtualized scrolling");
    }
}
