#include "window.h"
#include <QApplication>
#include <QDir>
#include <QStyleFactory>

int main(int argc, char **argv) {
    // Reject Qt command-line extensions before the GUI parses its arguments.
    if (argc != 1) return 2;
    for (const char *key : {"QT_PLUGIN_PATH", "QT_QPA_PLATFORM_PLUGIN_PATH", "QT_QPA_PLATFORM",
                            "QT_QPA_PLATFORMTHEME", "QT_STYLE_OVERRIDE", "QT_DEBUG_PLUGINS",
                            "QT_LOGGING_RULES", "QT_QPA_GENERIC_PLUGINS", "QT_IM_MODULE",
                            "OPENSSL_CONF", "OPENSSL_MODULES", "OPENSSL_ENGINES",
                            "FONTCONFIG_PATH", "FONTCONFIG_FILE"}) {
        qunsetenv(key);
    }
    // A trusted launch directory and libraries are prerequisites. The loader
    // resolves dependencies before main, so these checks cannot sandbox DLLs.
    QApplication app(argc, argv);
    app.setApplicationName("WEBwarden");
    app.setApplicationVersion("0.0.1");
    app.setQuitOnLastWindowClosed(true);
    if (!QDir::setCurrent(QCoreApplication::applicationDirPath())) return 2;
    app.setStyle(QStyleFactory::create("Fusion"));
    Window window;
    window.show();
    return app.exec();
}
