// Erzeugt ein fiktives Beispieldokument als simulierten Scan (A4, 300 dpi):
// Briefkopf mit farbigem Logo, Fließtext, Tabelle, Foto, blaue Unterschrift,
// roter Stempel. Papierton, Rauschen und leichte Schräglage wie beim Scanner.
// Alle Namen, Adressen und Nummern sind erfunden (555-Rufnummern, example.com).
//
// Aufruf (nur macOS):  swift scripts/make-sample-scan.swift [Zielordner]
//   Default: docs/sample  →  sample-scan.jpg (Qualität 90, wie ein typischer Scanner)

import AppKit

let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
let outDir = CommandLine.arguments.count > 1 ? URL(fileURLWithPath: CommandLine.arguments[1]) : root.appendingPathComponent("docs/sample")
try? FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)

let W = 2480, H = 3508                      // A4 bei 300 dpi
let PW: CGFloat = 595.28, PH: CGFloat = 841.89  // A4 in Punkt
let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: W, pixelsHigh: H, bitsPerSample: 8,
                           samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                           colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
rep.size = NSSize(width: PW, height: PH)    // → 300 dpi in den Metadaten

func rgb(_ r: Int, _ g: Int, _ b: Int, _ a: CGFloat = 1) -> NSColor {
    NSColor(srgbRed: CGFloat(r) / 255, green: CGFloat(g) / 255, blue: CGFloat(b) / 255, alpha: a)
}
func font(_ name: String, _ size: CGFloat, fallback: NSFont) -> NSFont { NSFont(name: name, size: size) ?? fallback }

let base = NSGraphicsContext(bitmapImageRep: rep)!
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = base
let cg = base.cgContext
// Papier
rgb(255, 255, 255).setFill()
NSRect(x: 0, y: 0, width: PW, height: PH).fill()
// Oben-links-Koordinaten (gespiegelt) und leichte Schräglage wie beim Scannen
cg.translateBy(x: 0, y: PH)
cg.scaleBy(x: 1, y: -1)
cg.translateBy(x: PW / 2, y: PH / 2)
cg.rotate(by: 0.0045)
cg.translateBy(x: -PW / 2, y: -PH / 2)
NSGraphicsContext.current = NSGraphicsContext(cgContext: cg, flipped: true)

func text(_ s: String, _ x: CGFloat, _ y: CGFloat, _ f: NSFont, _ c: NSColor = rgb(25, 25, 30), width: CGFloat? = nil, align: NSTextAlignment = .left, lineSpacing: CGFloat = 2.2) {
    let p = NSMutableParagraphStyle()
    p.alignment = align
    p.lineSpacing = lineSpacing
    let attrs: [NSAttributedString.Key: Any] = [.font: f, .foregroundColor: c, .paragraphStyle: p]
    let a = NSAttributedString(string: s, attributes: attrs)
    if let w = width {
        a.draw(with: NSRect(x: x, y: y, width: w, height: 400), options: [.usesLineFragmentOrigin])
    } else {
        a.draw(at: NSPoint(x: x, y: y))
    }
}

let serif = font("Times New Roman", 11, fallback: .systemFont(ofSize: 11))
let serifB = font("Times New Roman Bold", 11, fallback: .boldSystemFont(ofSize: 11))
let sans = font("Helvetica Neue", 8.5, fallback: .systemFont(ofSize: 8.5))
let sansB = font("Helvetica Neue Bold", 20, fallback: .boldSystemFont(ofSize: 20))

// --- Briefkopf: Logo (Kreis + Welle) und Firmenname
let teal = rgb(16, 102, 120), orange = rgb(236, 120, 36)
teal.setFill(); NSBezierPath(ovalIn: NSRect(x: 56, y: 48, width: 46, height: 46)).fill()
let wave = NSBezierPath()
wave.move(to: NSPoint(x: 52, y: 86)); wave.curve(to: NSPoint(x: 112, y: 70), controlPoint1: NSPoint(x: 72, y: 60), controlPoint2: NSPoint(x: 92, y: 96))
wave.lineWidth = 6; orange.setStroke(); wave.stroke()
text("Riverside Print Works", 114, 50, sansB, teal)
text("Quality printing & bookbinding since 1987", 115, 76, font("Helvetica Neue Italic", 9.5, fallback: .systemFont(ofSize: 9.5)), rgb(110, 110, 120))
text("12 Harbour Lane\nExampletown EX4 2PW\nPhone 555-0142\noffice@riverside.example.com", 430, 50, sans, rgb(90, 90, 100), width: 120, align: .right)
let rule = NSBezierPath(); rule.move(to: NSPoint(x: 56, y: 112)); rule.line(to: NSPoint(x: 540, y: 112)); rule.lineWidth = 1.2; orange.setStroke(); rule.stroke()

