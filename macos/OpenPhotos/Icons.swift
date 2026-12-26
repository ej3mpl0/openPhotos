import AppKit

enum Icon {
    case home, photo, folder, paste, gallery, film, heart, heartFull, more, info
    case close, minimize, maximize, restore, prev, next, plus, minus, fit, full
    case rotate, play, pause, speaker, muted, delete, edit, crop, compare
    case skipBack, skipAhead, keyboard, slide, loop, down, check
}

enum Icons {
    static func draw(_ icon: Icon, at: CGPoint, size: CGFloat, color: NSColor) {
        let k = size / 24
        func p(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
            CGPoint(x: at.x + (x - 12) * k, y: at.y + (y - 12) * k)
        }
        let weight = min(max(1.85 * k, 1.15), 2.4)
        color.setStroke()
        color.setFill()

        func line(_ x: CGFloat, _ y: CGFloat, _ a: CGFloat, _ b: CGFloat) {
            let path = NSBezierPath()
            path.lineWidth = weight
            path.lineCapStyle = .round
            path.move(to: p(x, y))
            path.line(to: p(a, b))
            path.stroke()
        }
        func poly(_ pairs: [(CGFloat, CGFloat)], close: Bool = false) {
            guard let first = pairs.first else { return }
            let path = NSBezierPath()
            path.lineWidth = weight
            path.lineCapStyle = .round
            path.lineJoinStyle = .round
            path.move(to: p(first.0, first.1))
            for pair in pairs.dropFirst() { path.line(to: p(pair.0, pair.1)) }
            if close { path.close() }
            path.stroke()
        }
        func fill(_ pairs: [(CGFloat, CGFloat)]) {
            guard let first = pairs.first else { return }
            let path = NSBezierPath()
            path.move(to: p(first.0, first.1))
            for pair in pairs.dropFirst() { path.line(to: p(pair.0, pair.1)) }
            path.close()
            path.fill()
        }
        func circle(_ x: CGFloat, _ y: CGFloat, _ r: CGFloat) {
            let c = p(x, y)
            let path = NSBezierPath(ovalIn: CGRect(x: c.x - r * k, y: c.y - r * k, width: r * 2 * k, height: r * 2 * k))
            path.lineWidth = weight
            path.stroke()
        }
        func box(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat, _ rad: CGFloat) {
            let q = p(x, y)
            let path = NSBezierPath(roundedRect: CGRect(x: q.x, y: q.y, width: w * k, height: h * k), xRadius: rad * k, yRadius: rad * k)
            path.lineWidth = weight
            path.stroke()
        }
        func dot(_ x: CGFloat, _ y: CGFloat, _ rad: CGFloat) {
            let c = p(x, y)
            NSBezierPath(ovalIn: CGRect(x: c.x - rad * k, y: c.y - rad * k, width: rad * 2 * k, height: rad * 2 * k)).fill()
        }
        func arc(_ x: CGFloat, _ y: CGFloat, _ rad: CGFloat, _ start: CGFloat, _ end: CGFloat) {
            let path = NSBezierPath()
            path.lineWidth = weight
            path.lineCapStyle = .round
            for i in 0...16 {
                let t = (start + (end - start) * CGFloat(i) / 16) * .pi / 180
                let q = p(x + rad * cos(t), y + rad * sin(t))
                if i == 0 { path.move(to: q) } else { path.line(to: q) }
            }
            path.stroke()
        }

        switch icon {
        case .home:
            poly([(2, 11), (12, 2.8), (22, 11)])
            poly([(4.6, 9.2), (4.6, 20.7), (9.4, 20.7), (9.4, 14), (14.6, 14), (14.6, 20.7), (19.4, 20.7), (19.4, 9.2)])
        case .photo:
            box(2.5, 3.5, 19, 17, 3)
            circle(8, 9, 1.8)
            poly([(3, 17), (8, 13.5), (11, 16), (16, 10.8), (21, 16)])
        case .folder:
            poly([(2.4, 8), (2.4, 5.6), (3.8, 4.1), (9.2, 4.1), (11.5, 6.6), (19.9, 6.6), (21.6, 8.2), (21.6, 18.3), (20, 20), (4, 20), (2.4, 18.3), (2.4, 8)], close: true)
            line(2.4, 9, 21, 9)
        case .paste:
            box(8, 2.7, 8, 4.7, 1.7)
            poly([(8, 4.8), (5.5, 4.8), (4, 6.5), (4, 19.5), (5.5, 21), (18.5, 21), (20, 19.5), (20, 6.5), (18.5, 4.8), (16, 4.8)])
            line(9, 12, 15, 12)
            line(9, 16, 13, 16)
        case .gallery:
            for y: CGFloat in [3, 13.5] { for x: CGFloat in [3, 13.5] { box(x, y, 7.5, 7.5, 1.6) } }
        case .film:
            box(2, 4, 20, 16, 2)
            line(3, 15, 21, 15)
            line(8.5, 15, 8.5, 20)
            line(15.5, 15, 15.5, 20)
        case .heart, .heartFull:
            let outline: [(CGFloat, CGFloat)] = [(12, 20.8), (4, 13.3), (2.6, 11), (2.2, 8.8), (2.7, 6.5), (4, 4.9), (5.9, 3.9), (8.2, 3.8), (10.2, 4.5), (12, 6.2), (13.8, 4.5), (15.8, 3.8), (18.1, 3.9), (20, 4.9), (21.3, 6.5), (21.8, 8.8), (21.4, 11), (20, 13.3), (12, 20.8)]
            if icon == .heartFull { fill(outline) } else { poly(outline) }
        case .more:
            for x: CGFloat in [5, 12, 19] { dot(x, 12, 1.6) }
        case .info:
            circle(12, 12, 9.3); dot(12, 7.8, 1.15); line(12, 11.5, 12, 16.6)
        case .close:
            line(5.5, 5.5, 18.5, 18.5); line(18.5, 5.5, 5.5, 18.5)
        case .minimize:
            line(4, 12, 20, 12)
        case .maximize:
            box(4, 4, 16, 16, 0.8)
        case .restore:
            box(4, 7.5, 12.5, 12.5, 1)
            poly([(7.5, 7.5), (7.5, 4), (20, 4), (20, 16.5), (16.5, 16.5)])
        case .prev:
            poly([(14.8, 5), (7.8, 12), (14.8, 19)])
        case .next:
            poly([(9.2, 5), (16.2, 12), (9.2, 19)])
        case .plus:
            line(4.5, 12, 19.5, 12); line(12, 4.5, 12, 19.5)
        case .minus:
            line(4.5, 12, 19.5, 12)
        case .fit, .full:
            for a: CGFloat in [-1, 1] {
                for b: CGFloat in [-1, 1] {
                    poly([(12 + 9 * a, 12 + 4 * b), (12 + 9 * a, 12 + 9 * b), (12 + 4 * a, 12 + 9 * b)])
                }
            }
            if icon == .fit { box(6.6, 8.3, 10.8, 7.4, 0.5) }
        case .rotate:
            arc(11.6, 12, 8.8, 24, 335)
            poly([(14.6, 8.6), (20.6, 8.6), (20.6, 2.6)])
        case .play:
            fill([(6, 3.3), (21, 12), (6, 20.7)])
        case .pause:
            for x: CGFloat in [5, 14.5] {
                let q = p(x, 4)
                NSBezierPath(roundedRect: CGRect(x: q.x, y: q.y, width: 4.5 * k, height: 16 * k), xRadius: k, yRadius: k).fill()
            }
        case .speaker, .muted:
            poly([(3, 9), (6.7, 9), (12, 4.5), (12, 19.5), (6.7, 15), (3, 15), (3, 9)], close: true)
            if icon == .muted {
                line(16, 9.5, 21.5, 15); line(21.5, 9.5, 16, 15)
            } else {
                arc(12, 12, 5, -43, 43); arc(12, 12, 9, -43, 43)
            }
        case .delete:
            poly([(5, 6), (6.3, 19), (7.8, 21), (16.2, 21), (17.7, 19), (19, 6)])
            line(3, 6, 21, 6)
            poly([(9, 6), (9, 3), (15, 3), (15, 6)])
            line(10, 10, 10, 17); line(14, 10, 14, 17)
        case .edit:
            poly([(3, 21), (4, 16), (17, 3), (21, 7), (8, 20), (3, 21)])
            line(14, 6, 18, 10)
        case .crop:
            poly([(6, 2), (6, 18), (22, 18)])
            poly([(2, 6), (18, 6), (18, 22)])
        case .compare:
            box(2.8, 4.3, 18.4, 15.4, 2)
            line(12, 2, 12, 22)
            let q = p(5.1, 6.6)
            NSBezierPath(roundedRect: CGRect(x: q.x, y: q.y, width: 4.8 * k, height: 10.8 * k), xRadius: 0.6 * k, yRadius: 0.6 * k).fill()
        case .skipBack:
            arc(12, 13, 9, -90, 218)
            poly([(15.7, 0.9), (12, 4), (15.7, 7)])
        case .skipAhead:
            arc(12, 13, 9, -38, 270)
            poly([(8.3, 0.9), (12, 4), (8.3, 7)])
        case .keyboard:
            box(1.5, 5, 21, 14, 2)
            for x: CGFloat in [5, 8.5, 12, 15.5, 19] { dot(x, 9, 0.88); dot(x, 12, 0.88) }
            line(8, 15.5, 16, 15.5)
        case .slide:
            box(2, 4, 20, 14, 2)
            fill([(10, 7), (16, 11), (10, 15)])
            line(8, 21, 16, 21)
        case .loop:
            poly([(3, 11), (3, 8), (5, 6), (20, 6), (16.7, 2.7)])
            poly([(21, 13), (21, 16), (19, 18), (4, 18), (7.3, 21.3)])
            line(20, 6, 16.7, 9.3)
            line(4, 18, 7.3, 14.7)
        case .down:
            poly([(5, 9), (12, 16), (19, 9)])
        case .check:
            poly([(3.7, 12.6), (9.2, 18), (20.3, 6.5)])
        }
    }
}
