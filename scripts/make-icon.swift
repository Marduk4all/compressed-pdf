// Programm-Icon von TIU Compressed PDF und die Entwürfe dazu (rot, Aufbau wie
// TIU Audio Leveler / TIU Audio Ducker).
//
// Offizielles Icon (Entwurf H3, angelehnt an Compressed JPG: eine Hydraulikpresse
// fährt auf den Schriftzug „PDF“ herunter, mit Bewegungslinien):
//   swift scripts/make-icon.swift --assets   → assets/icon.png (1024) und assets/icon-256.png
// Alle Entwürfe zum Vergleich:
//   swift scripts/make-icon.swift [Zielordner]   (Default: out/icons)

import AppKit

let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
let assetsMode = CommandLine.arguments.dropFirst().first == "--assets"
let outDir = CommandLine.arguments.count > 1 && !assetsMode ? URL(fileURLWithPath: CommandLine.arguments[1]) : root.appendingPathComponent("out/icons")
try? FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)

func rgb(_ r: Int, _ g: Int, _ b: Int, _ a: CGFloat = 1) -> NSColor {
    NSColor(srgbRed: CGFloat(r) / 255, green: CGFloat(g) / 255, blue: CGFloat(b) / 255, alpha: a)
}
let top = rgb(0xB7, 0x1C, 0x2C), bottom = rgb(0xE8, 0x5D, 0x3A), white = NSColor.white
let ink = rgb(0x2A, 0x1E, 0x20), paper = rgb(0xFF, 0xF8, 0xF5)

/// Canvas 1024 × 1024, Ursprung oben links.
func render(_ draw: (CGContext) -> Void) -> NSBitmapImageRep {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 1024, pixelsHigh: 1024, bitsPerSample: 8, samplesPerPixel: 4,
                               hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    let g = NSGraphicsContext(bitmapImageRep: rep)!
    NSGraphicsContext.current = g
    let cg = g.cgContext
    cg.translateBy(x: 0, y: 1024); cg.scaleBy(x: 1, y: -1)
    NSGraphicsContext.current = NSGraphicsContext(cgContext: cg, flipped: true)
    // Schatten + Körper (Apple-Raster 824 px)
    cg.saveGState()
    cg.setShadow(offset: CGSize(width: 0, height: -12), blur: 28, color: NSColor(white: 0, alpha: 0.28).cgColor)
    top.setFill(); NSBezierPath(roundedRect: NSRect(x: 100, y: 100, width: 824, height: 824), xRadius: 185, yRadius: 185).fill()
    cg.restoreGState()
    let body = NSBezierPath(roundedRect: NSRect(x: 100, y: 100, width: 824, height: 824), xRadius: 185, yRadius: 185)
    NSGradient(colors: [top, rgb(0xCC, 0x2F, 0x33), bottom])!.draw(in: body, angle: -70)
    draw(cg)
    NSGraphicsContext.restoreGraphicsState()
    return rep
}

func shadowed(_ cg: CGContext, _ blur: CGFloat = 24, _ a: CGFloat = 0.25, _ f: () -> Void) {
    cg.saveGState()
    cg.setShadow(offset: CGSize(width: 0, height: -10), blur: blur, color: NSColor(white: 0, alpha: a).cgColor)
    f()
    cg.restoreGState()
}

