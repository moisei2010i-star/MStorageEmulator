#pragma once
#include <QString>
extern "C" void msl_log(const char *);

// Never forward arbitrary messages, arguments, file names or helper output.
inline void diagnostic(const QString &event) {
  msl_log(event.toUtf8().constData());
}

inline QString failureKind(const QString &message) {
  const auto text = message.toLower();
  if (text.contains("authentication failed") || text.contains("not authorized"))
    return "authorization_failed";
  if (text.contains("permission denied") || text.contains("os error 13"))
    return "permission_denied";
  if (text.contains("os error 28") || text.contains("no space left"))
    return "no_space";
  if (text.contains("os error 2)") || text.contains("no such file"))
    return "missing_file";
  if (text.contains("busy") || text.contains("занят"))
    return "busy";
  if (text.contains("sun_len")) return "socket_path_too_long";
  if (text.contains("nbd")) return "nbd";
  if (text.contains("project.json")) return "project_metadata";
  if (text.contains("qml")) return "qml";
  if (text.contains("opengl") || text.contains("egl")) return "graphics";
  if (text.contains("platform plugin")) return "platform_plugin";
  return "unspecified";
}
