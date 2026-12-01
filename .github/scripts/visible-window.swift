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

guard let pid = Int(CommandLine.arguments[1]),
      let windows = CGWindowListCopyWindowInfo(
          [.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID
      ) as? [[String: Any]] else {
    exit(1)
}

for window in windows {
    if window[kCGWindowOwnerPID as String] as? Int == pid,
       window[kCGWindowLayer as String] as? Int == 0,
       let bounds = window[kCGWindowBounds as String] as? [String: Double],
       (bounds["Width"] ?? 0) > 200, (bounds["Height"] ?? 0) > 200 {
        exit(0)
    }
}
exit(1)
