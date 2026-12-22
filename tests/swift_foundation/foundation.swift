import Foundation

// Exercises the Darwin/CoreFoundation/Combine module chain, so the test
// fails when an SDK view or framework list is incomplete.
public func timestamp() -> String {
    return ISO8601DateFormatter().string(from: Date())
}

public func countWords(in text: String) -> Int {
    return text.split(separator: " ").count
}
