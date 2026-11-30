// Spike B P3: a custom view step. It is the `notesqml` view module loaded as an instance
// (pikkoview) whose qmlFilename points here (branding directory). It reads the global
// storage the `users` view filled, writes its own key, and tries to gate "Next".
import QtQuick
import QtQuick.Controls
import io.calamares.core 1.0
import io.calamares.ui 1.0

Item {
    id: root
    Rectangle { anchors.fill: parent; color: "#FFF3EE" }
    Column {
        anchors.centerIn: parent
        spacing: 12
        Text { text: "Pikko view probe"; font.pixelSize: 26; Accessible.name: "Pikko view probe"; Accessible.role: Accessible.StaticText }
        Text { id: seen; text: "waiting"; Accessible.name: seen.text; Accessible.role: Accessible.StaticText }
        CheckBox { id: ack; text: "I understand"; Accessible.name: "I understand" }
    }
    function onActivate() {
        var name = Global.value("fullname")
        seen.text = "fullname=" + name
        Global.insert("pikkoViewSaw", name)
        console.log("PROBE qml nextEnabled=" + ViewManager.nextEnabled)
        try { ViewManager.nextEnabled = false; console.log("PROBE qml set nextEnabled ok") }
        catch (e) { console.log("PROBE qml cannot set nextEnabled: " + e) }
        console.log("PROBE qml nextEnabled after=" + ViewManager.nextEnabled)
    }
    function onLeave() { Global.insert("pikkoViewAck", ack.checked) }
}
