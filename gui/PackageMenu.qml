import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

ApplicationWindow {
    function choose(action) {
        Qt.exit(action + (uiLanguage.code === "ru" ? 10 : 0))
    }

    width: 410
    height: content.implicitHeight + 48
    minimumWidth: width
    minimumHeight: height
    visible: true
    title: "MStorageEmulator " + Qt.application.version

    ColumnLayout {
        id: content
        anchors.fill: parent
        anchors.margins: 24
        spacing: 10

        Label {
            text: "MStorageEmulator " + Qt.application.version
            font.pixelSize: 22
            Layout.bottomMargin: 8
        }
        LanguagePicker { Layout.fillWidth: true }
        Label {
            visible: packageError.length > 0
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            text: qsTranslate("MStorage", "Не удалось записать файлы. Подробности:") + "\n" + packageError
        }
        Button {
            visible: !packageError.length
            Layout.fillWidth: true
            text: qsTranslate("MStorage", "Запустить без установки")
            onClicked: choose(20)
        }
        Button {
            visible: !packageError.length
            Layout.fillWidth: true
            text: qsTranslate("MStorage", "Запустить с данными рядом с файлом")
            onClicked: choose(22)
        }
        Button {
            visible: !packageError.length
            Layout.fillWidth: true
            text: packageInstalled ? qsTranslate("MStorage", "Обновить установленную копию")
                                   : qsTranslate("MStorage", "Установить для меня")
            onClicked: choose(21)
        }
        Button {
            Layout.fillWidth: true
            text: qsTranslate("MStorage", "Закрыть")
            onClicked: Qt.quit()
        }
    }
}
