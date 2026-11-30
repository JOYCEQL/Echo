import AppKit

// Ask macOS to apply its application-icon treatment instead of sending the
// unmasked source image to NSApplication's runtime Dock icon override.
guard CommandLine.arguments.count == 5 else {
    fatalError("Usage: render-app-icon.swift bundle.app master.png runtime.png settings.png")
}
let bundle = URL(fileURLWithPath: CommandLine.arguments[1]).standardizedFileURL
let image = NSWorkspace.shared.icon(forFile: bundle.path)
image.size = NSSize(width: 512, height: 512)
guard let data = image.tiffRepresentation,
      let bitmap = NSBitmapImageRep(data: data),
      let png = bitmap.representation(using: .png, properties: [:]) else {
    fatalError("macOS could not render the application icon")
}
try png.write(to: URL(fileURLWithPath: CommandLine.arguments[2]))

guard let source = bitmap.cgImage else { fatalError("Missing icon pixels") }
for (side, output) in [(256, CommandLine.arguments[3]), (128, CommandLine.arguments[4])] {
    guard let context = CGContext(data: nil, width: side, height: side, bitsPerComponent: 8,
                                  bytesPerRow: side * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
        fatalError("Cannot create an RGBA8 icon surface")
    }
    context.interpolationQuality = .high
    context.draw(source, in: CGRect(x: 0, y: 0, width: side, height: side))
    guard let icon = context.makeImage(),
          let png = NSBitmapImageRep(cgImage: icon).representation(using: .png, properties: [:]) else {
        fatalError("Cannot encode icon")
    }
    try png.write(to: URL(fileURLWithPath: output))
}
