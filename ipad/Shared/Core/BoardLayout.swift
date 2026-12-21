// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// Where every key sits. Pure geometry: the keyboard, the app's previews and
// the tests all get their rectangles from here.

import Foundation
import CoreGraphics

struct KeyboardEnvironment: Equatable {
    var isPad = false
    var landscape = false
    /// The system wants a globe key drawn (it draws its own on some devices).
    var needsGlobe = true
    /// More than one board is in use, so the board key has somewhere to go.
    var multipleBoards = false
    /// The editor shows every key of the board and none of the optional rows.
    var editing = false
}

enum KeySource: Equatable {
    case board(row: Int, index: Int)
    case numberRow(Int)
    case arrowRow(Int)
}

struct PlacedKey: Equatable {
    var key: BoardKey
    var source: KeySource
    var row: Int
    /// The whole cell, gaps included; touches are matched against it.
    var slot: CGRect
    /// The drawn cap.
    var cap: CGRect
}

struct BoardMetrics: Equatable {
    var rowHeight: CGFloat
    var hGap: CGFloat
    var vGap: CGFloat
    var radius: CGFloat
    var edge: CGFloat
    var large: Bool
}

struct BoardLayout: Equatable {
    var keys: [PlacedKey] = []
    var rowCount = 0
    var size = CGSize.zero
    var metrics = BoardMetrics(rowHeight: 54, hGap: 6, vGap: 10, radius: 5, edge: 3, large: false)
    /// The spare strip of a one-handed keyboard; a tap moves the keys to the other side.
    var handle: CGRect?
    var handleOnLeft = false

    static let oneHandedShare: CGFloat = 0.84

    static func metrics(width: CGFloat, options: Options, env: KeyboardEnvironment) -> BoardMetrics {
        let large = env.isPad && width >= 600
        let base: CGFloat
        if large {
            base = env.landscape ? 78 : 64
        } else {
            base = env.landscape ? 40 : 54
        }
        let hGap = CGFloat(options.gap) * (large ? 1.6 : 1)
        let vGap = large ? hGap + 2 : (env.landscape ? hGap : hGap + 4)
        return BoardMetrics(rowHeight: (base * CGFloat(options.height)).rounded(),
                            hGap: hGap, vGap: vGap, radius: large ? 7 : 5, edge: 3, large: large)
    }

    static func numberRow(for board: Board) -> [BoardKey] {
        let digits = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"]
        let swipes = ["!", "@", "#", "$", "%", "^", "&", "*", "(", ")"]
        let alternates: [String: [String]] = [
            "1": ["¹", "½", "⅓", "¼"], "2": ["²", "⅔"], "3": ["³", "¾"], "4": ["⁴"],
            "5": ["⁵"], "6": ["⁶"], "7": ["⁷"], "8": ["⁸"], "9": ["⁹"], "0": ["°", "⁰"]
        ]
        return digits.enumerated().map { index, digit in
            var key = BoardKey(everywhere: digit, customLayers: board.layers)
            key.swipe = [Layer.letters: swipes[index]]
            key.alternates[Layer.letters] = alternates[digit]
            return key
        }
    }

    static func arrowRow() -> [BoardKey] {
        [.wordLeft, .left, .up, .down, .right, .wordRight].map { BoardKey(role: $0) }
    }

    private static func isShown(_ key: BoardKey, env: KeyboardEnvironment) -> Bool {
        if env.editing { return true }
        switch key.role {
        case .globe: return env.needsGlobe
        case .board: return env.multipleBoards
        default: return true
        }
    }

    private typealias Row = [(key: BoardKey, source: KeySource)]

    private static func rows(board: Board, options: Options, env: KeyboardEnvironment) -> [Row] {
        var rows: [Row] = []
        if !env.editing, options.numberRow, board.numberRow {
            rows.append(numberRow(for: board).enumerated().map { ($0.element, .numberRow($0.offset)) })
        }
        for (rowIndex, row) in board.rows.enumerated() {
            let shown: Row = row.enumerated().compactMap { index, key in
                isShown(key, env: env) ? (key, .board(row: rowIndex, index: index)) : nil
            }
            if !shown.isEmpty { rows.append(shown) }
        }
        if !env.editing, options.arrowRow {
            rows.append(arrowRow().enumerated().map { ($0.element, .arrowRow($0.offset)) })
        }
        return rows
    }

    static func height(board: Board, width: CGFloat, options: Options, env: KeyboardEnvironment) -> CGFloat {
        let metrics = metrics(width: width, options: options, env: env)
        let count = rows(board: board, options: options, env: env).count
        return CGFloat(max(count, 1)) * metrics.rowHeight + metrics.edge * 2
    }

