import SwiftUI

// SwiftUI's interface imports framework overlays (and their Clang modules)
// beyond the Foundation chain, and @State expands through the SwiftUI macro
// plugin - provided on every executor by the clean-room server.
public struct HelloView: View {
    @State private var counter = 0

    public init() {}

    public var body: some View {
        Text("Hello")
    }
}
