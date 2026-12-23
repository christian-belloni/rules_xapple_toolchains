import SwiftUI

// SwiftUI's interface imports framework overlays (and their Clang modules)
// beyond the Foundation chain, so the test fails when an SDK view is
// incomplete - for example a Swift overlay whose ObjC module is missing.
public struct HelloView: View {
    public init() {}

    public var body: some View {
        Text("Hello")
    }
}
