// Run with Swift on macOS from the project root.
import AppKit
let size = NSSize(width:1024,height:1024)
let image = NSImage(size:size)
image.lockFocus()
NSColor(srgbRed:0.05,green:0.18,blue:0.21,alpha:1).setFill()
NSBezierPath(roundedRect:NSRect(x:48,y:48,width:928,height:928),xRadius:212,yRadius:212).fill()
let ring = NSBezierPath()
ring.appendArc(withCenter:NSPoint(x:512,y:512), radius:306,startAngle:90,endAngle:378)
ring.lineCapStyle = .round
ring.lineWidth = 72
NSColor(srgbRed:0.36,green:0.89,blue:0.74,alpha:1).setStroke()
ring.stroke()
NSColor.white.setFill()
for x in [410,544] {
 NSBezierPath(roundedRect:NSRect(x:x,y:380,width:70,height:264),xRadius:29,yRadius:29).fill()
}
NSColor(srgbRed:1,green:0.73,blue:0.29,alpha:1).setFill()
NSBezierPath(ovalIn:NSRect(x:675,y:702,width:83,height:83)).fill()
image.unlockFocus()
let rep = NSBitmapImageRep(data:image.tiffRepresentation!)!
try rep.representation(using:.png,properties:[:])!.write(to:URL(fileURLWithPath:"assets/StillTime.png"))
