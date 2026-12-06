import Foundation

// The Desk (the sorter), share links and settings (packages/contracts/photos/).

// MARK: sorter

/// `GET /api/sorter`.
public struct SorterStatus: Codable, Hashable, Sendable {
    /// shadow (only logs what it would do), active (files new uploads) or off
    public let mode: String
    public let inbox_exists: Bool?
    /// the last 80 decisions, newest first
    public let recent: [SorterDecision]
    /// photos waiting in To review
    public let review_count: Int?
    /// shadow mode only: how often the sorter agreed with where the owner put things
    public let agreement: Agreement?
    /// what the last training of the learned sorter measured (nil until trained)
    public let learned: Metrics?
    /// photos in To review the learned sorter is now sure about
    public let confident: Int?
    public let categories: [Category]
    public let temperature: Double?
    public let min_conf: Double?

    public struct Category: Codable, Hashable, Sendable, Identifiable {
        /// camera, received, screenshot, meme, document, unsure
        public let key: String
        public let folder: String
        public var id: String { key }
    }

    public struct Agreement: Codable, Hashable, Sendable {
        public let checked: Int
        public let agree: Int
        public let differences: [Difference]

        public struct Difference: Codable, Hashable, Sendable {
            public let file: String
            public let ours: String
            public let theirs: String
        }
    }

    public struct Metrics: Codable, Hashable, Sendable {
        public let photos: Int?
        public let by_hand: Int?
        public let held_out: Int?
        public let accuracy: Double?
        public let trusted_share: Double?
        public let trusted_precision: Double?
        public let thresholds: [Double]?
        /// rows: truth, columns: predicted, in `classes` order
        public let confusion: [[Int]]?
        public let classes: [String]?
        public let trained_at: Int64?
    }
}

/// One sorter decision, with the photo it is about now.
public struct SorterDecision: Codable, Hashable, Sendable {
    public let path: String
    public let category: String
    public let reason: String
    public let dest: String
    public let final_path: String?
    public let applied: Bool
    public let batch: String?
    public let at: Int64
    public let asset: UInt32?
    public let key: String?
    public let kind: String?
    public let duration_ms: Int?
    public let now_path: String?
}

/// `POST /api/sorter/plan`: a dry run of the sorter on photos or a folder.
public struct SorterPlanItem: Codable, Hashable, Sendable, Identifiable {
    public let id: UInt32
    public let category: String
    public let dest: String
    public let reason: String
    /// where it is now
    public let folder: String
    public let moves: Bool
}

/// `GET /api/sorter/review`: the To review queue with the model's view of each photo.
public struct SorterReview: Codable, Hashable, Sendable {
    public let items: [Item]
    /// the model is still loading; ask again for the scores in a moment
    public let warming: Bool

    public struct Item: Codable, Hashable, Sendable, Identifiable {
        public let id: UInt32
        public let name: String
        public let kind: String
        public let key: String?
        public let w: Int
        public let h: Int
        public let duration_ms: Int?
        public let taken_at: Int64
        public let make: String?
        public let size: Int64?
        /// likelihoods of photo, meme, screenshot, document (sum 1); nil until analysed
        public let scores: [Double]?
        /// a category key
        public let suggest: String
        public let why: String
        public let confident: Bool
    }
}

// MARK: shares

/// `GET /api/shares`.
public struct Share: Codable, Hashable, Sendable, Identifiable {
    public let id: Int64
    public let token: String
    public let title: String
    public let album_id: Int64?
    /// photos in a list share (nil for an album share)
    public let count: Int?
    /// has a password
    public let password: Bool
    public let expires_at: Int64?
    public let allow_download: Bool
    public let created_at: Int64
}

/// `GET /api/public/{token}` (no sign-in): what a share link shows.
public struct PublicShareInfo: Codable, Hashable, Sendable {
    public let title: String?
    public let allow_download: Bool?
    /// needs its password first
    public let locked: Bool
}

// MARK: settings

/// `GET /api/settings`. Signed-in devices aren't here: they are OwnWing ID's (Your OwnWing account).
public struct PhotosSettings: Codable, Hashable, Sendable {
    public let trash_days: Int
    /// the hour of the nightly upkeep, 0–23 (the server's default is 1, `jobs::NIGHTLY_HOUR`)
    public let nightly_hour: Int
    public let library: Library
    /// bytes
    public let storage: Storage
    /// the image and face models are available
    public let ml: Bool?
    public let version: String?
    public let started: Int64?

    /// How long the trash can keep files: the same five choices on the web and the iPhone.
    public static let trashDayChoices = [7, 14, 30, 60, 90]
    /// The server's nightly upkeep hour when none was chosen.
    public static let defaultNightlyHour = 1

    public struct Library: Codable, Hashable, Sendable {
        public let path: String?
        public let photos: Int?
        public let videos: Int?
        public let trashed: Int?
        public let missing: Int?
        public let people: Int?
        public let albums: Int?
        public let shares: Int?
        public let last_scan: Int64?
    }

    public struct Storage: Codable, Hashable, Sendable {
        public let catalog: Int64?
        public let thumbnails: Int64?
        public let videos: Int64?
    }
}