func page(_ r: NSRect, ear: CGFloat, fill: NSColor = white) -> NSBezierPath {
    let p = NSBezierPath()
    p.move(to: NSPoint(x: r.minX + 24, y: r.minY))
    p.line(to: NSPoint(x: r.maxX - ear, y: r.minY))
    p.line(to: NSPoint(x: r.maxX, y: r.minY + ear))
    p.line(to: NSPoint(x: r.maxX, y: r.maxY - 24))
    p.curve(to: NSPoint(x: r.maxX - 24, y: r.maxY), controlPoint1: NSPoint(x: r.maxX, y: r.maxY), controlPoint2: NSPoint(x: r.maxX, y: r.maxY))
    p.line(to: NSPoint(x: r.minX + 24, y: r.maxY))
    p.curve(to: NSPoint(x: r.minX, y: r.maxY - 24), controlPoint1: NSPoint(x: r.minX, y: r.maxY), controlPoint2: NSPoint(x: r.minX, y: r.maxY))
    p.line(to: NSPoint(x: r.minX, y: r.minY + 24))
    p.curve(to: NSPoint(x: r.minX + 24, y: r.minY), controlPoint1: NSPoint(x: r.minX, y: r.minY), controlPoint2: NSPoint(x: r.minX, y: r.minY))
    p.close()
    return p
}
func earTri(_ r: NSRect, ear: CGFloat) -> NSBezierPath {
    let t = NSBezierPath()
    t.move(to: NSPoint(x: r.maxX - ear, y: r.minY)); t.line(to: NSPoint(x: r.maxX - ear, y: r.minY + ear)); t.line(to: NSPoint(x: r.maxX, y: r.minY + ear)); t.close()
    return t
}
func text(_ s: String, _ size: CGFloat, _ c: NSColor, at p: NSPoint, weight: NSFont.Weight = .heavy, font: NSFont? = nil, center: Bool = true) {
    let f = font ?? NSFont.systemFont(ofSize: size, weight: weight)
    let a = NSAttributedString(string: s, attributes: [.font: f, .foregroundColor: c])
    let sz = a.size()
    a.draw(at: NSPoint(x: center ? p.x - sz.width / 2 : p.x, y: p.y - sz.height / 2))
}
func lines(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ n: Int, gap: CGFloat = 46, h: CGFloat = 18, color: NSColor) {
    let widths: [CGFloat] = [0.9, 0.75, 0.95, 0.6, 0.85, 0.7]
    color.setFill()
    for k in 0..<n {
        NSBezierPath(roundedRect: NSRect(x: x, y: y + CGFloat(k) * gap, width: w * widths[k % widths.count], height: h), xRadius: h / 2, yRadius: h / 2).fill()
    }
}
func arrow(from a: NSPoint, to b: NSPoint, width: CGFloat, head: CGFloat, color: NSColor) {
    let dx = b.x - a.x, dy = b.y - a.y, len = sqrt(dx * dx + dy * dy)
    let ux = dx / len, uy = dy / len, px = -uy, py = ux
    let base = NSPoint(x: b.x - ux * head, y: b.y - uy * head)
    let p = NSBezierPath()
    p.move(to: NSPoint(x: a.x + px * width / 2, y: a.y + py * width / 2))
    p.line(to: NSPoint(x: base.x + px * width / 2, y: base.y + py * width / 2))
    p.line(to: NSPoint(x: base.x + px * head * 0.75, y: base.y + py * head * 0.75))
    p.line(to: b)
    p.line(to: NSPoint(x: base.x - px * head * 0.75, y: base.y - py * head * 0.75))
    p.line(to: NSPoint(x: base.x - px * width / 2, y: base.y - py * width / 2))
    p.line(to: NSPoint(x: a.x - px * width / 2, y: a.y - py * width / 2))
    p.close(); color.setFill(); p.fill()
}

var icons: [(String, String, NSBitmapImageRep)] = []

// A – Ebenen: Foto-Ebene, Farb-Ebene, scharfe Text-Ebene übereinander (MRC)
icons.append(("A", "Layers", render { cg in
    func layer(_ y: CGFloat, _ fill: NSColor, _ content: (NSBezierPath) -> Void) {
        let p = NSBezierPath()
        p.move(to: NSPoint(x: 512, y: y)); p.line(to: NSPoint(x: 800, y: y + 140)); p.line(to: NSPoint(x: 512, y: y + 280)); p.line(to: NSPoint(x: 224, y: y + 140)); p.close()
        shadowed(cg, 20, 0.22) { fill.setFill(); p.fill() }
        cg.saveGState(); p.addClip(); content(p); cg.restoreGState()
    }
    layer(560, rgb(255, 214, 186)) { _ in   // Hintergrund mit Landschaft
        NSGradient(colors: [rgb(255, 226, 190), rgb(250, 190, 160)])!.draw(in: NSRect(x: 224, y: 560, width: 576, height: 280), angle: -90)
        rgb(255, 196, 90).setFill(); NSBezierPath(ovalIn: NSRect(x: 560, y: 640, width: 60, height: 60)).fill()
        rgb(212, 92, 70).setFill()
        let h = NSBezierPath(); h.move(to: NSPoint(x: 224, y: 760)); h.curve(to: NSPoint(x: 800, y: 740), controlPoint1: NSPoint(x: 400, y: 660), controlPoint2: NSPoint(x: 600, y: 820)); h.line(to: NSPoint(x: 800, y: 840)); h.line(to: NSPoint(x: 224, y: 840)); h.close(); h.fill()
    }
    layer(410, rgb(255, 255, 255, 0.55)) { _ in  // Farb-Ebene
        for (i, c) in [rgb(40, 70, 200), rgb(200, 30, 50), rgb(40, 70, 200)].enumerated() {
            c.setFill(); NSBezierPath(roundedRect: NSRect(x: 380 + CGFloat(i) * 90, y: 520 + CGFloat(i % 2) * 20, width: 70, height: 22), xRadius: 11, yRadius: 11).fill()
        }
    }
    layer(260, white) { _ in                     // Text-Ebene (scharf)
        text("Aa", 150, ink, at: NSPoint(x: 512, y: 400), weight: .black)
    }
}))

