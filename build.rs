use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

fn main() {
    let files = [
        "qml/Main.qml",
        "qml/InboxPage.qml",
        "qml/MessageList.qml",
        "qml/MessageRow.qml",
        "qml/ConversationPage.qml",
        "qml/ReadPage.qml",
        "qml/ReplyChooser.qml",
        "qml/ComposePage.qml",
        "qml/RecipientField.qml",
        "qml/AttachPage.qml",
        "qml/FoldersPage.qml",
        "qml/AccountsPage.qml",
        "qml/SetupPage.qml",
        "qml/SettingsPage.qml",
        "qml/SearchPage.qml",
    ]
    .map(QmlFile::from);
    CxxQtBuilder::new_qml_module(QmlModule::new("Mosaic.Mail").qml_files(files))
        .qt_module("Quick")
        .include_dir("include")
        .file("src/bridge.rs")
        .build();
}
