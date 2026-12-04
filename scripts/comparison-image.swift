// Setzt das Vergleichsbild für README und Website zusammen (Englisch und Deutsch):
// Original-Scan | Standardverfahren (Auflösung + JPEG) | TIU Compressed PDF – bei gleicher Dateigröße.
//
// Vorher: cargo run --release -p tiu-compressed-pdf-eval --example comparison -- docs/sample/sample-scan.jpg docs/images/comparison
// Aufruf (nur macOS): swift scripts/comparison-image.swift [Ordner]   (Default: docs/images)

import AppKit

let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
let dir = CommandLine.arguments.count > 1 ? URL(fileURLWithPath: CommandLine.arguments[1]) : root.appendingPathComponent("docs/images")
let cmp = dir.appendingPathComponent("comparison")
let info = try! JSONSerialization.jsonObject(with: Data(contentsOf: cmp.appendingPathComponent("comparison.json"))) as! [String: Any]

func rgb(_ r: Int, _ g: Int, _ b: Int, _ a: CGFloat = 1) -> NSColor {
    NSColor(srgbRed: CGFloat(r) / 255, green: CGFloat(g) / 255, blue: CGFloat(b) / 255, alpha: a)
}
var german = false
func kb(_ v: Any?) -> String {
    let b = (v as? NSNumber)?.doubleValue ?? 0
    let s = b >= 1_048_576 ? String(format: "%.1f MB", b / 1_048_576) : String(format: "%.0f KB", b / 1024)
    return german ? s.replacingOccurrences(of: ".", with: ",") : s
}
let accent = rgb(0xB7, 0x1C, 0x2C), accent2 = rgb(0xE8, 0x5D, 0x3A), ink = rgb(0x2A, 0x1E, 0x20), muted = rgb(0x6B, 0x5E, 0x60)

let rows = ["text", "table", "photo", "stamp"]
let CW = 640, GAP = 36, M = 48
let W = M * 2 + CW * 3 + GAP * 2
let heights = rows.map { NSImage(contentsOf: cmp.appendingPathComponent("\($0)-original.png"))!.representations[0].pixelsHigh }
let HEAD = 250, COLHEAD = 120, ROWGAP = 28, FOOT = 70
let H = HEAD + COLHEAD + heights.reduce(0, +) + ROWGAP * rows.count + FOOT

