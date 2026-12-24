// Opens one page in one window, takes pictures of it in three ways, and writes
// down what WebKit, the page and the window say about themselves. It has nothing
// of Sneck, Tauri or Rust in it.
//
// Every argument has the form -key value. That is how AppKit reads settings from
// the command line, so the settings of WebKit can be given in the same way.
import AppKit
import ObjectiveC
import WebKit

typealias Answer = @convention(c) (AnyObject, Selector) -> Unmanaged<AnyObject>
typealias Question = @convention(c) (AnyObject, Selector, AnyObject) -> Bool
typealias Setting = @convention(c) (AnyObject, Selector, Bool, AnyObject) -> Void
typealias Switch = @convention(c) (AnyObject, Selector, Bool) -> Void

final class Bare: NSWindow {
    override var canBecomeKey: Bool { true }
}

@MainActor
final class Probe: NSObject {
    static let drawing = "UseGPUProcessForDOMRenderingEnabled"

    let name: String
    let folder: URL
    let window: NSWindow
    let web: WKWebView
    let times: [Double]
    var seen: [String: Any] = [:]

    init(asked: UserDefaults) {
        name = asked.string(forKey: "name") ?? "page"
        folder = URL(fileURLWithPath: asked.string(forKey: "out") ?? NSTemporaryDirectory())
        let wanted = (asked.string(forKey: "times") ?? "5").split(separator: "_")
        times = wanted.compactMap { Double($0) }

        if asked.bool(forKey: "register") {
            // The same setting as on the command line, but set by the program itself.
            asked.register(defaults: ["WebKit2GPUProcessForDOMRendering": true])
        }
        let configuration = WKWebViewConfiguration()
        let preferences = configuration.preferences
        if asked.bool(forKey: "look") {
            // What the test app sets, to let a page use the material of the system.
            let selector = NSSelectorFromString("_setUseSystemAppearance:")
            if preferences.responds(to: selector), let code = preferences.method(for: selector) {
                unsafeBitCast(code, to: Switch.self)(preferences, selector, true)
            }
        }
        if asked.bool(forKey: "clear") {
            // What wry sets for a clear page.
            configuration.setValue(false, forKey: "drawsBackground")
        }
        if asked.bool(forKey: "feature"), let found = Probe.feature(Probe.drawing) {
            // The setting that the number of cores decides, set on the page alone.
            let selector = NSSelectorFromString("_setEnabled:forFeature:")
            if preferences.responds(to: selector), let code = preferences.method(for: selector) {
                unsafeBitCast(code, to: Setting.self)(preferences, selector, true, found)
            }
        }

        let place = NSRect(x: 96, y: 128, width: 832, height: 512)
        let bare = asked.bool(forKey: "bare")
        if bare {
            window = Bare(
                contentRect: place, styleMask: .borderless, backing: .buffered, defer: false)
        } else {
            window = NSWindow(
                contentRect: place, styleMask: [.titled], backing: .buffered, defer: false)
        }
        web = WKWebView(
            frame: NSRect(x: 0, y: 0, width: 832, height: 512), configuration: configuration)
        super.init()

        window.title = name
        window.isReleasedWhenClosed = false
        if bare { window.level = .modalPanel }
        if asked.bool(forKey: "clear") {
            window.isOpaque = false
            window.backgroundColor = .clear
        }
        window.contentView = web
        let page = URL(fileURLWithPath: asked.string(forKey: "page") ?? "page.html")
        web.loadFileURL(page, allowingReadAccessTo: page.deletingLastPathComponent())
        window.makeKeyAndOrderFront(nil)
        for time in times {
            Timer.scheduledTimer(
                timeInterval: time, target: self, selector: #selector(look(_:)),
                userInfo: time, repeats: false)
        }
        Timer.scheduledTimer(
            timeInterval: (times.max() ?? 5) + 4, target: self, selector: #selector(end(_:)),
            userInfo: nil, repeats: false)
    }