// B – PDF zusammengedrückt: Dokument mit „PDF“, Pfeile von oben und unten
icons.append(("B", "PDF + squeeze", render { _ in
    let r = NSRect(x: 322, y: 268, width: 380, height: 488)
    let cg = NSGraphicsContext.current!.cgContext
    shadowed(cg) { white.setFill(); page(r, ear: 110).fill() }
    rgb(245, 200, 195).setFill(); earTri(r, ear: 110).fill()
    lines(r.minX + 56, r.minY + 170, r.width - 112, 2, color: rgb(232, 180, 176))
    top.setFill(); NSBezierPath(roundedRect: NSRect(x: r.minX + 40, y: r.minY + 290, width: r.width - 80, height: 150), xRadius: 24, yRadius: 24).fill()
    text("PDF", 120, white, at: NSPoint(x: 512, y: r.minY + 365), weight: .black)
    arrow(from: NSPoint(x: 512, y: 128), to: NSPoint(x: 512, y: 250), width: 44, head: 70, color: white)
    arrow(from: NSPoint(x: 512, y: 896), to: NSPoint(x: 512, y: 774), width: 44, head: 70, color: white)
}))

// C – Lupe: Dokument, Lupe zeigt gestochen scharfen Buchstaben
icons.append(("C", "Sharp under the loupe", render { cg in
    let r = NSRect(x: 260, y: 230, width: 400, height: 520)
    shadowed(cg) { white.setFill(); page(r, ear: 100).fill() }
    rgb(245, 200, 195).setFill(); earTri(r, ear: 100).fill()
    lines(r.minX + 50, r.minY + 140, r.width - 100, 7, gap: 48, color: rgb(232, 180, 176))
    let c = NSPoint(x: 600, y: 560), rad: CGFloat = 170
    // Griff
    let hdl = NSBezierPath(); hdl.lineWidth = 64; hdl.lineCapStyle = .round
    hdl.move(to: NSPoint(x: c.x + rad * 0.75, y: c.y + rad * 0.75)); hdl.line(to: NSPoint(x: 820, y: 820))
    shadowed(cg) { rgb(70, 20, 25).setStroke(); hdl.stroke() }
    shadowed(cg) { white.setFill(); NSBezierPath(ovalIn: NSRect(x: c.x - rad, y: c.y - rad, width: 2 * rad, height: 2 * rad)).fill() }
    text("Aa", 170, ink, at: NSPoint(x: c.x, y: c.y), weight: .black, font: NSFont(name: "Times New Roman Bold", size: 170))
    let ring = NSBezierPath(ovalIn: NSRect(x: c.x - rad, y: c.y - rad, width: 2 * rad, height: 2 * rad)); ring.lineWidth = 30
    rgb(70, 20, 25).setStroke(); ring.stroke()
}))

// D – MB → KB: großes blasses Dokument schrumpft zu kleinem scharfen
icons.append(("D", "MB to KB", render { cg in
    let big = NSRect(x: 200, y: 210, width: 380, height: 490)
    white.withAlphaComponent(0.28).setFill(); page(big, ear: 100).fill()
    text("MB", 92, white.withAlphaComponent(0.75), at: NSPoint(x: big.midX - 20, y: big.minY + 150), weight: .heavy)
    let small = NSRect(x: 520, y: 470, width: 280, height: 360)
    shadowed(cg) { white.setFill(); page(small, ear: 76).fill() }
    rgb(245, 200, 195).setFill(); earTri(small, ear: 76).fill()
    lines(small.minX + 40, small.minY + 200, small.width - 80, 3, gap: 40, h: 16, color: rgb(232, 180, 176))
    text("KB", 92, top, at: NSPoint(x: small.midX, y: small.minY + 110), weight: .black)
    arrow(from: NSPoint(x: 330, y: 760), to: NSPoint(x: 500, y: 760), width: 30, head: 56, color: white)
}))

