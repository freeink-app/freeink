// Holds the keyboard in a small window on a screen with 60 Hz, so that macOS opens the programs that
// follow there: elsewhere, start, memory and pictures a second are not the same. Prints when it is ready.
import AppKit
let app = NSApplication.shared
app.setActivationPolicy(.regular)
guard let screen = NSScreen.screens.first(where: { $0.maximumFramesPerSecond <= 60 }) else { exit(1) }
let place = NSRect(x: screen.frame.minX + 40, y: screen.frame.minY + 40, width: 200, height: 80)
let window = NSWindow(contentRect: place, styleMask: [.titled], backing: .buffered, defer: false)
window.title = "FreeInk bench"
window.makeKeyAndOrderFront(nil)
app.activate(ignoringOtherApps: true)
DispatchQueue.main.asyncAfter(deadline: .now() + 1) {
  if NSScreen.main != screen { exit(1) }
  print("ready")
  fflush(stdout)
}
app.run()
