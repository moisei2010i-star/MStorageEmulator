#pragma once

#include <QHash>
#include <QRegularExpression>
#include <QTranslator>
#include <QVector>

class QQmlApplicationEngine;

class Language : public QTranslator {
  Q_OBJECT
  Q_PROPERTY(QString code READ code WRITE setCode NOTIFY changed)

public:
  explicit Language(QQmlApplicationEngine &engine, const QString &overrideCode,
                    bool saveSelection = true);
  QString code() const { return m_code; }
  void setCode(const QString &code);
  Q_INVOKABLE QString text(const QString &source) const;
  QString translate(const char *context, const char *source, const char *disambiguation,
                    int n) const override;
  bool isEmpty() const override { return m_strings.isEmpty(); }

signals:
  void changed();

private:
  struct Pattern {
    QRegularExpression source;
    QString translation;
  };

  void apply(const QString &code);
  QQmlApplicationEngine &m_engine;
  QString m_code;
  bool m_saveSelection;
  QHash<QString, QString> m_strings;
  QVector<Pattern> m_patterns;
  QTranslator m_qtBase, m_qtQuick;
  bool m_qtBaseAvailable = false;
  bool m_qtQuickAvailable = false;
};