// E – Halb grob, halb scharf: Pixelblöcke (Bild) oben, scharfer Text unten
icons.append(("E", "Coarse image, sharp text", render { cg in
    let r = NSRect(x: 300, y: 220, width: 424, height: 560)
    shadowed(cg) { white.setFill(); page(r, ear: 104).fill() }
    rgb(245, 200, 195).setFill(); earTri(r, ear: 104).fill()
    // grobe Bildpixel
    let cols: [NSColor] = [rgb(250, 190, 160), rgb(240, 150, 130), rgb(255, 214, 180), rgb(220, 110, 100)]
    let s: CGFloat = 52
    for j in 0..<4 { for i in 0..<6 {
        cols[(i * 3 + j * 5) % cols.count].setFill()
        NSRect(x: r.minX + 56 + CGFloat(i) * s, y: r.minY + 120 + CGFloat(j) * s, width: s - 4, height: s - 4).fill()
    } }
    text("Text", 120, ink, at: NSPoint(x: r.midX, y: r.minY + 440), weight: .black, font: NSFont(name: "Times New Roman Bold", size: 130))
}))

// Mischungen aus B und D: große PDF-Datei schrumpft sichtbar zu einer kleinen
func pdfDoc(_ cg: CGContext, _ r: NSRect, ear: CGFloat, ghost: Bool) {
    if ghost {
        white.withAlphaComponent(0.22).setFill(); page(r, ear: ear).fill()
        let o = page(r, ear: ear); o.lineWidth = 8
        let dash: [CGFloat] = [26, 18]; o.setLineDash(dash, count: 2, phase: 0)
        white.withAlphaComponent(0.75).setStroke(); o.stroke()
        white.withAlphaComponent(0.55).setFill()
        NSBezierPath(roundedRect: NSRect(x: r.minX + r.width * 0.12, y: r.minY + r.height * 0.52, width: r.width * 0.76, height: r.height * 0.26), xRadius: 22, yRadius: 22).fill()
        text("PDF", r.width * 0.30, top.withAlphaComponent(0.55), at: NSPoint(x: r.midX, y: r.minY + r.height * 0.65), weight: .black)
    } else {
        shadowed(cg, 26, 0.3) { white.setFill(); page(r, ear: ear).fill() }
        rgb(245, 200, 195).setFill(); earTri(r, ear: ear).fill()
        lines(r.minX + r.width * 0.15, r.minY + r.height * 0.3, r.width * 0.7, 2, gap: r.height * 0.1, h: r.height * 0.045, color: rgb(232, 180, 176))
        top.setFill()
        NSBezierPath(roundedRect: NSRect(x: r.minX + r.width * 0.1, y: r.minY + r.height * 0.55, width: r.width * 0.8, height: r.height * 0.28), xRadius: r.width * 0.07, yRadius: r.width * 0.07).fill()
        text("PDF", r.width * 0.3, white, at: NSPoint(x: r.midX, y: r.minY + r.height * 0.69), weight: .black)
    }
}