// --- Empfänger, Datum, Betreff
text("Riverside Print Works · 12 Harbour Lane · Exampletown", 56, 140, font("Helvetica Neue", 6.5, fallback: .systemFont(ofSize: 6.5)), rgb(120, 120, 128))
text("Ms Jane Sample\nSample Community Library\n7 Market Square\nExampletown EX1 1AA", 56, 154, serif)
text("29 November 2026", 440, 230, serif, width: 100, align: .right)
text("Quotation No. 2026-118: reprint of the local history series", 56, 262, serifB)

let body = """
Dear Ms Sample,

thank you for your enquiry and for the pleasant conversation last week. As agreed, we have prepared a quotation for the reprint of the four volumes of your local history series. All volumes will be printed on 120 g/m² uncoated paper, sewn and bound in linen with a printed dust jacket, exactly like the first edition.
"""
text(body, 56, 288, serif, width: 484)

// --- Tabelle
let tx: [CGFloat] = [56, 96, 330, 400, 470, 540]
var ty: CGFloat = 390
rgb(232, 238, 240).setFill(); NSRect(x: 56, y: ty, width: 484, height: 18).fill()
let heads = ["Item", "Description", "Copies", "Unit price", "Amount"]
for (i, h) in heads.enumerated() { text(h, tx[i] + 4, ty + 3, font("Helvetica Neue Bold", 8.5, fallback: .boldSystemFont(ofSize: 8.5)), teal) }
let rows = [["1", "Volume I – The harbour 1850–1900", "300", "14.20", "4,260.00"],
            ["2", "Volume II – Mills and workshops", "300", "14.20", "4,260.00"],
            ["3", "Volume III – Schools and churches", "250", "15.10", "3,775.00"],
            ["4", "Volume IV – Photographs 1900–1950", "250", "18.40", "4,600.00"],
            ["", "Total (excl. VAT)", "", "", "16,895.00"]]
ty += 18
for (r, row) in rows.enumerated() {
    for (i, c) in row.enumerated() {
        let f = r == rows.count - 1 ? font("Times New Roman Bold", 10, fallback: .boldSystemFont(ofSize: 10)) : font("Times New Roman", 10, fallback: .systemFont(ofSize: 10))
        text(c, tx[i] + 4, ty + 3, f, rgb(25, 25, 30), width: tx[i + 1] - tx[i] - 8, align: i >= 2 ? .right : .left)
    }
    ty += 17
    let l = NSBezierPath(); l.move(to: NSPoint(x: 56, y: ty)); l.line(to: NSPoint(x: 540, y: ty)); l.lineWidth = 0.5; rgb(150, 160, 165).setStroke(); l.stroke()
}

// --- Foto (prozedural: Himmel, Sonne, Hügel, Hafen)
let photo = NSRect(x: 360, y: 510, width: 180, height: 126)
NSGradient(colors: [rgb(120, 170, 225), rgb(235, 205, 170)])!.draw(in: photo, angle: -90)
rgb(255, 214, 120).setFill(); NSBezierPath(ovalIn: NSRect(x: 470, y: 528, width: 26, height: 26)).fill()
for (i, c) in [rgb(70, 120, 80), rgb(50, 95, 65)].enumerated() {
    let hill = NSBezierPath()
    hill.move(to: NSPoint(x: photo.minX, y: photo.maxY))
    var px = photo.minX
    while px <= photo.maxX {
        hill.line(to: NSPoint(x: px, y: photo.minY + 70 + CGFloat(i) * 18 + 12 * sin(px / (17 + CGFloat(i) * 9))))
        px += 2
    }
    hill.line(to: NSPoint(x: photo.maxX, y: photo.maxY)); hill.close(); c.setFill(); hill.fill()
}
NSGradient(colors: [rgb(40, 90, 140), rgb(25, 60, 100)])!.draw(in: NSRect(x: photo.minX, y: photo.maxY - 22, width: photo.width, height: 22), angle: -90)
for k in 0..<5 { rgb(240, 240, 235).setFill(); NSRect(x: photo.minX + 20 + CGFloat(k) * 31, y: photo.maxY - 30, width: 14, height: 9).fill() }
text("Harbour, around 1905 (Vol. IV, p. 37)", 360, 640, font("Times New Roman Italic", 8.5, fallback: .systemFont(ofSize: 8.5)), rgb(90, 90, 100))

