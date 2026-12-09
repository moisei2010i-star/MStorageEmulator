#include "language.h"

#include <QCoreApplication>
#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLibraryInfo>
#include <QLocale>
#include <QQmlApplicationEngine>
#include <QSettings>

Language::Language(QQmlApplicationEngine &engine, const QString &overrideCode,
                   bool saveSelection)
    : m_engine(engine), m_saveSelection(saveSelection) {
  QFile catalog(":/translations/en.json");
  if (catalog.open(QIODevice::ReadOnly)) {
    const auto objects = QJsonDocument::fromJson(catalog.readAll()).object();
    const auto strings = objects["strings"].toObject();
    for (auto it = strings.constBegin(); it != strings.constEnd(); ++it)
      m_strings.insert(it.key(), it.value().toString());
    for (const auto &entry : objects["patterns"].toArray()) {
      const auto pair = entry.toArray();
      m_patterns.append({QRegularExpression(pair.at(0).toString()), pair.at(1).toString()});
    }
  }

  const auto translations = QLibraryInfo::path(QLibraryInfo::TranslationsPath);
  m_qtBaseAvailable = m_qtBase.load("qtbase_ru", translations);
  m_qtQuickAvailable = m_qtQuick.load("qtdeclarative_ru", translations);
  const auto native = QLocale::system().language() == QLocale::Russian ? "ru" : "en";
  const auto saved = QSettings().value("ui/language", native).toString();
  apply(overrideCode == "ru" || overrideCode == "en" ? overrideCode : saved);
}

void Language::setCode(const QString &code) {
  if ((code != "en" && code != "ru") || code == m_code)
    return;
  if (m_saveSelection)
    QSettings().setValue("ui/language", code);
  apply(code);
}

void Language::apply(const QString &code) {
  m_code = code == "ru" ? "ru" : "en";
  QCoreApplication::removeTranslator(this);
  QCoreApplication::removeTranslator(&m_qtBase);
  QCoreApplication::removeTranslator(&m_qtQuick);
  if (m_code == "ru") {
    if (m_qtBaseAvailable)
      QCoreApplication::installTranslator(&m_qtBase);
    if (m_qtQuickAvailable)
      QCoreApplication::installTranslator(&m_qtQuick);
  } else {
    QCoreApplication::installTranslator(this);
  }
  QLocale::setDefault(QLocale(m_code == "ru" ? QLocale::Russian : QLocale::English));
  m_engine.setUiLanguage(m_code);
  emit changed();
}

QString Language::translate(const char *context, const char *source, const char *, int) const {
  if (QByteArrayView(context) != "MStorage")
    return {};
  return m_strings.value(QString::fromUtf8(source));
}

QString Language::text(const QString &source) const {
  if (m_code == "ru" || source.isEmpty())
    return source;
  const auto exact = m_strings.constFind(source);
  if (exact != m_strings.constEnd())
    return exact.value();
  for (const auto &pattern : m_patterns) {
    const auto match = pattern.source.match(source);
    if (!match.hasMatch())
      continue;
    QString result = pattern.translation;
    for (int i = match.lastCapturedIndex(); i > 0; --i)
      result.replace(QStringLiteral("{%1}").arg(i), text(match.captured(i)));
    return result;
  }
  return source;
}