var mixes: [(String, String, NSBitmapImageRep)] = []
// F1 – großes Geister-PDF hinten links, kleines PDF vorne rechts, Pfeil dazwischen
mixes.append(("F1", "Big to small", render { cg in
    pdfDoc(cg, NSRect(x: 180, y: 180, width: 420, height: 540), ear: 110, ghost: true)
    arrow(from: NSPoint(x: 470, y: 600), to: NSPoint(x: 600, y: 690), width: 34, head: 70, color: white)
    pdfDoc(cg, NSRect(x: 600, y: 560, width: 230, height: 296), ear: 64, ghost: false)
}))
// F2 – zentriert: Geister-PDF außen, kleines PDF innen, vier Pfeile nach innen
mixes.append(("F2", "Shrink to center", render { cg in
    let big = NSRect(x: 232, y: 182, width: 560, height: 660)
    white.withAlphaComponent(0.14).setFill(); page(big, ear: 120).fill()
    let o = page(big, ear: 120); o.lineWidth = 9; let dash: [CGFloat] = [28, 20]; o.setLineDash(dash, count: 2, phase: 0)
    white.withAlphaComponent(0.7).setStroke(); o.stroke()
    pdfDoc(cg, NSRect(x: 397, y: 370, width: 230, height: 296), ear: 64, ghost: false)
    for (a, b) in [((262.0, 212.0), (370.0, 330.0)), ((762.0, 212.0), (652.0, 330.0)), ((262.0, 812.0), (370.0, 700.0)), ((762.0, 812.0), (652.0, 700.0))] {
        arrow(from: NSPoint(x: a.0, y: a.1), to: NSPoint(x: b.0, y: b.1), width: 26, head: 54, color: white)
    }
}))
// F3 – nebeneinander: großes PDF links, Pfeil, kleines PDF rechts (Leserichtung)
mixes.append(("F3", "Side by side", render { cg in
    pdfDoc(cg, NSRect(x: 160, y: 250, width: 400, height: 520), ear: 104, ghost: true)
    arrow(from: NSPoint(x: 560, y: 600), to: NSPoint(x: 670, y: 600), width: 32, head: 62, color: white)
    pdfDoc(cg, NSRect(x: 676, y: 470, width: 196, height: 252), ear: 56, ghost: false)
}))
for (id, _, rep) in mixes {
    try! rep.representation(using: .png, properties: [:])!.write(to: outDir.appendingPathComponent("icon-\(id.lowercased()).png"))
}
do {
    let all: [(String, String, NSImage?)] = mixes.map { ($0.0, $0.1, NSImage(cgImage: $0.2.cgImage!, size: NSSize(width: 1024, height: 1024))) }
    let cell: CGFloat = 340, small: CGFloat = 64, pad: CGFloat = 40, labelH: CGFloat = 70
    let W = Int(CGFloat(all.count) * (cell + small + 3 * pad) + pad), H = Int(cell + labelH + 2 * pad)
    let sheet = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: W, pixelsHigh: H, bitsPerSample: 8, samplesPerPixel: 4,
                                 hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: sheet)
    rgb(0xFC, 0xF7, 0xF7).setFill(); NSRect(x: 0, y: 0, width: W, height: H).fill()
    for (k, (id, name, img)) in all.enumerated() {
        let x = pad + CGFloat(k) * (cell + small + 3 * pad)
        img?.draw(in: NSRect(x: x, y: labelH + pad, width: cell, height: cell))
        // Dock-Größe zur Kontrolle der Lesbarkeit
        img?.draw(in: NSRect(x: x + cell + pad, y: labelH + pad, width: small, height: small))
        img?.draw(in: NSRect(x: x + cell + pad + 16, y: labelH + pad + small + 20, width: 32, height: 32))
        let a = NSAttributedString(string: "\(id) – \(name)", attributes: [.font: NSFont.systemFont(ofSize: 24, weight: .semibold), .foregroundColor: ink])
        a.draw(at: NSPoint(x: x + (cell - a.size().width) / 2, y: pad + 12))
    }
    NSGraphicsContext.restoreGraphicsState()
    try! sheet.representation(using: .png, properties: [:])!.write(to: outDir.appendingPathComponent("mix-overview.png"))
}

// Entwürfe G: wenige große Formen, auch bei 16–32 px lesbar
func bold(_ s: String, _ size: CGFloat, _ c: NSColor, center p: NSPoint, kern: CGFloat = 0, scaleY: CGFloat = 1) {
    let f = NSFont.systemFont(ofSize: size, weight: .black)
    let a = NSAttributedString(string: s, attributes: [.font: f, .foregroundColor: c, .kern: kern])
    let sz = a.size()
    let cg = NSGraphicsContext.current!.cgContext
    cg.saveGState()
    cg.translateBy(x: p.x, y: p.y); cg.scaleBy(x: 1, y: scaleY)
    a.draw(at: NSPoint(x: -sz.width / 2, y: -sz.height / 2))
    cg.restoreGState()
}
func tri(_ a: NSPoint, _ b: NSPoint, _ c: NSPoint, _ col: NSColor) {
    let t = NSBezierPath(); t.move(to: a); t.line(to: b); t.line(to: c); t.close(); col.setFill(); t.fill()
}