for lang in ["en", "de"] {
    let de = lang == "de"
    german = de
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: W, pixelsHigh: H, bitsPerSample: 8, samplesPerPixel: 4,
                               hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    let g = NSGraphicsContext(bitmapImageRep: rep)!
    NSGraphicsContext.current = g
    let cg = g.cgContext
    cg.translateBy(x: 0, y: CGFloat(H)); cg.scaleBy(x: 1, y: -1)
    NSGraphicsContext.current = NSGraphicsContext(cgContext: cg, flipped: true)

    func text(_ s: String, _ x: CGFloat, _ y: CGFloat, _ size: CGFloat, _ c: NSColor, bold: Bool = false, width: CGFloat = 2000, align: NSTextAlignment = .left) {
        let p = NSMutableParagraphStyle(); p.alignment = align
        let f = bold ? NSFont.systemFont(ofSize: size, weight: .bold) : NSFont.systemFont(ofSize: size, weight: .regular)
        NSAttributedString(string: s, attributes: [.font: f, .foregroundColor: c, .paragraphStyle: p])
            .draw(with: NSRect(x: x, y: y, width: width, height: 300), options: [.usesLineFragmentOrigin])
    }

    rgb(0xFC, 0xF7, 0xF7).setFill(); NSRect(x: 0, y: 0, width: W, height: H).fill()
    NSGradient(colors: [rgb(0x9E, 0x16, 0x24), accent, accent2])!.draw(in: NSRect(x: 0, y: 0, width: W, height: HEAD), angle: 0)
    text(de ? "Gleiche Dateigröße – andere Klasse" : "Same file size. Different league.", CGFloat(M), 42, 64, .white, bold: true)
    let std = "\(Int((info["standard_dpi"] as? NSNumber)?.doubleValue ?? 150)) dpi, JPEG \(info["standard_jpeg_quality"] ?? "")"
    text(de ? "Ein gescannter Brief (A4, 300 dpi, \(kb(info["input_bytes"]))) auf ~\(kb(info["tiu_compressed_pdf_bytes"])) verkleinert: links das Original, in der Mitte das übliche Verfahren (Auflösung reduzieren + JPEG, \(std)), rechts TIU Compressed PDF. Ausschnitte 1:1."
             : "A scanned letter (A4, 300 dpi, \(kb(info["input_bytes"]))) shrunk to ~\(kb(info["tiu_compressed_pdf_bytes"])): left the original, middle the usual method (downsample + JPEG, \(std)), right TIU Compressed PDF. Crops at 1:1.",
         CGFloat(M), 140, 27, rgb(255, 255, 255, 0.95), width: CGFloat(W - 2 * M))

    let cols: [(String, String, NSColor)] = [
        (de ? "Original-Scan" : "Original scan", "JPEG · \(kb(info["input_bytes"]))", muted),
        (de ? "Standardverfahren" : "Standard method", "\(std) · \(kb(info["standard_bytes"]))", muted),
        ("TIU Compressed PDF", "Smart MRC · \(kb(info["tiu_compressed_pdf_bytes"]))", accent),
    ]
    for (i, c) in cols.enumerated() {
        let x = CGFloat(M + i * (CW + GAP))
        text(c.0, x, CGFloat(HEAD + 26), 36, c.2, bold: true, width: CGFloat(CW), align: .center)
        text(c.1, x, CGFloat(HEAD + 72), 26, i == 2 ? accent2 : muted, bold: i == 2, width: CGFloat(CW), align: .center)
    }
    var y = HEAD + COLHEAD
    for (r, name) in rows.enumerated() {
        for (i, v) in ["original", "standard", "compressed"].enumerated() {
            let img = NSImage(contentsOf: cmp.appendingPathComponent("\(name)-\(v).png"))!
            let x = CGFloat(M + i * (CW + GAP))
            let rect = NSRect(x: x, y: CGFloat(y), width: CGFloat(CW), height: CGFloat(heights[r]))
            NSGraphicsContext.current!.imageInterpolation = .none
            img.draw(in: rect, from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: true, hints: nil)
            (i == 2 ? accent : rgb(0xD8, 0xCC, 0xCD)).setStroke()
            let b = NSBezierPath(rect: rect.insetBy(dx: -1.5, dy: -1.5)); b.lineWidth = i == 2 ? 4 : 2; b.stroke()
        }
        y += heights[r] + ROWGAP
    }
    let fmt = { (k: String) -> String in
        let s = String(format: "%.2f", ((info[k] as? [String: Any])?["standard"] as? NSNumber)?.doubleValue ?? 0) + " → " + String(format: "%.2f", ((info[k] as? [String: Any])?["tiu_compressed_pdf"] as? NSNumber)?.doubleValue ?? 0)
        return german ? s.replacingOccurrences(of: ".", with: ",") : s
    }
    text(de ? "Fiktives Beispieldokument (scripts/make-sample-scan.swift). Text-SSIM \(fmt("ssim_text")) · übliche Voreinstellung „150 dpi, JPEG 60“ bräuchte \(kb(info["typical_150dpi_q60_bytes"]))."
             : "Fictitious sample document (scripts/make-sample-scan.swift). Text SSIM \(fmt("ssim_text")) · the usual “150 dpi, JPEG 60” preset would need \(kb(info["typical_150dpi_q60_bytes"])).",
         CGFloat(M), CGFloat(H - FOOT + 14), 24, muted, width: CGFloat(W - 2 * M))
    NSGraphicsContext.restoreGraphicsState()
    let out = dir.appendingPathComponent("comparison-\(lang).png")
    try! rep.representation(using: .png, properties: [:])!.write(to: out)
    print(out.path)
}
