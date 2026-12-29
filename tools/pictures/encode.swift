// Makes the film of Draken from the pictures that the film program writes: tools/pictures/film.py starts both.
//
//   encode film.mp4 film.gif < pictures
//
// Each picture comes with a line before it; film.rs says what stands in it, in `Film::line`. The words, the keys and
// the pointer are drawn here, with the letters of the Mac.

import AVFoundation
import AppKit
import ImageIO
import UniformTypeIdentifiers

let wide = 2560, screenHigh = 1200, high = 1440
let band = high - screenHigh
let picturesASecond: Int32 = 30
/// The short film takes every so many pictures, and is so wide.
let shortTakes = 3, shortWide = 880
/// Pictures over which a cut and new words grow in. The first words are there at once: some see that picture alone.
let growsIn = 9.0
let bitsASecond = 5_500_000

func stop(_ words: String) -> Never {
    FileHandle.standardError.write(Data(("encode: " + words + "\n").utf8))
    exit(1)
}

/// The line before a picture; nil at the end of the film.
func line() -> [String]? {
    var bytes: [UInt8] = []
    while true {
        let next = getc(stdin)
        if next == EOF {
            if bytes.isEmpty { return nil }
            stop("the film ends in the middle of a line")
        }
        if next == 10 { break }
        bytes.append(UInt8(next))
    }
    let parts = String(decoding: bytes, as: UTF8.self).components(separatedBy: "\t")
    if parts.count != 8 { stop("a line has \(parts.count) parts and not 8") }
    return parts
}

func words(_ text: String, _ size: CGFloat, _ weight: NSFont.Weight, _ colour: NSColor) -> NSAttributedString {
    NSAttributedString(string: text, attributes: [
        .font: NSFont.systemFont(ofSize: size, weight: weight), .foregroundColor: colour,
    ])
}

let bright = NSColor(white: 0.96, alpha: 1), soft = NSColor(white: 0.66, alpha: 1)
let draken = NSColor(red: 0x4f / 255, green: 0xd8 / 255, blue: 1, alpha: 1)

/// The band on top: the title in the middle, the line below it, and the keys at the right.
func drawBand(_ caption: String, _ keys: String, _ alpha: CGFloat, _ context: CGContext) {
    context.setFillColor(CGColor(red: 0.027, green: 0.035, blue: 0.055, alpha: 1))
    context.fill(CGRect(x: 0, y: screenHigh, width: wide, height: band))
    let parts = caption.components(separatedBy: "|")
    let title = words(parts[0], 90, .bold, draken.withAlphaComponent(alpha))
    let below = words(parts.count > 1 ? parts[1] : "", 56, .medium, bright.withAlphaComponent(alpha))
    title.draw(at: CGPoint(x: (CGFloat(wide) - title.size().width) / 2, y: CGFloat(high) - 22 - title.size().height))
    below.draw(at: CGPoint(x: (CGFloat(wide) - below.size().width) / 2, y: CGFloat(screenHigh) + 30))
    if keys.isEmpty { return }
    let key = words(keys, 64, .semibold, bright)
    let long = key.size()
    let plate = CGRect(x: CGFloat(wide) - 72 - long.width - 64, y: CGFloat(screenHigh + band / 2) - 56, width: long.width + 64, height: 112)
    let path = NSBezierPath(roundedRect: plate, xRadius: 20, yRadius: 20)
    draken.withAlphaComponent(0.13).setFill()
    path.fill()
    draken.withAlphaComponent(0.6).setStroke()
    path.lineWidth = 3
    path.stroke()
    key.draw(at: CGPoint(x: plate.midX - long.width / 2, y: plate.midY - long.height / 2))
}

func drawTitle(_ title: String, _ alpha: CGFloat) {
    let parts = title.components(separatedBy: "|")
    // The name, what it is for, and where it is.
    let lines = parts.enumerated().map { number, part in
        number == 0 ? words(part, 168, .bold, bright.withAlphaComponent(alpha))
            : words(part, 66, .medium, (number == 1 ? bright : draken).withAlphaComponent(alpha))
    }
    var top = CGFloat(high) / 2 + 190
    for one in lines {
        let size = one.size()
        top -= size.height
        one.draw(at: CGPoint(x: (CGFloat(wide) - size.width) / 2, y: top))
        top -= 16
    }
}

