// SPDX-License-Identifier: GPL-3.0-or-later
#include "antigravity.h"
#include <QDeadlineTimer>
#include <QFileInfo>
#include <QProcess>
#include <QThread>
#include <QUuid>
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>

namespace snow_shot::codex::antigravity {
namespace {
using namespace Qt::StringLiterals;
constexpr int maxWait = 2600;
NSString* const bundleID = @"com.google.antigravity";

bool waitUntil(const std::function<bool()>& ready, int ms = maxWait) {
    QDeadlineTimer timer(ms);
    do {
        @autoreleasepool {
            if (ready())
                return true;
        }
        QThread::msleep(70);
    } while (!timer.hasExpired());
    return false;
}
NSRunningApplication* running() {
    return [NSRunningApplication runningApplicationsWithBundleIdentifier:bundleID].firstObject;
}
// Address one application by its bundle ID and path, and use its own AX menu.
// No global keystrokes, window coordinates, web debugging port or server secrets.
AXUIElementRef element(id obj) {
    return (__bridge AXUIElementRef)obj;
}
id attr(id obj, NSString* key) {
    if (!obj)
        return nil;
    CFTypeRef out = nullptr;
    const auto err = AXUIElementCopyAttributeValue(element(obj), (__bridge CFStringRef)key, &out);
    return err == kAXErrorSuccess ? CFBridgingRelease(out) : nil;
}
NSString* str(id obj, NSString* attribute) {
    id value = attr(obj, attribute);
    return [value isKindOfClass:NSString.class] ? value : @"";
}
bool is(id obj, NSString* role) {
    return [str(obj, @"AXRole") isEqualToString:role];
}
NSString* label(id obj) {
    auto* text = str(obj, @"AXDescription");
    return text.length ? text : str(obj, @"AXTitle");
}
bool press(id obj) {
    return obj && AXUIElementPerformAction(element(obj), kAXPressAction) == kAXErrorSuccess;
}
NSArray* children(id obj) {
    id result = attr(obj, @"AXChildren");
    return [result isKindOfClass:NSArray.class] ? result : @[];
}
using Match = std::function<bool(id)>;
id findIn(id obj, const Match& match, int depth, int& budget) {
    if (!obj || depth > 60 || --budget < 0)
        return nil;
    if (match(obj))
        return obj;
    for (id child in children(obj)) {
        if (id result = findIn(child, match, depth + 1, budget))
            return result;
        if (budget <= 0)
            break;
    }
    return nil;
}
id find(id obj, const Match& match) {
    int budget = 5000;
    return findIn(obj, match, 0, budget);
}
QString pathOf(id obj) {
    id value = attr(obj, @"AXURL");
    if (![value isKindOfClass:NSURL.class])
        return {};
    NSURL* url = value;
    if (!([url.scheme isEqualToString:@"http"] || [url.scheme isEqualToString:@"https"]) ||
        !([url.host isEqualToString:@"localhost"] || [url.host isEqualToString:@"127.0.0.1"] ||
          [url.host isEqualToString:@"::1"]))
        return {};
    return QString::fromNSString(url.path ? url.path : @"");
}
id appElement(NSRunningApplication* app) {
    id target = CFBridgingRelease(AXUIElementCreateApplication(app.processIdentifier));
    if (target) {
        AXUIElementSetMessagingTimeout(element(target), 0.65F);
        AXUIElementSetAttributeValue(element(target), CFSTR("AXManualAccessibility"),
                                     kCFBooleanTrue);
    }
    return target;
}
id mainDocument(id app) {
    NSArray* windows = attr(app, @"AXWindows");
    if (windows.count != 1)
        return nil;
    return find(windows.firstObject,
                [](id node) { return is(node, @"AXWebArea") && !pathOf(node).isEmpty(); });
}
QString route(const QString& id) {
    return id.isEmpty() ? u"/"_s : u"/c/"_s + id;
}
bool inConversation(const QString& path) {
    return path.startsWith(u"/c/") && path.size() == 39 && !QUuid(path.mid(3)).isNull();
}
id prompt(id doc) {
    return find(doc, [](id node) {
        return is(node, @"AXTextArea") && [label(node) isEqualToString:@"Message input"];
    });
}
id projectButton(id doc) {
    return find(doc, [](id node) {
        return is(node, @"AXPopUpButton") && [label(node) hasPrefix:@"Select project, current: "];
    });
}
id sendButton(id scope) {
    return find(scope, [](id node) {
        return is(node, @"AXButton") && [label(node) isEqualToString:@"Send message"];
    });
}
id composerOf(id edit) {
    id obj = edit;
    for (int i = 0; obj && i < 8; ++i) {
        obj = attr(obj, @"AXParent");
        for (id child in children(obj)) {
            if (is(child, @"AXPopUpButton") && [label(child) isEqualToString:@"Add Context"])
                return obj;
        }
    }
    return nil;
}
int imageCount(id scope) {
    int count = 0;
    find(scope, [&](id node) {
        if (is(node, @"AXImage") && [label(node) isEqualToString:@"Image attachment"])
            ++count;
        return false;
    });
    return count;
}
QString valueOf(id edit) {
    return QString::fromNSString(str(edit, @"AXValue")).replace(u"\r\n"_s, u"\n"_s).trimmed();
}
bool matchesText(id edit, const QString& text) {
    if (valueOf(edit) == text)
        return true;
    // Electron may expose only a newline as AXValue for multiline drafts.
    // Check the text leaves of this input and no other part of the window.
    QStringList leaves;
    find(edit, [&](id node) {
        if (is(node, @"AXStaticText"))
            leaves.append(valueOf(node));
        return false;
    });
    const auto lines = [](const QString& content) {
        QStringList result;
        for (const auto& fragment : content.split(u'\n'))
            if (!fragment.trimmed().isEmpty())
                result.append(fragment.trimmed());
        return result;
    };
    return !leaves.isEmpty() && lines(leaves.join(u'\n')) == lines(text);
}
bool readyForInput(id edit) {
    id scope = composerOf(edit);
    if (!scope || !valueOf(edit).isEmpty() || imageCount(scope) != 0 || sendButton(scope))
        return false;
    return !find(scope, [](id node) {
        if (!is(node, @"AXButton"))
            return false;
        NSString* name = label(node);
        return [name hasPrefix:@"Remove "] || [name hasPrefix:@"Stop"] ||
               [name hasPrefix:@"Cancel generation"];
    });
}
bool navigate(id doc, const QString& thread) {
    const auto where = route(thread);
    if (pathOf(doc) == where)
        return true;
    id link = find(doc, [&](id node) { return is(node, @"AXLink") && pathOf(node) == where; });
    return press(link) && waitUntil([&] { return pathOf(doc) == where && prompt(doc); }, 4500);
}
bool selectedProject(id doc, const Project& project) {
    const auto current = u"Select project, current: "_s + projectLabel(project);
    return [label(projectButton(doc)) isEqualToString:current.toNSString()];
}
bool selectProject(id doc, const Project& project) {
    if (selectedProject(doc, project))
        return true;
    id picker = projectButton(doc);
    if (!press(picker))
        return false;
    const auto expected = projectLabel(project) + u" Project Settings"_s;
    id item = nil;
    if (!waitUntil(
            [&] {
                item = find(doc, [&](id node) {
                    return is(node, @"AXMenuItem") &&
                           [label(node) isEqualToString:expected.toNSString()];
                });
                return item != nil;
            },
            1400)) {
        if ([attr(picker, @"AXExpanded") boolValue])
            press(picker);
        return false;
    }
    return press(item) && waitUntil([&] { return selectedProject(doc, project); });
}
id pasteMenu(id app) {
    return find(attr(app, @"AXMenuBar"), [](id node) {
        return is(node, @"AXMenuItem") && [str(node, @"AXMenuItemCmdChar") isEqualToString:@"V"] &&
               [attr(node, @"AXMenuItemCmdModifiers") intValue] == 0;
    });
}

// Antigravity App has no image parameter for prompt links. Stage the PNG via
// its Paste command, preserving every type and item. A concurrent copy always
// wins. Refuse a concealed, promised or oversized clipboard rather than lose it.
class PasteboardGuard {
    NSPasteboard* board = NSPasteboard.generalPasteboard;
    NSMutableArray<NSPasteboardItem*>* previous = [NSMutableArray array];
    NSInteger generation = board.changeCount;
    bool changed = false;

