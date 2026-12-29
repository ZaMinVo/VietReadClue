// Tạo lại dữ liệu thử (chữ tự viết, không có dữ liệu thật): swift make_fixtures.swift .
import AppKit

let out = URL(fileURLWithPath: CommandLine.arguments[1])
let story = "Bà Tư dậy từ sớm để ra chợ. Trời còn mờ sương, con đường làng vắng người. Bà mua một bó rau muống và ít cá đồng. Về đến nhà, bà nhóm bếp nấu canh chua cho cả nhà."
// Cách chữ TCVN3 hiện ra khi phông cũ bị đọc như Latin-1.
let tcvn3 = "Bµ T\u{AD} dËy tõ sím ®Ó ra chî. Trêi cßn mê s\u{AD}¬ng, con ®\u{AD}êng lµng v¾ng ng\u{AD}êi. Bµ mua mét bã rau muèng vµ Ýt c¸ ®ång."

func draw(_ text: String, in rect: CGRect, _ context: CGContext) {
    let graphics = NSGraphicsContext(cgContext: context, flipped: false)
    NSGraphicsContext.current = graphics
    NSAttributedString(string: text, attributes: [
        .font: NSFont(name: "Times New Roman", size: 16)!, .foregroundColor: NSColor.black,
    ]).draw(with: rect, options: .usesLineFragmentOrigin)
}

func bitmap() -> CGImage {
    let context = CGContext(data: nil, width: 1000, height: 500, bitsPerComponent: 8, bytesPerRow: 0,
        space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
    context.setFillColor(.white)
    context.fill(CGRect(x: 0, y: 0, width: 1000, height: 500))
    context.scaleBy(x: 2, y: 2)
    draw(story, in: CGRect(x: 30, y: 30, width: 440, height: 190), context)
    return context.makeImage()!
}

func pdf(_ name: String, password: String? = nil, _ body: (CGContext) -> Void) {
    var box = CGRect(x: 0, y: 0, width: 420, height: 300)
    var info: [CFString: Any] = [:]
    if let password {
        info[kCGPDFContextUserPassword] = password
        info[kCGPDFContextOwnerPassword] = password + "-chu"
    }
    let context = CGContext(out.appendingPathComponent(name) as CFURL, mediaBox: &box, info as CFDictionary)!
    context.beginPDFPage(nil)
    body(context)
    context.endPDFPage()
    context.closePDF()
}

let page = CGRect(x: 30, y: 30, width: 360, height: 240)
pdf("chu.pdf") { draw(story, in: page, $0) }
pdf("khoa.pdf", password: "bimat") { draw(story, in: page, $0) }
pdf("phong-cu.pdf") { draw(tcvn3, in: page, $0) }
pdf("anh-quet.pdf") { $0.draw(bitmap(), in: CGRect(x: 0, y: 45, width: 420, height: 210)) }
let rep = NSBitmapImageRep(cgImage: bitmap())
try rep.representation(using: .png, properties: [:])!.write(to: out.appendingPathComponent("trang.png"))
try rep.representation(using: .jpeg, properties: [.compressionFactor: 0.8])!.write(to: out.appendingPathComponent("trang.jpg"))
