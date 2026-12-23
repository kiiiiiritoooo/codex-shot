// SPDX-License-Identifier: GPL-3.0-or-later
#include "shotcontext.h"
#include <QDeadlineTimer>
#include <QDir>
#include <QProcess>
#include <QThread>
#include <QFileInfo>
#include <QHash>
#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>

namespace snow_shot::codex {
namespace {
using namespace Qt::StringLiterals;

QString findBundle(NSString* bundleId, const QStringList& names) {
    auto* url = [NSWorkspace.sharedWorkspace URLForApplicationWithBundleIdentifier:bundleId];
    QStringList candidates;
    if (url.isFileURL)
        candidates.append(QString::fromNSString(url.path));
    for (const auto& name : names) {
        candidates.append(u"/Applications/"_s + name + u".app"_s);
        candidates.append(QDir::homePath() + u"/Applications/"_s + name + u".app"_s);
    }
    for (const auto& path : candidates) {
        auto* bundle = [NSBundle bundleWithPath:path.toNSString()];
        if ([bundle.bundleIdentifier isEqualToString:bundleId] &&
            [NSFileManager.defaultManager isExecutableFileAtPath:bundle.executablePath])
            return path;
    }
    return {};
}
SourceApp sourceOf(NSRunningApplication* app) {
    if (!app || app.activationPolicy == NSApplicationActivationPolicyProhibited ||
        !app.localizedName.length)
        return {};
    return {QString::fromNSString(app.localizedName),
            app.bundleIdentifier ? QString::fromNSString(app.bundleIdentifier) : QString()};
}
} // namespace

QList<Installation> discoverTools() {
    @autoreleasepool {
        QList<Installation> result;
        const auto codex = findBundle(@"com.openai.codex", {u"ChatGPT"_s, u"Codex"_s});
        QString cli;
        QStringList paths;
        if (!codex.isEmpty())
            paths << codex + u"/Contents/Resources/codex-cli/bin/codex"_s
                  << codex + u"/Contents/Resources/codex"_s;
        paths << QDir::home().filePath(u".local/bin/codex"_s) << u"/opt/homebrew/bin/codex"_s
              << u"/usr/local/bin/codex"_s;
        for (const auto& path : paths) {
            const QFileInfo file(path);
            if (file.isFile() && file.isExecutable()) {
                cli = path;
                break;
            }
        }
        if (!codex.isEmpty())
            result.append({Tool::Codex, codex, cli});
        const auto antigravity = findBundle(@"com.google.antigravity", {u"Antigravity"_s});
        if (!antigravity.isEmpty())
            result.append({Tool::Antigravity, antigravity, {}});
        return result;
    }
}

bool prepareDesktop(Tool tool, const QString& app) {
    @autoreleasepool {
        const bool codex = tool == Tool::Codex;
        NSString* bundleId = codex ? @"com.openai.codex" : @"com.google.antigravity";
        if (![[NSBundle bundleWithPath:app.toNSString()].bundleIdentifier isEqualToString:bundleId])
            return false;
        const auto ready = [&] {
            @autoreleasepool {
                for (NSRunningApplication* process in
                     [NSRunningApplication runningApplicationsWithBundleIdentifier:bundleId]) {
                    if (process.bundleURL.isFileURL && !process.terminated &&
                        QFileInfo(QString::fromNSString(process.bundleURL.path))
                                .canonicalFilePath() == QFileInfo(app).canonicalFilePath())
                        return true;
                }
                return false;
            }
        };
        if (ready())
            return true;
        const auto path = QDir::home().filePath(codex ? u"Applications/Codex VPN.app"_s
                                                      : u"Applications/Antigravity VPN.app"_s);
        NSString* expected = codex ? @"local.sch.codexclash" : @"local.sch.antigravityclash";
        const bool found =
            [[NSBundle bundleWithPath:path.toNSString()].bundleIdentifier isEqualToString:expected];
        const auto args = launchArguments(tool, app, found ? path : QString{});
        if (args.isEmpty())
            return true;
        // Never start an unproxied second instance if an installed launcher fails.
        if (QProcess::execute(u"/usr/bin/open"_s, args) != 0)
            return false;
        QDeadlineTimer timer(16000);
        while (!timer.hasExpired()) {
            if (ready())
                return true;
            QThread::msleep(90);
        }
        return false;
    }
}

SourceSnapshot snapshotApplications() {
    @autoreleasepool {
        SourceSnapshot result;
        auto* active = NSWorkspace.sharedWorkspace.frontmostApplication;
        if (active.processIdentifier != NSRunningApplication.currentApplication.processIdentifier)
            result.front = sourceOf(active);
        // CGWindowList and the Qt macOS desktop use top-left origins in points.
        // Keep only window geometry and the owning app. Never request titles.
        NSArray* windows = CFBridgingRelease(CGWindowListCopyWindowInfo(
            kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
            kCGNullWindowID));
        QHash<pid_t, SourceApp> apps;
        for (NSDictionary* row in windows) {
            if ([row[(__bridge NSString*)kCGWindowLayer] intValue] != 0 ||
                [row[(__bridge NSString*)kCGWindowAlpha] doubleValue] < 0.05)
                continue;
            const pid_t pid = [row[(__bridge NSString*)kCGWindowOwnerPID] intValue];
            CGRect bounds{};
            if (pid <= 0 ||
                !CGRectMakeWithDictionaryRepresentation(
                    (__bridge CFDictionaryRef)row[(__bridge NSString*)kCGWindowBounds], &bounds) ||
                bounds.size.width < 12 || bounds.size.height < 12)
                continue;
            if (!apps.contains(pid))
                apps.insert(pid, sourceOf([NSRunningApplication
                                     runningApplicationWithProcessIdentifier:pid]));
            const auto& owner = apps.value(pid);
            if (!owner.name.isEmpty())
                result.windows.append({QRectF::fromCGRect(bounds).toAlignedRect(), owner});
        }
        return result;
    }
}
} // namespace snow_shot::codex
