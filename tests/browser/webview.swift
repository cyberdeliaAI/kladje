// A WKWebView without a visible window, for the browser tests (see page.mjs).
// Reads one JSON command per line and answers each with one JSON line.
// Keys and clicks arrive as native events, so the page sees them as trusted.
import AppKit
import WebKit

let size = NSSize(width: 1100, height: 760)

final class TestView: WKWebView {
  var menus: [[String]] = []

  // Record the menu that WebKit would show here, and keep it off the screen.
  override func willOpenMenu(_ menu: NSMenu, with event: NSEvent) {
    menus.append(menu.items.filter { !$0.isSeparatorItem }.map { $0.identifier?.rawValue ?? $0.title })
    menu.removeAllItems()
    menu.cancelTrackingWithoutAnimation()
  }
}

// The page only takes focus in a key window. Claiming to be one leaves the focus
// of the person who runs the tests alone.
final class TestWindow: NSWindow {
  override var isKeyWindow: Bool { true }
  override var isMainWindow: Bool { true }
  override func constrainFrameRect(_ frame: NSRect, to screen: NSScreen?) -> NSRect { frame }
}

final class Driver: NSObject, WKNavigationDelegate {
  let window = TestWindow(contentRect: NSRect(origin: NSPoint(x: -4000, y: -4000), size: size),
    styleMask: [.borderless], backing: .buffered, defer: false)
  let view: TestView
  var loading = false

  override init() {
    let configuration = WKWebViewConfiguration()
    configuration.websiteDataStore = .nonPersistent()
    view = TestView(frame: NSRect(origin: .zero, size: size), configuration: configuration)
    super.init()
    // WebKit stops animation frames in a window that nobody can see, and the
    // editor measures itself in those. Only this private setting prevents it.
    guard view.responds(to: Selector(("_setWindowOcclusionDetectionEnabled:"))) else {
      fatalError("This version of WebKit has no setting to keep a hidden page running.")
    }
    view.setValue(false, forKey: "windowOcclusionDetectionEnabled")
    view.navigationDelegate = self
    window.alphaValue = 0
    window.contentView = view
    window.orderFrontRegardless()
    window.makeFirstResponder(view)
  }

  func answer(_ value: [String: Any]) {
    let data = try! JSONSerialization.data(withJSONObject: value)
    FileHandle.standardOutput.write(data + Data("\n".utf8))
  }

  func finishLoading(_ value: [String: Any]) {
    guard loading else { return }
    loading = false
    answer(value)
  }

  func webView(_ view: WKWebView, didFinish navigation: WKNavigation!) { finishLoading([:]) }
  func webView(_ view: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
    finishLoading(["error": error.localizedDescription])
  }
  func webView(_ view: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
    finishLoading(["error": error.localizedDescription])
  }
  func webViewWebContentProcessDidTerminate(_ view: WKWebView) {
    fatalError("The web content process stopped.")
  }

  func press(_ characters: String, code: UInt16, modifiers: NSEvent.ModifierFlags) {
    for type in [NSEvent.EventType.keyDown, .keyUp] {
      let event = NSEvent.keyEvent(with: type, location: .zero, modifierFlags: modifiers,
        timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil,
        characters: characters, charactersIgnoringModifiers: characters, isARepeat: false, keyCode: code)!
      window.sendEvent(event)
    }
  }

  func rightClick(x: Double, y: Double) {
    for type in [NSEvent.EventType.rightMouseDown, .rightMouseUp] {
      let event = NSEvent.mouseEvent(with: type, location: NSPoint(x: x, y: size.height - y), modifierFlags: [],
        timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil,
        eventNumber: 0, clickCount: 1, pressure: 1)!
      window.sendEvent(event)
    }
  }

  func run(_ command: [String: Any]) {
    switch command["do"] as? String {
    case "load":
      loading = true
      view.load(URLRequest(url: URL(string: command["url"] as! String)!))
    case "evaluate":
      view.callAsyncJavaScript(command["script"] as! String, arguments: ["args": command["args"]!], in: nil, in: .page) {
        switch $0 {
        case .success(let value): self.answer(["value": value])
        case .failure(let error):
          let message = (error as NSError).userInfo["WKJavaScriptExceptionMessage"] as? String
          self.answer(["error": message ?? error.localizedDescription])
        }
      }
    case "press":
      press(command["characters"] as! String, code: UInt16(command["code"] as! Int),
        modifiers: command["shift"] as? Bool == true ? .shift : [])
      answer([:])
    case "rightClick":
      rightClick(x: command["x"] as! Double, y: command["y"] as! Double)
      answer([:])
    case "takeMenus":
      answer(["value": view.menus])
      view.menus = []
    default:
      answer(["error": "Unknown command"])
    }
  }
}

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let driver = Driver()
Thread.detachNewThread {
  while let line = readLine() {
    let command = try! JSONSerialization.jsonObject(with: Data(line.utf8)) as! [String: Any]
    DispatchQueue.main.async { driver.run(command) }
  }
  exit(0) // The tests are done, or their process is gone.
}
app.run()