var gs: [(String, String, NSBitmapImageRep)] = []
// G1 – großes Dokument mit PDF, dicke Keile oben/unten drücken es zusammen
gs.append(("G1", "Big PDF, bold wedges", render { cg in
    let r = NSRect(x: 262, y: 300, width: 500, height: 424)
    shadowed(cg, 24, 0.3) { white.setFill(); page(r, ear: 120).fill() }
    rgb(245, 200, 195).setFill(); earTri(r, ear: 120).fill()
    bold("PDF", 190, top, center: NSPoint(x: 505, y: 540))
    tri(NSPoint(x: 392, y: 140), NSPoint(x: 632, y: 140), NSPoint(x: 512, y: 270), white)
    tri(NSPoint(x: 392, y: 884), NSPoint(x: 632, y: 884), NSPoint(x: 512, y: 754), white)
}))
// G2 – große Schrift „PDF“, von oben und unten flachgedrückt
gs.append(("G2", "Squashed letters", render { _ in
    bold("PDF", 330, white, center: NSPoint(x: 512, y: 522), kern: -8, scaleY: 0.62)
    tri(NSPoint(x: 412, y: 160), NSPoint(x: 612, y: 160), NSPoint(x: 512, y: 300), white)
    tri(NSPoint(x: 412, y: 864), NSPoint(x: 612, y: 864), NSPoint(x: 512, y: 724), white)
}))
// G3 – hohe Seite (blass) und flachgepresste Seite (kräftig) nebeneinander
gs.append(("G3", "Tall page to flat page", render { cg in
    let tall = NSRect(x: 190, y: 190, width: 290, height: 640)
    white.withAlphaComponent(0.35).setFill(); page(tall, ear: 90).fill()
    let flat = NSRect(x: 560, y: 560, width: 290, height: 270)
    shadowed(cg, 22, 0.3) { white.setFill(); page(flat, ear: 80).fill() }
    rgb(245, 200, 195).setFill(); earTri(flat, ear: 80).fill()
    bold("PDF", 100, top, center: NSPoint(x: 700, y: 700))
    arrow(from: NSPoint(x: 600, y: 230), to: NSPoint(x: 600, y: 500), width: 58, head: 120, color: white)
}))
// G4 – Schraubzwinge: dicker weißer Bügel presst ein Dokument
gs.append(("G4", "Clamp", render { cg in
    let doc = NSRect(x: 330, y: 380, width: 364, height: 300)
    shadowed(cg, 22, 0.3) { white.setFill(); page(doc, ear: 90).fill() }
    rgb(245, 200, 195).setFill(); earTri(doc, ear: 90).fill()
    bold("PDF", 128, top, center: NSPoint(x: 505, y: 540))
    let frame = NSBezierPath(); frame.lineWidth = 60; frame.lineJoinStyle = .round; frame.lineCapStyle = .round
    frame.move(to: NSPoint(x: 512, y: 300)); frame.line(to: NSPoint(x: 512, y: 230)); frame.line(to: NSPoint(x: 250, y: 230))
    frame.line(to: NSPoint(x: 250, y: 830)); frame.line(to: NSPoint(x: 512, y: 830)); frame.line(to: NSPoint(x: 512, y: 760))
    shadowed(cg, 16, 0.25) { rgb(70, 18, 24).setStroke(); frame.stroke() }
    rgb(70, 18, 24).setFill()
    NSBezierPath(roundedRect: NSRect(x: 412, y: 300, width: 200, height: 56), xRadius: 14, yRadius: 14).fill()
    NSBezierPath(roundedRect: NSRect(x: 412, y: 704, width: 200, height: 56), xRadius: 14, yRadius: 14).fill()
}))
// G5 – Dokument mit großem „MB“ durchgestrichen? Nein: Dokument + großer Pfeil nach unten mit „KB“-Plakette
gs.append(("G5", "PDF with size badge", render { cg in
    let r = NSRect(x: 230, y: 180, width: 470, height: 600)
    shadowed(cg, 24, 0.3) { white.setFill(); page(r, ear: 130).fill() }
    rgb(245, 200, 195).setFill(); earTri(r, ear: 130).fill()
    bold("PDF", 175, top, center: NSPoint(x: 455, y: 420))
    let badge = NSRect(x: 530, y: 570, width: 300, height: 300)
    shadowed(cg, 22, 0.35) { rgb(70, 18, 24).setFill(); NSBezierPath(ovalIn: badge).fill() }
    arrow(from: NSPoint(x: 680, y: 615), to: NSPoint(x: 680, y: 830), width: 64, head: 118, color: white)
}))

do {
    let all = gs + mixes.filter { $0.0 == "F2" }
    let cell: CGFloat = 300, pad: CGFloat = 36, labelH: CGFloat = 60
    let sizes: [CGFloat] = [128, 64, 32, 16]
    let rowH = cell + labelH + pad
    let W = Int(pad + cell + pad + sizes.reduce(0, +) + CGFloat(sizes.count) * pad + pad)
    let H = Int(CGFloat(all.count) * rowH + pad)
    let sheet = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: W, pixelsHigh: H, bitsPerSample: 8, samplesPerPixel: 4,
                                 hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: sheet)
    NSGraphicsContext.current!.imageInterpolation = .high
    rgb(0xFC, 0xF7, 0xF7).setFill(); NSRect(x: 0, y: 0, width: W, height: H).fill()
    for (k, (id, name, rep)) in all.enumerated() {
        let img = NSImage(cgImage: rep.cgImage!, size: NSSize(width: 1024, height: 1024))
        let y = CGFloat(H) - CGFloat(k + 1) * rowH
        img.draw(in: NSRect(x: pad, y: y + labelH, width: cell, height: cell))
        var x = pad + cell + pad
        for s in sizes {
            img.draw(in: NSRect(x: x, y: y + labelH + (cell - s) / 2, width: s, height: s))
            x += s + pad
        }
        let a = NSAttributedString(string: "\(id) – \(name)", attributes: [.font: NSFont.systemFont(ofSize: 26, weight: .semibold), .foregroundColor: ink])
        a.draw(at: NSPoint(x: pad, y: y + 14))
    }
    NSGraphicsContext.restoreGraphicsState()
    try! sheet.representation(using: .png, properties: [:])!.write(to: outDir.appendingPathComponent("g-overview.png"))
    for (id, _, rep) in gs { try! rep.representation(using: .png, properties: [:])!.write(to: outDir.appendingPathComponent("icon-\(id.lowercased()).png")) }
}

