import YarixAmpCore
import Foundation
import NaturalLanguage

/// Multi-source radio directory fetchers (Radio Browser, SomaFM, Icecast/Xiph yp.xml, Custom M3U/PLS URL)
/// that populate LibraryDatabase for instant local search, filtering, and sorting.
public enum RadioProviders {
    /// Parses comma-separated preferred languages from Preferences (e.g. "russian, english").
    public static func parsePreferredLanguages(_ raw: String) -> [String] {
        raw.split(separator: ",")
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() }
            .filter { !$0.isEmpty }
    }

    /// Enabled providers according to current Preferences.
    @MainActor
    public static func enabledProviders(state: AppState = PersistenceManager.shared.state) -> [RadioProviderID] {
        var list: [RadioProviderID] = []
        if state.radioEnableRadioBrowser { list.append(.radiobrowser) }
        if state.radioEnableSomaFM { list.append(.somafm) }
        if state.radioEnableIcecast { list.append(.icecast) }
        if !state.radioCustomURL.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { list.append(.custom) }
        return list
    }

    public struct SyncSummary {
        public let synced: [RadioProviderID]
        public let errors: [RadioProviderID: String]
    }

    /// Syncs enabled providers whose SQLite cache is older than `maxAgeHours` (or all when `force == true`).
    public static func sync(
        providers: [RadioProviderID],
        customURL: String,
        limit: Int,
        maxAgeHours: Int,
        force: Bool,
        database: LibraryDatabase = .shared
    ) async -> SyncSummary {
        var synced: [RadioProviderID] = []
        var errors: [RadioProviderID: String] = [:]
        let now = Date()

        for provider in providers where force || maxAgeHours > 0 {
            // Icecast lists saved before languages were guessed (0.15) are fetched again once
            let unguessed = provider == .icecast && !database.hasLanguages(forProvider: provider.rawValue)
            if !force, !unguessed, let meta = database.sourceMeta(for: provider.rawValue), meta.stationCount > 0 {
                let fresh = now.timeIntervalSince(meta.updatedAt) < Double(maxAgeHours) * 3600
                if fresh { continue }
            }
            do {
                let stations = try await fetch(provider: provider, customURL: customURL, limit: limit)
                database.replaceStations(stations, forProvider: provider.rawValue, updatedAt: Date())
                synced.append(provider)
            } catch {
                database.recordSourceError(error.localizedDescription, forProvider: provider.rawValue)
                errors[provider] = error.localizedDescription
            }
        }
        return SyncSummary(synced: synced, errors: errors)
    }

    public static func fetch(provider: RadioProviderID, customURL: String = "", limit: Int) async throws -> [RadioStation] {
        guard !YarixAmpNetwork.isOffline else { throw YarixAmpNetwork.offlineError }
        guard let json = yarixamp_stations(provider.rawValue, customURL, nil, 0, max(0, limit)).copiedData()
        else { throw URLError(.badURL) }
        var failure: Error = URLError(.badURL)
        for url in try JSONDecoder().decode([URL].self, from: json) {
            try Task.checkCancellation()
            guard !YarixAmpNetwork.isOffline else { throw YarixAmpNetwork.offlineError }
            do {
                let data = try await fetchData(url, timeout: provider == .icecast ? 30 : 15)
                return try parse(provider, data, url.absoluteString, limit)
            } catch { failure = error }
        }
        throw failure
    }

    private static func fetchData(_ url: URL, timeout: TimeInterval) async throws -> Data {
        var request = URLRequest(url: url)
        request.timeoutInterval = timeout
        request.setValue(AppConstants.App.apiUserAgent, forHTTPHeaderField: "User-Agent")
        let (data, response) = try await YarixAmpNetwork.data(for: request, limit: YarixAmpNetwork.maxReplyBytes)
        if let http = response as? HTTPURLResponse, http.statusCode != 200 {
            throw URLError(.badServerResponse)
        }
        return data
    }

    private static func parse(_ provider: RadioProviderID, _ data: Data, _ url: String, _ limit: Int) throws -> [RadioStation] {
        let result = data.withUnsafeBytes {
            yarixamp_stations(provider.rawValue, url, $0.bindMemory(to: UInt8.self).baseAddress, $0.count, max(0, limit))
        }
        guard let json = result.copiedData() else { throw URLError(.cannotParseResponse) }
        var stations = try JSONDecoder().decode([RadioStation].self, from: json)
        if provider == .icecast {
            let recognizer = NLLanguageRecognizer()
            for i in stations.indices {
                stations[i].language = guessedLanguage(name: stations[i].name, genre: stations[i].tags, recognizer: recognizer)
            }
        }
        return stations
    }

    static func parseSomaFMJSON(_ data: Data) throws -> [RadioStation] {
        try parse(.somafm, data, "https://example.invalid/", 50000)
    }

    static func parseIcecastXML(_ data: Data, limit: Int) -> [RadioStation] {
        (try? parse(.icecast, data, "https://example.invalid/", limit)) ?? []
    }

    static func parseCustomPlaylist(_ data: Data, sourceURL: URL) -> [RadioStation] {
        (try? parse(.custom, data, sourceURL.absoluteString, 50000)) ?? []
    }

    /// Least confidence for a guessed station language; below it the station has none (0.6 let placeholder names such
    /// as "Genre1" or "Unspecified name" through as French and English, measured on dir.xiph.org's 5000 stations)
    static let languageConfidence = 0.8

    /// The language a station's name is written in, as Radio Browser names languages ("russian", "korean"), or "" when
    /// unsure. Icecast's directory reports none: the name tells the name's language, not always the broadcast's. The
    /// genre helps only when it isn't plain ASCII: "Pop", "Rock", "Various" are the same everywhere and pull to English
    static func guessedLanguage(name: String, genre: String, recognizer: NLLanguageRecognizer = NLLanguageRecognizer()) -> String {
        // A station that names its language ("KissFM RUSSIAN BEATS") says more than how its name is written
        let named = namedLanguages("\(name) \(genre)")
        if !named.isEmpty { return named.joined(separator: ",") }
        recognizer.reset()
        recognizer.processString(genre.unicodeScalars.allSatisfy(\.isASCII) ? name : "\(name). \(genre)")
        guard let (language, confidence) = recognizer.languageHypotheses(withMaximum: 1).first,
              confidence >= languageConfidence else { return "" }
        return Locale(identifier: "en").localizedString(forLanguageCode: language.rawValue)?.lowercased() ?? ""
    }

    /// Language names that are music or plain words in station names: Latin music, gothic rock, "El Tigre", Caribbean
    static let notLanguageWords: Set<String> = ["latin", "gothic", "tigre", "carib"]

    /// Every language macOS knows by its one-word English name, as Radio Browser names them ("russian", "korean")
    static let languageNames: Set<String> = {
        let english = Locale(identifier: "en")
        return Set(Locale.LanguageCode.isoLanguageCodes.compactMap { code -> String? in
            guard let name = english.localizedString(forLanguageCode: code.identifier)?.lowercased(), name.count >= 4,
                  name.allSatisfy(\.isLetter) else { return nil }
            return name
        }).subtracting(notLanguageWords)
    }()

    /// The languages a text names, in order ("Malayalam English Christian Radio": malayalam, english)
    static func namedLanguages(_ text: String) -> [String] {
        var seen: Set<String> = []
        return text.lowercased().split(whereSeparator: { !$0.isLetter }).map(String.init)
            .filter { languageNames.contains($0) && seen.insert($0).inserted }
    }
}
