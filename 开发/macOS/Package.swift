// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Slip",
    platforms: [.macOS(.v14)],
    targets: [
        .target(name: "SlipCore", linkerSettings: [.linkedLibrary("sqlite3")]),
        .executableTarget(name: "Slip", dependencies: ["SlipCore"]),
        .testTarget(name: "SlipUITests", dependencies: ["Slip", "SlipCore"]),
        .testTarget(name: "SlipCoreTests", dependencies: ["SlipCore"]),
    ]
)
