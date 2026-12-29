// 10 PDF có lớp chữ: nhiều phông, căn đều, 2 bản hai cột, 2 bản nhiều trang.
import AppKit
import CoreText

let out = URL(fileURLWithPath: CommandLine.arguments[1])
let here = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
let passages = try JSONSerialization.jsonObject(
    with: Data(contentsOf: here.appendingPathComponent("corpus/passages.json"))) as! [String]
let fonts = ["TimesNewRomanPSMT", "ArialMT", "Georgia", "Verdana", "TrebuchetMS",
             "Palatino-Roman", "Helvetica", "Times-Roman", "Tahoma", "CourierNewPSMT"]
var truth: [String: String] = [:]

for index in 0..<10 {
    let columns = (index == 3 || index == 7) ? 2 : 1
    let long = index >= 8
    let text = long ? [passages[index], passages[(index + 1) % 10], passages[(index + 2) % 10],
                       passages[(index + 3) % 10]].joined(separator: "\n") : passages[index]
    let style = NSMutableParagraphStyle()
    style.alignment = index % 2 == 0 ? .justified : .left
    style.paragraphSpacing = 8
    let attributed = NSAttributedString(string: text, attributes: [
        .font: NSFont(name: fonts[index], size: long ? 15 : 13)!, .paragraphStyle: style,
    ])
    let setter = CTFramesetterCreateWithAttributedString(attributed)
    let name = String(format: "pdf%02d.pdf", index + 1)
    var box = CGRect(x: 0, y: 0, width: 595, height: 842)
    let context = CGContext(out.appendingPathComponent(name) as CFURL, mediaBox: &box, nil)!
    let width: CGFloat = columns == 2 ? 232 : 487
    var start = 0
    while start < attributed.length {
        context.beginPDFPage(nil)
        for column in 0..<columns where start < attributed.length {
            // Trang thấp cho bản hai cột để chữ thật sự chảy sang cột phải.
            let height: CGFloat = columns == 2 ? 230 : 734
            let rect = CGRect(x: 54 + CGFloat(column) * 255, y: 788 - height, width: width, height: height)
            let frame = CTFramesetterCreateFrame(
                setter, CFRange(location: start, length: 0), CGPath(rect: rect, transform: nil), nil)
            CTFrameDraw(frame, context)
            start += CTFrameGetVisibleStringRange(frame).length
        }
        context.endPDFPage()
    }
    context.closePDF()
    truth[name] = text
}
try JSONSerialization.data(withJSONObject: truth, options: [.prettyPrinted, .sortedKeys])
    .write(to: out.appendingPathComponent("truth-pdfs.json"))
