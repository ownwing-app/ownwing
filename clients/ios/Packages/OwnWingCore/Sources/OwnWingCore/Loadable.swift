import Foundation

/// The state of one screen's data.
public enum Loadable<Value> {
    case idle
    case loading(previous: Value?)
    case loaded(Value)
    case failed(APIError, previous: Value?)

    public var value: Value? {
        switch self {
        case .idle: return nil
        case .loading(let p): return p
        case .loaded(let v): return v
        case .failed(_, let p): return p
        }
    }

    public var isLoading: Bool {
        if case .loading = self { return true }
        return false
    }

    public var error: APIError? {
        if case .failed(let e, _) = self { return e }
        return nil
    }

    public mutating func start() { self = .loading(previous: value) }
    public mutating func finish(_ v: Value) { self = .loaded(v) }
    public mutating func fail(_ e: Error) { self = .failed(Loadable<Value>.apiError(e), previous: value) }

    public static func apiError(_ e: Error) -> APIError {
        if let a = e as? APIError { return a }
        return .transport(e.localizedDescription)
    }
}

extension Loadable: Sendable where Value: Sendable {}