// Entwürfe H: G2 mit Hydraulikpresse (Zylinder, Kolben, Pressplatten)
func boldXY(_ s: String, _ size: CGFloat, _ c: NSColor, center p: NSPoint, sx: CGFloat, sy: CGFloat) {
    let a = NSAttributedString(string: s, attributes: [.font: NSFont.systemFont(ofSize: size, weight: .black), .foregroundColor: c, .kern: -6])
    let sz = a.size()
    let cg = NSGraphicsContext.current!.cgContext
    cg.saveGState(); cg.translateBy(x: p.x, y: p.y); cg.scaleBy(x: sx, y: sy)
    a.draw(at: NSPoint(x: -sz.width / 2, y: -sz.height / 2))
    cg.restoreGState()
}
/// `drop` senkt die obere Platte (die Kolbenstange fährt entsprechend aus).
func press(_ cg: CGContext, steel: Bool, drop: CGFloat = 0) {
    let metal = steel ? [rgb(250, 246, 246), rgb(214, 204, 206), rgb(176, 164, 167)] : [rgb(96, 30, 36), rgb(70, 18, 24), rgb(52, 12, 18)]
    func part(_ r: NSRect, _ rad: CGFloat) {
        let p = NSBezierPath(roundedRect: r, xRadius: rad, yRadius: rad)
        shadowed(cg, 14, 0.28) { metal[1].setFill(); p.fill() }
        NSGradient(colors: metal)!.draw(in: p, angle: 90)
    }
    // oben: Hydraulikzylinder, Kolbenstange, Pressplatte
    part(NSRect(x: 472, y: 200, width: 80, height: 100 + drop), 10)
    part(NSRect(x: 392, y: 118, width: 240, height: 92), 22)
    part(NSRect(x: 214, y: 292 + drop, width: 596, height: 74), 20)
    // unten: Pressplatte und Sockel
    part(NSRect(x: 214, y: 660, width: 596, height: 74), 20)
    part(NSRect(x: 300, y: 726, width: 424, height: 96), 22)
}
/// Bewegungslinien über der oberen Platte (Platte fährt nach unten).
func motion(_ cg: CGContext, plateTop: CGFloat) {
    cg.saveGState()
    cg.setLineCap(.round)
    cg.setStrokeColor(NSColor(white: 1, alpha: 0.85).cgColor)
    cg.setLineWidth(18)
    for (x, len) in [(262.0, 70.0), (330.0, 46.0), (694.0, 46.0), (762.0, 70.0)] as [(CGFloat, CGFloat)] {
        cg.move(to: CGPoint(x: x, y: plateTop - 26 - len))
        cg.addLine(to: CGPoint(x: x, y: plateTop - 26))
        cg.strokePath()
    }
    cg.restoreGState()
}
var hs: [(String, String, NSBitmapImageRep)] = []
hs.append(("H1", "Press, steel", render { cg in
    press(cg, steel: true)
    boldXY("PDF", 320, white, center: NSPoint(x: 512, y: 513), sx: 1.16, sy: 0.54)
}))
hs.append(("H2", "Press, dark", render { cg in
    press(cg, steel: false)
    boldXY("PDF", 320, white, center: NSPoint(x: 512, y: 513), sx: 1.16, sy: 0.54)
}))
// H3 – wie Compressed JPG (Entwurf Q6): Schrift ungestaucht, Platte fährt herunter
hs.append(("H3", "Pressing, motion lines", render { cg in
    press(cg, steel: false, drop: 30)
    motion(cg, plateTop: 292 + 30)
    motion(cg, plateTop: 292 + 30 - 70)
    boldXY("PDF", 352, white, center: NSPoint(x: 512, y: 517), sx: 1.0, sy: 1.0)
}))
do {
    let all = hs + gs.filter { $0.0 == "G2" }
    let cell: CGFloat = 300, pad: CGFloat = 36, labelH: CGFloat = 60
    let sizes: [CGFloat] = [128, 64, 32, 16]
    let rowH = cell + labelH + pad
    let W = Int(pad + cell + pad + sizes.reduce(0, +) + CGFloat(sizes.count) * pad + pad)
    let H = Int(CGFloat(all.count) * rowH + pad)
    let sheet = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: W, pixelsHigh: H, bitsPerSample: 8, samplesPerPixel: 4,
                                 hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: sheet)
    NSGraphicsContext.current!.imageInterpolation = .high
    rgb(0xFC, 0xF7, 0xF7).setFill(); NSRect(x: 0, y: 0, width: W, height: H).fill()
    for (k, (id, name, rep)) in all.enumerated() {
        let img = NSImage(cgImage: rep.cgImage!, size: NSSize(width: 1024, height: 1024))
        let y = CGFloat(H) - CGFloat(k + 1) * rowH
        img.draw(in: NSRect(x: pad, y: y + labelH, width: cell, height: cell))
        var x = pad + cell + pad
        for sz in sizes {
            img.draw(in: NSRect(x: x, y: y + labelH + (cell - sz) / 2, width: sz, height: sz))
            x += sz + pad
        }
        NSAttributedString(string: "\(id) – \(name)", attributes: [.font: NSFont.systemFont(ofSize: 26, weight: .semibold), .foregroundColor: ink]).draw(at: NSPoint(x: pad, y: y + 14))
    }
    NSGraphicsContext.restoreGraphicsState()
    try! sheet.representation(using: .png, properties: [:])!.write(to: outDir.appendingPathComponent("h-overview.png"))
    for (id, _, rep) in hs { try! rep.representation(using: .png, properties: [:])!.write(to: outDir.appendingPathComponent("icon-\(id.lowercased()).png")) }
}

