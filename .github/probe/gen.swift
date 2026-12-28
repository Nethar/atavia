import AppKit
let w = 4032, h = 3024
let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
c.setFillColor(CGColor(red: 1, green: 0, blue: 1, alpha: 1)); c.fill(CGRect(x: 0, y: 0, width: w, height: h))
for _ in 0..<4000 { c.setFillColor(CGColor(red: 1, green: .random(in: 0...0.2), blue: .random(in: 0.8...1), alpha: 1)); c.fill(CGRect(x: .random(in: 0..<4000), y: .random(in: 0..<3000), width: 40, height: 40)) }
let d = CGImageDestinationCreateWithURL(URL(fileURLWithPath: CommandLine.arguments[1]) as CFURL, "public.jpeg" as CFString, 1, nil)!
CGImageDestinationAddImage(d, c.makeImage()!, [kCGImageDestinationLossyCompressionQuality: 0.95] as CFDictionary); CGImageDestinationFinalize(d)
