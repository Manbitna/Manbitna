import Foundation

/// 044 FR-014: a register opened from Spotlight for one pupil and a mark («غياب مريم أمس»). It highlights the pupil
/// and suggests the mark; only the person's tap records it, so nothing here writes.
enum RegisterSuggestion: Equatable {
    case suggest(name: String)
    case already(name: String)
    /// The register no longer takes marks: the row's correction (with its reason) is the way.
    case submitted(name: String)

    var name: String {
        switch self {
        case .suggest(let name), .already(let name), .submitted(let name): name
        }
    }

    /// Nil when the route asked for nothing, the pupil is not on this register, or the mark is not one Spotlight suggests.
    static func of(
        prefill: [String: String], names: [String: String], marks: [String: RegisterMark], canWrite: Bool, submitted: Bool
    ) -> (studentId: String, suggestion: RegisterSuggestion)? {
        guard let id = prefill["student"], let name = names[id], RegisterMark(rawValue: prefill["mark"] ?? "") == .absent else {
            return nil
        }
        if marks[id] == .absent { return (id, .already(name: name)) }
        if canWrite { return (id, .suggest(name: name)) }
        return submitted ? (id, .submitted(name: name)) : nil
    }
}