if assetsMode, let f2 = hs.first(where: { $0.0 == "H3" })?.2 {
    let assets = root.appendingPathComponent("assets")
    try! f2.representation(using: .png, properties: [:])!.write(to: assets.appendingPathComponent("icon.png"))
    // 256 px für Fenster, Website und Menüs
    let small = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 256, pixelsHigh: 256, bitsPerSample: 8, samplesPerPixel: 4,
                                 hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: small)
    NSGraphicsContext.current!.imageInterpolation = .high
    NSImage(cgImage: f2.cgImage!, size: NSSize(width: 1024, height: 1024)).draw(in: NSRect(x: 0, y: 0, width: 256, height: 256))
    NSGraphicsContext.restoreGraphicsState()
    try! small.representation(using: .png, properties: [:])!.write(to: assets.appendingPathComponent("icon-256.png"))
    print(assets.appendingPathComponent("icon.png").path)
    exit(0)
}

// Einzelbilder
for (id, _, rep) in icons {
    try! rep.representation(using: .png, properties: [:])!.write(to: outDir.appendingPathComponent("icon-\(id.lowercased()).png"))
}
// Übersicht: aktuelles Icon + Entwürfe
let current = NSImage(contentsOf: root.appendingPathComponent("assets/icon.png"))
let all: [(String, String, NSImage?)] = [("Now", "Current icon", current)] + icons.map { ($0.0, $0.1, NSImage(cgImage: $0.2.cgImage!, size: NSSize(width: 1024, height: 1024))) }
let cell: CGFloat = 340, pad: CGFloat = 30, labelH: CGFloat = 70
let W = Int(CGFloat(all.count) * (cell + pad) + pad), H = Int(cell + labelH + 2 * pad)
let sheet = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: W, pixelsHigh: H, bitsPerSample: 8, samplesPerPixel: 4,
                             hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: sheet)
rgb(0xFC, 0xF7, 0xF7).setFill(); NSRect(x: 0, y: 0, width: W, height: H).fill()
for (k, (id, name, img)) in all.enumerated() {
    let x = pad + CGFloat(k) * (cell + pad)
    img?.draw(in: NSRect(x: x, y: labelH + pad, width: cell, height: cell))
    let a = NSAttributedString(string: "\(id) – \(name)", attributes: [.font: NSFont.systemFont(ofSize: 24, weight: .semibold), .foregroundColor: ink])
    a.draw(at: NSPoint(x: x + (cell - a.size().width) / 2, y: pad + 12))
}
NSGraphicsContext.restoreGraphicsState()
try! sheet.representation(using: .png, properties: [:])!.write(to: outDir.appendingPathComponent("overview.png"))
print(outDir.appendingPathComponent("overview.png").path)