  public:
    bool save() {
        NSUInteger total = 0;
        for (NSPasteboardItem* item in board.pasteboardItems) {
            auto* copy = [[NSPasteboardItem alloc] init];
            for (NSPasteboardType type in item.types) {
                if ([type containsString:@"Concealed"] ||
                    [type localizedCaseInsensitiveContainsString:@"promised"])
                    return false;
                NSData* data = [item dataForType:type];
                total += data.length;
                if (!data || total > 64 * 1024 * 1024 || ![copy setData:data forType:type])
                    return false;
            }
            [previous addObject:copy];
        }
        return unchanged();
    }
    bool unchanged() const {
        return generation == board.changeCount;
    }
    bool paste(id menu, NSString* text, const QByteArray& png) {
        auto* item = [[NSPasteboardItem alloc] init];
        [item setData:[NSData data] forType:@"org.nspasteboard.TransientType"];
        if (text) {
            if (![item setString:text forType:NSPasteboardTypeString])
                return false;
        } else {
            if (![item setData:png.toNSData() forType:NSPasteboardTypePNG])
                return false;
        }
        if (!unchanged())
            return false;
        generation = [board clearContents];
        changed = true;
        if (![board writeObjects:@[ item ]])
            return false;
        generation = board.changeCount;
        return press(menu);
    }
    ~PasteboardGuard() {
        if (changed && unchanged()) {
            [board clearContents];
            if (previous.count)
                [board writeObjects:previous];
        }
    }
};
} // namespace

Client::Delivery send(const QString& app, const QString& root, const Submission& job,
                      Dispatch& dispatch) {
    @autoreleasepool {
        if (const auto status = validate(root, job); status != Error::None)
            return {{}, status};
        if (!AXIsProcessTrusted())
            return {{}, Error::Accessibility};
        if (dispatch.cancelled())
            return {{}, Error::Cancelled};
        if (!prepareDesktop(Tool::Antigravity, app))
            return {{}, Error::DesktopUnavailable};
        NSRunningApplication* process = running();
        if (!process ||
            QFileInfo(QString::fromNSString(process.bundleURL.path)).canonicalFilePath() !=
                QFileInfo(app).canonicalFilePath())
            return {{}, Error::DesktopUnavailable};
        id target = appElement(process);
        NSArray* windows = attr(target, @"AXWindows");
        if (target && windows && windows.count == 0)
            QProcess::execute(u"/usr/bin/open"_s, {u"-g"_s, app});
        id doc = nil;
        if (!target || !waitUntil(
                           [&] {
                               doc = mainDocument(target);
                               return doc && prompt(doc);
                           },
                           10000))
            return {{}, Error::DesktopUnavailable};
        if (!readyForInput(prompt(doc)))
            return {{}, Error::DraftPresent};
        if (dispatch.cancelled())
            return {{}, Error::Cancelled};
        const auto& thread = job.conversation.id;
        if (!navigate(doc, thread))
            return {{}, thread.isEmpty() ? Error::DesktopUnavailable : Error::ConversationChanged};
        if (thread.isEmpty() && !selectProject(doc, job.project))
            return {{}, Error::ProjectUnavailable};
        id edit = prompt(doc);
        if (!edit || !readyForInput(edit))
            return {{}, Error::DraftPresent};
        const auto onTarget = [&] {
            return !process.terminated && pathOf(doc) == route(thread) &&
                   (thread.isEmpty() ? selectedProject(doc, job.project) : true) &&
                   [attr(edit, @"AXFocused") boolValue] && [edit isEqual:prompt(doc)];
        };
        AXUIElementSetAttributeValue(element(edit), kAXFocusedAttribute, kCFBooleanTrue);
        if (!waitUntil([&] { return [attr(edit, @"AXFocused") boolValue]; }, 1100))
            return {{}, Error::DesktopUnavailable};
        if (const auto status = validate(root, job); status != Error::None)
            return {{}, status};
        id menu = pasteMenu(target);
        if (!menu || !onTarget() || !readyForInput(edit))
            return {{}, Error::DesktopUnavailable};
        const auto text = job.prompt.trimmed();
        {
            PasteboardGuard clipboard;
            if (!clipboard.save())
                return {{}, Error::ClipboardUnavailable};
            if (!onTarget() || !readyForInput(edit))
                return {{}, Error::DraftPresent};
            if (!dispatch.beginDelivery())
                return {{}, Error::Cancelled};
            if (!clipboard.paste(menu, text.toNSString(), {}) ||
                !waitUntil([&] { return matchesText(edit, text); }) || !onTarget() ||
                imageCount(composerOf(edit)) != 0)
                return {{}, Error::DraftStaged};
            if (!clipboard.paste(menu, nil, job.png) ||
                !waitUntil([&] { return imageCount(composerOf(edit)) == 1; }, 4500) ||
                !clipboard.unchanged())
                return {{}, Error::DraftStaged};
        }
        if (!onTarget() || !matchesText(edit, text) || imageCount(composerOf(edit)) != 1 ||
            validate(root, job) != Error::None)
            return {{}, Error::DraftStaged};
        id submit = sendButton(composerOf(edit));
        if (!submit || ![attr(submit, @"AXEnabled") boolValue])
            return {{}, Error::DraftStaged};
        // A press timeout does not establish that the request was rejected.
        // Inspect the route and cleared composer. Never press a second time.
        press(submit);
        QString idAfter;
        const bool accepted = waitUntil(
            [&] {
                const auto path = pathOf(doc);
                if (!inConversation(path) || (!thread.isEmpty() && path != route(thread)))
                    return false;
                id next = prompt(doc);
                if (!next || !valueOf(next).isEmpty() || matchesText(next, text) ||
                    imageCount(composerOf(next)) != 0)
                    return false;
                idAfter = path.mid(3);
                return true;
            },
            9000);
        if (!accepted)
            return {{thread, {}, false}, Error::ReceiptUnknown};
        return {{idAfter, {}, true}};
    }
}

bool open(const QString& threadId) {
    @autoreleasepool {
        auto* process = running();
        if (!process)
            return false;
        if (!threadId.isEmpty() && !QUuid(threadId).isNull() && AXIsProcessTrusted()) {
            id doc = mainDocument(appElement(process));
            if (doc && pathOf(doc) != route(threadId) && readyForInput(prompt(doc)))
                navigate(doc, threadId);
        }
        return [process activateWithOptions:NSApplicationActivateAllWindows];
    }
}
} // namespace snow_shot::codex::antigravity
