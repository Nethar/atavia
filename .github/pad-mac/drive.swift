import Cocoa
// drive list | press <text> | zoom <kroky> <delta> | drag <dx> <dy>
let app = NSWorkspace.shared.runningApplications.first { ($0.bundleIdentifier ?? "") == "cz.nethar.atavia" }!
let ax = AXUIElementCreateApplication(app.processIdentifier)
func attr(_ e: AXUIElement, _ a: String) -> AnyObject? { var v: AnyObject?; AXUIElementCopyAttributeValue(e, a as CFString, &v); return v }
func walk(_ e: AXUIElement, _ d: Int, _ f: (AXUIElement, String, String) -> Bool) -> Bool {
  let role = attr(e, "AXRole") as? String ?? ""
  let text = ["AXTitle", "AXDescription", "AXValue"].compactMap { attr(e, $0) as? String }.filter { !$0.isEmpty }.joined(separator: "|")
  if f(e, role, text) { return true }
  if d > 40 { return false }
  for c in (attr(e, "AXChildren") as? [AXUIElement]) ?? [] { if walk(c, d + 1, f) { return true } }
  return false
}
func frame(_ e: AXUIElement) -> CGRect {
  var p = CGPoint.zero, s = CGSize.zero
  if let v = attr(e, "AXPosition") { AXValueGetValue(v as! AXValue, .cgPoint, &p) }
  if let v = attr(e, "AXSize") { AXValueGetValue(v as! AXValue, .cgSize, &s) }
  return CGRect(origin: p, size: s)
}
let args = CommandLine.arguments
let win = ((attr(ax, "AXWindows") as? [AXUIElement]) ?? []).first
let wf = win.map(frame) ?? .zero
// střed plochy stromu: vpravo od seznamu osob
let c = CGPoint(x: wf.minX + wf.width * 0.6, y: wf.minY + wf.height * 0.55)
func mouse(_ t: CGEventType, _ p: CGPoint) { CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: .left)!.post(tap: .cghidEventTap); usleep(16000) }
switch args[1] {
case "list":
  print("okno", wf)
  _ = walk(ax, 0) { e, r, t in if r == "AXButton" || r == "AXStaticText" { print(r, t.prefix(70), frame(e)) }; return false }
case "press":
  let ok = walk(win ?? ax, 0) { e, r, t in
    if r == "AXButton", t.contains(args[2]) { let f = frame(e); let p = CGPoint(x: f.midX, y: f.midY); mouse(.mouseMoved, p); mouse(.leftMouseDown, p); mouse(.leftMouseUp, p); return true }
    return false }
  print("press", args[2], ok)
case "zoom":
  mouse(.mouseMoved, c)
  for _ in 0..<Int(args[2])! {
    let e = CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: Int32(args[3])!, wheel2: 0, wheel3: 0)!
    e.location = c; e.flags = .maskCommand; e.post(tap: .cghidEventTap); usleep(25000)
  }
case "drag":
  let dx = Double(args[2])!, dy = Double(args[3])!
  let a = CGPoint(x: c.x - dx / 2, y: c.y - dy / 2)
  mouse(.mouseMoved, a); mouse(.leftMouseDown, a)
  for i in 1...30 { mouse(.leftMouseDragged, CGPoint(x: a.x + dx * Double(i) / 30, y: a.y + dy * Double(i) / 30)) }
  mouse(.leftMouseUp, CGPoint(x: a.x + dx, y: a.y + dy))
default: break
}