let body2 = """
Prices include proofs, colour management for the photographs in volume IV and delivery to your library. The plates for volumes I–III are still in our archive, so no new scans are needed.

We can start production within two weeks of your order and deliver all volumes before the end of February. This quotation is valid until 31 January 2027.

Please do not hesitate to call if you have any questions.
"""
text(body2, 56, 512, serif, width: 290)

text("Kind regards,", 56, 690, serif)
// Unterschrift (blau, Schreibschrift)
text("Thomas Example", 60, 706, font("Snell Roundhand Bold", 26, fallback: font("Bradley Hand", 24, fallback: .systemFont(ofSize: 24))), rgb(30, 60, 170))
text("Thomas Example\nProduction manager", 56, 742, serif)

// Stempel (rot, gedreht)
cg.saveGState()
cg.translateBy(x: 445, y: 735)
cg.rotate(by: -0.18)
let red = rgb(200, 40, 50, 0.85)
red.setStroke()
let ring = NSBezierPath(ovalIn: NSRect(x: -52, y: -52, width: 104, height: 104)); ring.lineWidth = 3; ring.stroke()
let ring2 = NSBezierPath(ovalIn: NSRect(x: -44, y: -44, width: 88, height: 88)); ring2.lineWidth = 1; ring2.stroke()
text("APPROVED", -36, -12, font("Helvetica Neue Bold", 14, fallback: .boldSystemFont(ofSize: 14)), red)
text("29.11.2026", -26, 6, font("Helvetica Neue", 10, fallback: .systemFont(ofSize: 10)), red)
cg.restoreGState()

// Fußzeile
text("Riverside Print Works Ltd · Registered in Exampletown No. 000000 · Bank: Example Bank, Account 00000000", 56, 806, font("Helvetica Neue", 6.5, fallback: .systemFont(ofSize: 6.5)), rgb(130, 130, 138), width: 484, align: .center)

NSGraphicsContext.restoreGraphicsState()

// --- Scan-Simulation: warmer Papierton, leichter Verlauf, Rauschen, sanfte Unschärfe
let px = rep.bitmapData!
let bpr = rep.bytesPerRow
var seed: UInt64 = 0x9E3779B97F4A7C15
func rnd() -> Int { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; return Int(seed % 9) - 4 }
let tint: [Double] = [0.985, 0.972, 0.94]
var row = [UInt8](repeating: 0, count: bpr)
for y in 0..<H {
    // horizontale 1-2-1-Unschärfe (Scanneroptik)
    for i in 0..<bpr { row[i] = px[y * bpr + i] }
    let shade = 1.0 - 0.025 * Double(y) / Double(H)
    for x in 0..<W {
        for c in 0..<3 {
            let i = y * bpr + x * 4 + c
            let l = x > 0 ? Int(row[(x - 1) * 4 + c]) : Int(row[x * 4 + c])
            let r = x < W - 1 ? Int(row[(x + 1) * 4 + c]) : Int(row[x * 4 + c])
            let v = Double((l + 2 * Int(row[x * 4 + c]) + r) / 4) * tint[c] * shade + Double(rnd())
            px[i] = UInt8(max(0, min(255, v)))
        }
        px[y * bpr + x * 4 + 3] = 255
    }
}

let jpg = rep.representation(using: .jpeg, properties: [.compressionFactor: 0.9])!
try! jpg.write(to: outDir.appendingPathComponent("sample-scan.jpg"))
print(outDir.appendingPathComponent("sample-scan.jpg").path, jpg.count, "bytes")