    static func make(board: Board, size: CGSize, options: Options, env: KeyboardEnvironment,
                     oneHanded: Options.OneHanded? = nil) -> BoardLayout {
        var layout = BoardLayout()
        layout.size = size
        let metrics = metrics(width: size.width, options: options, env: env)
        layout.metrics = metrics
        let rows = rows(board: board, options: options, env: env)
        layout.rowCount = rows.count
        guard !rows.isEmpty, size.width > 0, size.height > 0 else { return layout }

        // The widest row of the board sets the size of one key unit.
        let units = max(board.rows.map { row in row.reduce(0.0) { $0 + $1.width } }.max() ?? 10, 1)

        var area = CGRect(x: metrics.hGap / 2, y: metrics.edge,
                          width: size.width - metrics.hGap, height: size.height - metrics.edge * 2)
        let side = oneHanded ?? options.oneHanded
        if side != .off, !env.isPad, !env.landscape, !env.editing {
            let narrow = (size.width * oneHandedShare).rounded()
            let spare = size.width - narrow
            if side == .left {
                area = CGRect(x: metrics.hGap / 2, y: area.minY, width: narrow - metrics.hGap, height: area.height)
                layout.handle = CGRect(x: narrow, y: 0, width: spare, height: size.height)
                layout.handleOnLeft = false
            } else {
                area = CGRect(x: spare + metrics.hGap / 2, y: area.minY, width: narrow - metrics.hGap, height: area.height)
                layout.handle = CGRect(x: 0, y: 0, width: spare, height: size.height)
                layout.handleOnLeft = true
            }
        }
        let unit = area.width / CGFloat(units)
        let rowHeight = area.height / CGFloat(rows.count)
        let split = options.split && metrics.large && size.width >= 700 && !env.editing
        let splitScale = min(0.62, 310 / (area.width / 2))

        for (rowIndex, row) in rows.enumerated() {
            let y = area.minY + CGFloat(rowIndex) * rowHeight
            var widths = row.map { CGFloat($0.key.width) }
            let fillsRow: Bool
            if case .board = row[0].source { fillsRow = false } else { fillsRow = true }
            if fillsRow {
                widths = widths.map { _ in CGFloat(units) / CGFloat(row.count) }
            }
            var total = widths.reduce(0, +)
            let spaces = row.indices.filter { row[$0].key.role == .space }
            if !spaces.isEmpty, total < CGFloat(units) {
                let extra = (CGFloat(units) - total) / CGFloat(spaces.count)
                for index in spaces { widths[index] += extra }
                total = CGFloat(units)
            }
            // A row wider than the board (possible only through odd widths) is squeezed to fit.
            let scale = total > CGFloat(units) ? CGFloat(units) / total : 1
            var x = area.minX + (area.width - total * scale * unit) / 2
            for (index, item) in row.enumerated() {
                let width = widths[index] * scale * unit
                let slot = CGRect(x: x, y: y, width: width, height: rowHeight)
                x += width
                var parts: [CGRect] = [slot]
                if split {
                    let middle = area.midX
                    let left: (CGFloat) -> CGFloat = { area.minX + ($0 - area.minX) * splitScale }
                    let right: (CGFloat) -> CGFloat = { area.maxX - (area.maxX - $0) * splitScale }
                    if item.key.role == .space, slot.minX < middle - 1, slot.maxX > middle + 1 {
                        // Each half of the space bar stays wide enough for a thumb;
                        // a short half grows into the empty middle.
                        let least = min(1.6 * unit * splitScale, area.width * 0.2)
                        let leftWidth = max(left(middle) - left(slot.minX), least)
                        let rightWidth = max(right(slot.maxX) - right(middle), least)
                        parts = [
                            CGRect(x: left(slot.minX), y: y, width: leftWidth, height: rowHeight),
                            CGRect(x: right(slot.maxX) - rightWidth, y: y, width: rightWidth, height: rowHeight)
                        ]
                    } else if slot.midX <= middle {
                        parts = [CGRect(x: left(slot.minX), y: y, width: slot.width * splitScale, height: rowHeight)]
                    } else {
                        parts = [CGRect(x: right(slot.minX), y: y, width: slot.width * splitScale, height: rowHeight)]
                    }
                }
                for part in parts {
                    let cap = part.insetBy(dx: min(metrics.hGap / 2, part.width / 4),
                                           dy: min(metrics.vGap / 2, part.height / 4))
                    layout.keys.append(PlacedKey(key: item.key, source: item.source, row: rowIndex, slot: part, cap: cap))
                }
            }
        }
        return layout
    }

    /// The key under a touch. A touch beside a row's last key still reaches it,
    /// as long as it is not far off.
    func index(at point: CGPoint) -> Int? {
        guard !keys.isEmpty else { return nil }
        if let handle, handle.contains(point) { return nil }
        var row = keys[0].row
        var best = CGFloat.greatestFiniteMagnitude
        for key in keys {
            let distance = point.y < key.slot.minY ? key.slot.minY - point.y
                : (point.y > key.slot.maxY ? point.y - key.slot.maxY : 0)
            if distance < best {
                best = distance
                row = key.row
            }
        }
        var found: Int?
        best = CGFloat.greatestFiniteMagnitude
        for (index, key) in keys.enumerated() where key.row == row {
            let distance = point.x < key.slot.minX ? key.slot.minX - point.x
                : (point.x > key.slot.maxX ? point.x - key.slot.maxX : 0)
            if distance < best, distance <= max(key.slot.width * 0.9, 24) {
                best = distance
                found = index
            }
        }
        return found
    }

    func index(of source: KeySource) -> Int? {
        keys.firstIndex { $0.source == source }
    }
}
