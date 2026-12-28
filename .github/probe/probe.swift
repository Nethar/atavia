import AppKit
import ImageIO
let out = CommandLine.arguments[1]
setbuf(stdout, nil)
func dims(_ u: URL) -> String {
  let n = (try? Data(contentsOf: u).count) ?? -1
  guard let s = CGImageSourceCreateWithURL(u as CFURL, nil), let p = CGImageSourceCopyPropertiesAtIndex(s, 0, nil) as? [String: Any] else { return "\(n) B, nečitelné" }
  return "\(n) B \(p["PixelWidth"] ?? "?")x\(p["PixelHeight"] ?? "?") \(CGImageSourceGetType(s) ?? "" as CFString)"
}
class V: NSView {
  let q = OperationQueue()
  override func draggingEntered(_ s: NSDraggingInfo) -> NSDragOperation { print("enter", s.draggingPasteboard.name.rawValue); return .copy }
  override func draggingUpdated(_ s: NSDraggingInfo) -> NSDragOperation { .copy }
  override func performDragOperation(_ s: NSDraggingInfo) -> Bool {
    let pb = s.draggingPasteboard
    print("DROP mask", s.draggingSourceOperationMask.rawValue, "types", pb.types ?? [])
    for i in pb.pasteboardItems ?? [] { print("ITEM"); for t in i.types { print("  ", t.rawValue, "=", (i.string(forType: t) ?? "data \(i.data(forType: t)?.count ?? -1)").prefix(300)) } }
    for u in (pb.readObjects(forClasses: [NSURL.self]) as? [URL]) ?? [] { print("URL", u.path, dims(u)) }
    let dir = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent(UUID().uuidString)
    try! FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    for r in (pb.readObjects(forClasses: [NSFilePromiseReceiver.self]) as? [NSFilePromiseReceiver]) ?? [] {
      print("PROMISE types", r.fileTypes, "names", r.fileNames)
      r.receivePromisedFiles(atDestination: dir, options: [:], operationQueue: q) { u, e in print("RECEIVED", u.lastPathComponent, dims(u), e as Any) }
    }
    return true
  }
}
let app = NSApplication.shared; app.setActivationPolicy(.accessory)
let W = NSWindow(contentRect: NSRect(x: 660, y: 100, width: 300, height: 500), styleMask: [.titled], backing: .buffered, defer: false)
let only = CommandLine.arguments.count > 3
let v = V(); W.contentView = v; W.level = .floating
v.registerForDraggedTypes([.fileURL] + NSFilePromiseReceiver.readableDraggedTypes.map { .init($0) })
if !only { W.orderFrontRegardless() }
let H = NSScreen.main!.frame.height
func ev(_ t: CGEventType, _ p: CGPoint) { CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: .left)!.post(tap: .cghidEventTap); usleep(40000) }
func blobs() -> [CGPoint] {
  let t = Process(); t.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture"); t.arguments = ["-x", out + "/find.png"]; try! t.run(); t.waitUntilExit()
  let r = NSBitmapImageRep(data: try! Data(contentsOf: URL(fileURLWithPath: out + "/find.png")))!
  let k = CGFloat(r.pixelsWide) / NSScreen.main!.frame.width; print("screen", r.pixelsWide, r.pixelsHigh, "scale", k)
  var res: [CGPoint] = []
  for y in stride(from: 60, to: 620, by: 12) { for x in stride(from: 5, to: 640, by: 12) {
    guard let c = r.colorAt(x: Int(CGFloat(x)*k), y: Int(CGFloat(y)*k)) else { continue }
    if c.redComponent > 0.75 && c.greenComponent < 0.45 && c.blueComponent > 0.6, !res.contains(where: { abs($0.x - CGFloat(x)) < 130 && abs($0.y - CGFloat(y)) < 100 }) { res.append(CGPoint(x: x + 14, y: y + 14)) }
  } }
  return res
}
DispatchQueue.global().async {
  sleep(2)
  let found = blobs(); print("found", found)
  for p in found.prefix(only ? 1 : 3) {
    print("=== drag from", p)
    ev(.mouseMoved, p); ev(.leftMouseDown, p); usleep(300000)
    let to = only ? CGPoint(x: Double(CommandLine.arguments[2])!, y: Double(CommandLine.arguments[3])!) : CGPoint(x: 800, y: H - 350)
    for i in 1...30 { let f = CGFloat(i) / 30; ev(.leftMouseDragged, CGPoint(x: p.x + (to.x - p.x) * f, y: p.y + (to.y - p.y) * f)) }
    usleep(500000); ev(.leftMouseUp, to); sleep(12)
  }
  exit(0)
}
app.run()