/// The part of the screen that is looked at: its middle in points, and how close.
struct Look {
    let x: Double, y: Double, close: Double
    init(_ text: String) {
        let parts = text.split(separator: " ").compactMap { Double($0) }
        if parts.count != 3 { stop("what is looked at has \(parts.count) parts and not 3") }
        (x, y, close) = (parts[0], parts[1], parts[2])
    }
    /// A place of the screen in points, on the picture.
    func on(_ x: Double, _ y: Double) -> CGPoint {
        CGPoint(x: Double(wide) / 2 + (x - self.x) * 2 * close, y: Double(screenHigh) / 2 - (y - self.y) * 2 * close)
    }
}

/// The picture that came, as large as it is looked at. The band on top is drawn after it.
func drawClose(_ look: Look, _ context: CGContext) {
    let screen = context.makeImage()!.cropping(to: CGRect(x: 0, y: band, width: wide, height: screenHigh))!
    let foot = look.on(0, Double(screenHigh) / 2)
    context.interpolationQuality = .high
    context.draw(screen, in: CGRect(x: foot.x, y: foot.y, width: Double(wide) * look.close, height: Double(screenHigh) * look.close))
}

/// The arrow of the mouse with its tip at this place, and a ring while a button is down.
func drawPointer(_ place: String, _ pressed: Bool, _ look: Look) {
    let parts = place.split(separator: " ").compactMap { Double($0) }
    guard parts.count == 2 else { return }
    let tip = look.on(parts[0], parts[1])
    if pressed {
        let ring = NSBezierPath(ovalIn: CGRect(x: tip.x - 34, y: tip.y - 34, width: 68, height: 68))
        draken.withAlphaComponent(0.85).setStroke()
        ring.lineWidth = 6
        ring.stroke()
    }
    let shape: [(CGFloat, CGFloat)] = [(0, 0), (0, -50), (11.5, -39.5), (19, -57), (27.5, -53.5), (20, -36.5), (35.5, -36)]
    let arrow = NSBezierPath()
    arrow.move(to: tip)
    for (x, y) in shape.dropFirst() { arrow.line(to: CGPoint(x: tip.x + x, y: tip.y + y)) }
    arrow.close()
    NSColor.black.setFill()
    arrow.fill()
    NSColor.white.setStroke()
    arrow.lineWidth = 3.5
    arrow.lineJoinStyle = .round
    arrow.stroke()
}

let options = CommandLine.arguments
if options.count != 3 { stop("two files are wanted: the film and the short one") }
let filmPath = URL(fileURLWithPath: options[1]), shortPath = URL(fileURLWithPath: options[2])
try? FileManager.default.removeItem(at: filmPath)

guard let writer = try? AVAssetWriter(outputURL: filmPath, fileType: .mp4) else { stop("no film can be written at \(filmPath.path)") }
writer.shouldOptimizeForNetworkUse = true
let input = AVAssetWriterInput(mediaType: .video, outputSettings: [
    AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: wide, AVVideoHeightKey: high,
    AVVideoCompressionPropertiesKey: [
        AVVideoAverageBitRateKey: bitsASecond, AVVideoProfileLevelKey: AVVideoProfileLevelH264HighAutoLevel,
        AVVideoMaxKeyFrameIntervalKey: 60,
    ],
])
input.expectsMediaDataInRealTime = false
let adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: [
    kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
    kCVPixelBufferWidthKey as String: wide, kCVPixelBufferHeightKey as String: high,
])
writer.add(input)
if !writer.startWriting() { stop("the film does not begin: \(String(describing: writer.error))") }
writer.startSession(atSourceTime: .zero)

let colours = CGColorSpace(name: CGColorSpace.sRGB)!
let layout = CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue
var picture = [UInt8](repeating: 0, count: wide * screenHigh * 4)
var shortPictures: [CGImage] = []
var before: CGImage?, last: CGImage?
var count = 0, sinceCut = 1_000, sinceWords = 1_000, lastCaption = "", lastTitle = ""

