// Measure process launch to the first on-screen window for this PID.
import Foundation
import CoreGraphics
let p = Process()
p.executableURL = URL(fileURLWithPath:CommandLine.arguments[1])
let home=FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
try FileManager.default.createDirectory(at:home,withIntermediateDirectories:true)
defer {try? FileManager.default.removeItem(at:home)}
p.environment=ProcessInfo.processInfo.environment.merging(["HOME":home.path]){_,new in new}
let start=ProcessInfo.processInfo.systemUptime
try p.run()
defer { if p.isRunning { p.terminate(); p.waitUntilExit() } }
while p.isRunning && ProcessInfo.processInfo.systemUptime-start<10 {
 let windows=CGWindowListCopyWindowInfo(.optionOnScreenOnly,0) as? [[String:Any]] ?? []
 if windows.contains(where:{($0["kCGWindowOwnerPID"] as? Int32)==p.processIdentifier && ($0["kCGWindowLayer"] as? Int)==0}) {
 print(ProcessInfo.processInfo.systemUptime-start)
 break
 }
 usleep(5000)
}
