import QtQuick
import QtQuick.Controls

ComboBox {
    objectName: "interfaceLanguage"
    model: [
        { label: "English", code: "en" },
        { label: "Русский", code: "ru" }
    ]
    textRole: "label"
    valueRole: "code"
    currentIndex: uiLanguage.code === "ru" ? 1 : 0
    onActivated: function(index) { uiLanguage.code = model[index].code }
    Accessible.name: qsTranslate("MStorage", "Язык интерфейса")
    ToolTip.text: Accessible.name
    ToolTip.visible: hovered
}
