import Foundation

// Safety: tests write session.json / playlist.json via PersistenceManager. Refuse to run against the real home.
guard let testHome = ProcessInfo.processInfo.environment["YARIXAMP_TEST_HOME"],
      NSHomeDirectory() == testHome else {
    print("❌ Refusing to run: start the tests via ./build.sh test (isolated CFFIXED_USER_HOME), not directly.")
    exit(2)
}

hideTestWindows()

print("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━")
print("⚡ YarixAmp Test Runner — Verification Suite")
print("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━")

skinTests()
playlistTests()
windowTests()
audioTests()
visualizerTests()
setupTests()
interfaceTests()
pluginTests()
videoTests()
libraryTests()
snapshotTests()

for directory in ["Application Support", "Caches"] {
    let original = URL(fileURLWithPath: testHome).appendingPathComponent("Library/\(directory)/MacAmp")
    assertTrue(!FileManager.default.fileExists(atPath: original.path), "No writes to the MacAmp profile")
}

print("\nAll YarixAmp tests passed.\n")