    static func feature(_ key: String) -> NSObject? {
        let selector = NSSelectorFromString("_features")
        guard let method = class_getClassMethod(WKPreferences.self, selector) else { return nil }
        let call = unsafeBitCast(method_getImplementation(method), to: Answer.self)
        let answer = call(WKPreferences.self as AnyObject, selector).takeUnretainedValue()
        guard let list = answer as? [NSObject] else { return nil }
        return list.first { ($0.value(forKey: "key") as? String) == key }
    }

    func isOn(_ key: String) -> Any {
        let preferences = web.configuration.preferences
        let selector = NSSelectorFromString("_isEnabledForFeature:")
        guard let found = Probe.feature(key), preferences.responds(to: selector),
            let code = preferences.method(for: selector)
        else { return "unknown" }
        return unsafeBitCast(code, to: Question.self)(preferences, selector, found)
    }

    func number(_ key: String) -> Any {
        guard web.responds(to: NSSelectorFromString(key)) else { return "unknown" }
        return web.value(forKey: key) ?? "none"
    }

    func cores() -> Int {
        var count: Int32 = 0
        var size = MemoryLayout<Int32>.size
        sysctlbyname("hw.physicalcpu_max", &count, &size, nil, 0)
        return Int(count)
    }

    func capture(_ arguments: [String], _ file: String) {
        let program = Process()
        program.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
        program.arguments = ["-x"] + arguments + [folder.appendingPathComponent(file).path]
        do {
            try program.run()
            program.waitUntilExit()
        } catch {
            print("\(file): \(error)")
        }
    }

    @objc func look(_ timer: Timer) {
        let time = timer.userInfo as? Double ?? 0
        let label = times.count == 1 ? name : "\(name)-at-\(Int(time))"
        // First the picture, because the page may never answer.
        let frame = window.frame
        let top = (NSScreen.screens.first?.frame.height ?? 0) - frame.maxY
        capture(
            ["-R", "\(Int(frame.minX)),\(Int(top)),\(Int(frame.width)),\(Int(frame.height))"],
            "\(label)-place.png")
        capture(["-o", "-l", "\(window.windowNumber)"], "\(label)-window.png")
        var facts: [String: Any] = [
            "cores that the program sees": cores(),
            "setting to draw in the graphics process": isOn(Probe.drawing),
            "page process": number("_webProcessIdentifier"),
            "graphics process": number("_gpuProcessIdentifier"),
            "window is visible": window.isVisible,
            "window is not covered": window.occlusionState.contains(.visible),
            "window has the keyboard": window.isKeyWindow,
            "app is active": NSApplication.shared.isActive,
            "loading": web.isLoading,
        ]
        facts["page"] = "no answer"
        seen[label] = facts
        web.evaluateJavaScript("JSON.stringify(facts())") { answer, problem in
            let text = answer as? String
            var facts = self.seen[label] as? [String: Any] ?? [:]
            if let data = text?.data(using: .utf8),
                let value = try? JSONSerialization.jsonObject(with: data)
            {
                facts["page"] = value
            } else {
                facts["page"] = "error: \(problem?.localizedDescription ?? "none")"
            }
            self.seen[label] = facts
        }
        // Drawn by WebKit into a picture of its own, without the screen.
        web.takeSnapshot(with: nil) { image, problem in
            guard let data = image?.tiffRepresentation,
                let picture = NSBitmapImageRep(data: data)?.representation(
                    using: .png, properties: [:])
            else {
                print("\(label): no snapshot: \(problem?.localizedDescription ?? "none")")
                return
            }
            let file = self.folder.appendingPathComponent("\(label)-snapshot.png")
            try? picture.write(to: file)
        }
    }

    @objc func end(_ timer: Timer) {
        let options: JSONSerialization.WritingOptions = [.prettyPrinted, .sortedKeys]
        if let data = try? JSONSerialization.data(withJSONObject: seen, options: options) {
            print(String(data: data, encoding: .utf8) ?? "")
        }
        fflush(stdout)
        exit(0)
    }
}

@main
enum Program {
    @MainActor static var kept: Probe?

    @MainActor static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.regular)
        kept = Probe(asked: .standard)
        app.activate(ignoringOtherApps: true)
        app.run()
    }
}
