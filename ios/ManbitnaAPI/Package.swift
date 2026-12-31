// swift-tools-version: 6.0
// Feature 017 (research R3): one generated client module per feature contract.
// The contracts are copied from specs/*/contracts/openapi.yaml by sync-contracts.sh.
import PackageDescription

let modules = ["Workspace001", "Students002", "Scheduling003", "Attendance004", "Inbox005", "Demo010", "Tuition006", "Home012", "Inventory021", "Directories018", "Suggestions030", "Conversations031", "Progress029", "ExtraSessions039", "Presence038", "Behaviour040", "Notifications037", "NotificationCenter041", "Spotlight044", "Activities047", "PupilAbsences059", "Reading060", "Changes064"]

let package = Package(
    name: "ManbitnaAPI",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: modules.map { .library(name: $0, targets: [$0]) },
    dependencies: [
        .package(url: "https://github.com/apple/swift-openapi-generator", from: "1.14.0"),
        .package(url: "https://github.com/apple/swift-openapi-runtime", from: "1.13.0"),
        .package(url: "https://github.com/apple/swift-openapi-urlsession", from: "1.4.0"),
    ],
    targets: modules.map { name in
        .target(
            name: name,
            dependencies: [
                .product(name: "OpenAPIRuntime", package: "swift-openapi-runtime"),
                .product(name: "OpenAPIURLSession", package: "swift-openapi-urlsession"),
            ],
            swiftSettings: [.unsafeFlags(["-Osize"], .when(configuration: .release))],
            plugins: [.plugin(name: "OpenAPIGenerator", package: "swift-openapi-generator")]
        )
    }
)
