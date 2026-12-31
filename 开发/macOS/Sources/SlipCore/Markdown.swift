import Foundation

package struct Token: Equatable {
    package let range: NSRange
    package let value: String
}

package struct Markdown {
    // All spans use UTF-16 offsets, the same units as NSTextStorage.
    package let source: String
    package private(set) var tags: [Token] = []
    package private(set) var images: [Token] = []
    package private(set) var blocks: [NSRange] = []
    private var code: [NSRange] = []
    private var protected = IndexSet()
    private static let block = try! NSRegularExpression(
        pattern:
            #"(?m)^ {0,3}(?:> ?)*(```+|~{3,})[^\n]*(?:\n(?s:.*?)(?:^ {0,3}(?:> ?)*\1[~`]*[ \t]*\r?$|\z)|\z)|^(?:    |\t)[^\n]*"#
    )
    private static let inline = try! NSRegularExpression(
        pattern:
            #"(?<!`)(`+)(?!`)(?s:.+?)(?<!`)\1(?!`)|!?\[(?:[^\[\]\n]|\[[^\]]*\])*\](?:\((?:[^()\n]|\([^)]*\))*\)|\[[^\]]*\])|<[^>\s]+>|(?m:^\s*\[[^\]]+\]:[^\n]*)"#
    )
    private static let photo = try! NSRegularExpression(
        pattern: #"!\[[^\]\n]*\]\(slip:([0-9]+)\)|\[slip:([0-9]+)\]"#)
    private static let tag = try! NSRegularExpression(pattern: #"#([\p{L}\p{N}_/-]+)"#)
    private static let partial = try! NSRegularExpression(pattern: #"#([\p{L}\p{N}_/-]*)\z"#)

    package init(_ source: String) {
        self.source = source
        let text = source as NSString
        let full = NSRange(location: 0, length: text.length)
        for regex in [Self.block, Self.inline] {
            for match in regex.matches(in: source, range: full) {
                let span = match.range
                if protected.contains(span.location) { continue }
                protected.insert(integersIn: span.location..<NSMaxRange(span))
                if regex === Self.block { blocks.append(span) }
                if regex === Self.block || text.character(at: span.location) == 96 {
                    code.append(span)
                }
            }
        }
        for m in Self.photo.matches(in: source, range: full) {
            let normal = m.range(at: 1).location != NSNotFound
            if normal
                ? code.contains(where: { NSLocationInRange(m.range.location, $0) })
                : protected.contains(m.range.location)
            {
                continue
            }
            let id = text.substring(with: m.range(at: normal ? 1 : 2))
            if Int64(id) != nil { images.append(Token(range: m.range, value: id)) }
        }
        for match in Self.tag.matches(in: source, range: full) where allowed(match.range.location) {
            var span = match.range
            // An emphasised tag may have closing underscores. They belong to
            // Markdown, while underscores inside the tag are part of its name.
            for width in [2, 1] where span.location >= width && span.length > width + 1 {
                let marks = String(repeating: "_", count: width)
                if text.substring(with: NSRange(location: span.location - width, length: width)) == marks,
                    text.substring(with: span).hasSuffix(marks)
                {
                    span.length -= width
                    break
                }
            }
            let name = String(text.substring(with: span).dropFirst())
            if Self.valid(name) { tags.append(Token(range: span, value: name)) }
        }
    }

    private func allowed(_ i: Int) -> Bool {
        guard !protected.contains(i) else { return false }
        if i == 0 || protected.contains(i - 1) { return true }
        let str = source as NSString
        let ch = str.substring(with: NSRange(location: i - 1, length: 1))
        if ch.first?.isWhitespace == true || "（(，。、！？".contains(ch) { return true }
        if "*_~".contains(ch) {
            let before = str.substring(to: i)
            let after = str.substring(from: i)
            return after.contains(ch) && !before.hasSuffix("\\\(ch)")
        }
        return false
    }

    package static func valid(_ name: String) -> Bool {
        !name.isEmpty && !name.hasPrefix("/") && !name.hasSuffix("/") && !name.contains("//")
            && name.range(of: #"[^\p{L}\p{N}_/-]"#, options: .regularExpression) == nil
    }

    package func completion(at cursor: Int) -> Token? {
        guard cursor >= 0, cursor <= source.utf16.count,
            let m = Self.partial.firstMatch(in: source, range: NSRange(location: 0, length: cursor)),
            allowed(m.range.location)
        else { return nil }
        return Token(range: m.range, value: (source as NSString).substring(with: m.range(at: 1)))
    }

    package var hierarchy: Set<String> {
        var result = Set<String>()
        for tag in tags {
            var path = ""
            for component in tag.value.split(separator: "/") {
                path += (path.isEmpty ? "" : "/") + component
                result.insert(path)
            }
        }
        return result
    }

    package static func rename(_ path: String, from: String, to: String) -> String {
        path == from || path.hasPrefix(from + "/") ? to + path.dropFirst(from.count) : path
    }

    package func renamed(from: String, to: String) -> String {
        let output = NSMutableString(string: source)
        for tag in tags.reversed() {
            output.replaceCharacters(in: tag.range, with: "#" + Self.rename(tag.value, from: from, to: to))
        }
        return output as String
    }
}