while let parts = line() {
    if fread(&picture, 1, picture.count, stdin) != picture.count { stop("picture \(count) is cut short") }
    let (caption, title) = (parts[5], parts[6])
    if parts[0] == "1" { (before, sinceCut) = (last, 0) }
    if caption != lastCaption || title != lastTitle { (lastCaption, lastTitle, sinceWords) = (caption, title, count == 0 ? sinceWords : 0) }
    guard let pool = adaptor.pixelBufferPool else { stop("the encoder has no room") }
    var made: CVPixelBuffer?
    CVPixelBufferPoolCreatePixelBuffer(nil, pool, &made)
    guard let buffer = made else { stop("the encoder gives no picture") }
    CVPixelBufferLockBaseAddress(buffer, [])
    let base = CVPixelBufferGetBaseAddress(buffer)!, row = CVPixelBufferGetBytesPerRow(buffer)
    picture.withUnsafeBytes { from in
        for at in 0..<screenHigh { memcpy(base + (at + band) * row, from.baseAddress! + at * wide * 4, wide * 4) }
    }
    guard let context = CGContext(data: base, width: wide, height: high, bitsPerComponent: 8, bytesPerRow: row,
                                  space: colours, bitmapInfo: layout) else { stop("no place to draw") }
    NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
    let alpha = min(1, CGFloat(Double(sinceWords) / growsIn))
    let look = Look(parts[7])
    if title.isEmpty {
        if look.close > 1.001 { drawClose(look, context) }
        drawBand(caption, parts[4], alpha, context)
    } else {
        // Nothing but the desktop is behind a title: it fills the picture.
        let desktop = context.makeImage()!.cropping(to: CGRect(x: 0, y: band, width: wide, height: screenHigh))!
        context.draw(desktop, in: CGRect(x: 0, y: 0, width: wide, height: high))
        drawTitle(title, alpha)
    }
    drawPointer(parts[2], parts[3] == "1", look)
    if let old = before, Double(sinceCut) < growsIn {
        context.setAlpha(1 - CGFloat(Double(sinceCut + 1) / growsIn))
        context.draw(old, in: CGRect(x: 0, y: 0, width: wide, height: high))
        context.setAlpha(1)
    }
    last = context.makeImage()
    if parts[1] == "1" && count % shortTakes == 0, let whole = last {
        let shortHigh = shortWide * high / wide
        let small = CGContext(data: nil, width: shortWide, height: shortHigh, bitsPerComponent: 8, bytesPerRow: 0,
                              space: colours, bitmapInfo: layout)!
        small.interpolationQuality = .high
        small.draw(whole, in: CGRect(x: 0, y: 0, width: shortWide, height: shortHigh))
        shortPictures.append(small.makeImage()!)
    }
    CVPixelBufferUnlockBaseAddress(buffer, [])
    while !input.isReadyForMoreMediaData {
        if writer.status == .failed { stop("the film breaks off: \(String(describing: writer.error))") }
        usleep(1_000)
    }
    if !adaptor.append(buffer, withPresentationTime: CMTime(value: CMTimeValue(count), timescale: picturesASecond)) {
        stop("picture \(count) is refused: \(String(describing: writer.error))")
    }
    count += 1
    sinceCut += 1
    sinceWords += 1
}
if count == 0 { stop("no picture came") }

input.markAsFinished()
let finished = DispatchSemaphore(value: 0)
writer.finishWriting { finished.signal() }
finished.wait()
if writer.status != .completed { stop("the film is not whole: \(String(describing: writer.error))") }

guard let short = CGImageDestinationCreateWithURL(shortPath as CFURL, UTType.gif.identifier as CFString, shortPictures.count, nil)
else { stop("no short film can be written at \(shortPath.path)") }
CGImageDestinationSetProperties(short, [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFLoopCount: 0]] as CFDictionary)
let stays = Double(shortTakes) / Double(picturesASecond)
for one in shortPictures {
    CGImageDestinationAddImage(short, one, [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFUnclampedDelayTime: stays]] as CFDictionary)
}
if !CGImageDestinationFinalize(short) { stop("the short film is not whole") }
print("\(count) pictures, \(shortPictures.count) in the short film")
