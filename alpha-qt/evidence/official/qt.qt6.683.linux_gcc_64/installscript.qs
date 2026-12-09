/****************************************************************************
**
** Copyright (C) 2025 The Qt Company Ltd.
** Contact: https://www.qt.io/licensing/
**
** This file is part of the release tools of the Qt Toolkit.
**
** $QT_BEGIN_LICENSE:GPL-EXCEPT$
** Commercial License Usage
** Licensees holding valid commercial Qt licenses may use this file in
** accordance with the commercial license agreement provided with the
** Software or, alternatively, in accordance with the terms contained in
** a written agreement between you and The Qt Company. For licensing terms
** and conditions see https://www.qt.io/terms-conditions. For further
** information use the contact form at https://www.qt.io/contact-us.
**
** GNU General Public License Usage
** Alternatively, this file may be used under the terms of the GNU
** General Public License version 3 as published by the Free Software
** Foundation with exceptions as appearing in the file LICENSE.GPL3-EXCEPT
** included in the packaging of this file. Please review the following
** information to ensure the GNU General Public License requirements will
** be met: https://www.gnu.org/licenses/gpl-3.0.html.
**
** $QT_END_LICENSE$
**
****************************************************************************/

// constructor
function Component()
{
    // add dependency to mocwrapper to install it first
    if (installer.componentByName("mocwrapper"))
        component.addDependency("mocwrapper");
}

Component.prototype.createOperations = function()
{
    component.createOperations();

    // Check if we are using arm based linux and set toolChain value accordingly.

    if ("64" == "arm64")
        toolChain = "arm-linux-generic-elf-64bit";
    else
        toolChain = "x86-linux-generic-elf-64bit";

    if (installer.value("os") == "x11") {
        var qtPath = "@TargetDir@" + "/6.8.3/gcc_64";
        var qmakeBinary = "@TargetDir@" + "/6.8.3/gcc_64/bin/qmake";

        if (installer.value("SDKToolBinary") == "")
            return;

        component.addOperation("Execute",
                               ["@SDKToolBinary@", "addQt",
                                "--id", component.name,
                                "--name", "Qt %{Qt:Version}",
                                "--type", "Qt4ProjectManager.QtVersion.Desktop",
                                "--qmake", qmakeBinary,
                                "UNDOEXECUTE", "{0,2}",
                                "@SDKToolBinary@", "rmQt", "--id", component.name]);

        var kitName = component.name + "_kit";
        component.addOperation("Execute",
                               ["@SDKToolBinary@", "addKit",
                                "--id", kitName,
                                "--name", "Desktop Qt %{Qt:Version}",
                                "--Ctoolchain", toolChain,
                                "--Cxxtoolchain", toolChain,
                                "--qt", component.name,
                                "--debuggerengine", "1",
                                "--devicetype", "Desktop",
                                "UNDOEXECUTE", "{0,2}",
                                "@SDKToolBinary@", "rmKit", "--id", kitName]);

        // create qt.conf file
        createQtConfFiles(component, installer.value("TargetDir") + "/6.8.3/gcc_64", "Qt-6.8.3")

        // is this OpenSource installation?
        var isOpenSource = "true";
        if (['true', 'yes', '1'].indexOf(isOpenSource) >= 0) {
            // patch qconfig.pri
            var qconfigFile = qtPath + "/mkspecs/qconfig.pri";
            component.addOperation("LineReplace", qconfigFile, "QT_EDITION =", "QT_EDITION = OpenSource");
            component.addOperation("LineReplace", qconfigFile, "QT_LICHECK = licheck64", "QT_LICHECK =");
        }
        // install mocwrapper
        if (installer.componentByName("mocwrapper")) {
            install_mocwrapper(component, "@TargetDir@" + "/6.8.3/gcc_64" + "/libexec");
            // add operation for installing Qt version string file
            var qtVersionFilePath = installer.value("TargetDir") + "/6.8.3/gcc_64";
            qtVersionFilePath += "/libexec/mocwrapper_qt_version";
            component.addOperation("AppendFile", qtVersionFilePath, "6.8.3");
        }
    }
}

