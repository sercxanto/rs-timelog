import AppKit
import ApplicationServices
import Carbon.HIToolbox
import CoreGraphics
import Foundation

// WindowServer knows whether a runner has a graphical login session, and
// whether this process actually has an onscreen window on that session.
if CommandLine.arguments[1] == "session" {
    if let session = CGSessionCopyCurrentDictionary() as? [String: Any],
       session[kCGSessionLoginDoneKey] as? Bool == true,
       CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) != nil {
        exit(0)
    }
    exit(2)
}

func hasVisibleWindow(_ pid: pid_t) -> Bool {
    guard let windows = CGWindowListCopyWindowInfo(
        [.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID
    ) as? [[String: Any]] else {
        return false
    }
    return windows.contains { window in
        window[kCGWindowOwnerPID as String] as? Int == Int(pid) &&
            window[kCGWindowLayer as String] as? Int == 0 &&
            (window[kCGWindowBounds as String] as? [String: Double]).map {
                ($0["Width"] ?? 0) > 200 && ($0["Height"] ?? 0) > 200
            } == true
    }
}

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data((message + "\n").utf8))
    exit(1)
}

func requireEventually(_ message: String, _ condition: () -> Bool) {
    for _ in 0..<100 {
        if condition() { return }
        // AppKit updates NSRunningApplication state as the main run loop advances.
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.1))
    }
    fail(message)
}

func attribute(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success else {
        return nil
    }
    return value
}

func children(_ element: AXUIElement) -> [AXUIElement] {
    attribute(element, kAXChildrenAttribute) as? [AXUIElement] ?? []
}

func postKey(_ code: Int, _ modifiers: CGEventFlags, to app: NSRunningApplication) {
    guard app.isActive else { fail("rs-timelog is no longer active") }
    for keyDown in [true, false] {
        guard let event = CGEvent(
            keyboardEventSource: nil, virtualKey: CGKeyCode(code), keyDown: keyDown
        ) else {
            fail("Could not create keyboard event")
        }
        event.flags = modifiers
        event.postToPid(app.processIdentifier)
    }
}

let arguments = CommandLine.arguments
if arguments[1] == "menu-access" {
    // The smoke test does not prompt for privacy permissions on CI.
    exit(AXIsProcessTrusted() && CGPreflightPostEventAccess() ? 0 : 2)
}

guard let pid = pid_t(arguments[1]) else { exit(1) }
if arguments.count == 2 {
    exit(hasVisibleWindow(pid) ? 0 : 1)
}

guard let app = NSRunningApplication(processIdentifier: pid) else {
    fail("Could not find running rs-timelog")
}
_ = app.activate(options: [])
requireEventually("rs-timelog did not become active") { app.isActive }

func hideWindow() {
    postKey(kVK_ANSI_W, .maskCommand, to: app)
    requireEventually("Cmd+W did not hide the window while leaving rs-timelog active") {
        !hasVisibleWindow(pid) && app.isActive
    }
}

hideWindow()
let root = AXUIElementCreateApplication(pid)
let (windowTitle, showTitle) = arguments[2] == "de"
    ? ("Fenster", "Fenster zeigen") : ("Window", "Show Window")
guard let menuBarValue = attribute(root, kAXMenuBarAttribute),
      CFGetTypeID(menuBarValue) == AXUIElementGetTypeID() else {
    fail("The active app has no accessible menu bar")
}
let menuBar = unsafeBitCast(menuBarValue, to: AXUIElement.self)
guard let windowMenu = children(menuBar).first(where: {
    attribute($0, kAXTitleAttribute) as? String == windowTitle
}), let show = children(windowMenu).flatMap(children).first(where: {
    attribute($0, kAXTitleAttribute) as? String == showTitle
}), attribute(show, kAXEnabledAttribute) as? Bool == true else {
    fail("Missing enabled \(windowTitle) > \(showTitle) command with the window hidden")
}
guard AXUIElementPerformAction(show, kAXPressAction as CFString) == .success else {
    fail("Could not select \(showTitle)")
}
requireEventually("\(showTitle) did not reopen the window") { hasVisibleWindow(pid) }

hideWindow()
postKey(kVK_ANSI_0, .maskControl, to: app)
requireEventually("Control+0 did not reopen the window") { hasVisibleWindow(pid) }

hideWindow()
postKey(kVK_ANSI_Q, .maskCommand, to: app)
requireEventually("Cmd+Q did not quit with the window hidden") { app.isTerminated }
