import SwiftUI

// SwiftUI's interface imports framework overlays (and their Clang modules)
// beyond the Foundation chain, and @State expands through the SwiftUI macro
// plugin - which must be provided by a clean-room server on Linux executors.
public struct HelloView: View {
    @State private var counter = 0

    public init() {}

    public var body: some View {
        Text("Hello")
    }
}
