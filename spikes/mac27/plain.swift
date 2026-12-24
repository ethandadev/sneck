// The smallest program with a web page: one window, one plain WKWebView, nothing else.
import AppKit
import WebKit

@main
enum Plain {
    @MainActor static var kept: [AnyObject] = []

    @MainActor static func main() {
        let asked = UserDefaults.standard
        let page = URL(fileURLWithPath: asked.string(forKey: "page") ?? "page.html")
        let app = NSApplication.shared
        app.setActivationPolicy(.regular)
        let place = NSRect(x: 96, y: 128, width: 832, height: 512)
        let window = NSWindow(
            contentRect: place, styleMask: [.titled], backing: .buffered, defer: false)
        window.title = "A plain web view"
        let web = WKWebView(frame: NSRect(x: 0, y: 0, width: 832, height: 512))
        window.contentView = web
        web.loadFileURL(page, allowingReadAccessTo: page.deletingLastPathComponent())
        window.makeKeyAndOrderFront(nil)
        app.activate(ignoringOtherApps: true)
        kept = [window, web]
        app.run()
    }
}
