@testable import DriveCore
import Foundation
import OwnWingCore
import Testing

@Test func addressesAreOwnWingsOwn() {
    #expect(Address.normalize("ownwing.example.com")?.absoluteString == "https://ownwing.example.com")
    #expect(Address.normalize(" https://ownwing.example.com/ ")?.absoluteString == "https://ownwing.example.com")
    #expect(Address.normalize("https://ownwing.example.com:8443")?.absoluteString == "https://ownwing.example.com:8443")
    #expect(Address.normalize("http://localhost:8080")?.absoluteString == "http://localhost:8080")
    for bad in ["", "http://ownwing.example.com", "https://ownwing.example.com/signin", "https://x.example.com/?a=1", "ftp://x", "own wing", "https://alice@ownwing.example.com"] {
        #expect(Address.normalize(bad) == nil, "\(bad)")
    }
    #expect(Address.label(URL(string: "https://files.example.com:8443")!) == "files.example.com:8443")
}

/// A server that answers from a table and remembers what it was asked.
final class Fake: @unchecked Sendable {
    var asked: [URLRequest] = []
    var answers: [String: (Int, String)]
    init(_ answers: [String: (Int, String)]) { self.answers = answers }
    var server: Server {
        Server(address: URL(string: "https://ownwing.example.com")!) { req in
            self.asked.append(req)
            let key = "\(req.httpMethod ?? "GET") \(req.url!.path)"
            let (status, body) = self.answers[key] ?? (404, "{}")
            return (Data(body.utf8), HTTPURLResponse(url: req.url!, statusCode: status, httpVersion: nil, headerFields: nil)!)
        }
    }
}

@Test func attemptsDontRepeat() {
    #expect(Attempt().state != Attempt().state)
    #expect(Attempt().pkce.verifier != Attempt().pkce.verifier)
}

@Test func signingInGoesRoundOnce() async throws {
    let fake = Fake([
        "GET /.well-known/openid-configuration": (200, #"{"issuer":"https://ownwing.example.com"}"#),
        "POST /oauth/token": (200, #"{"access_token":"at","refresh_token":"rt"}"#),
        "GET /api/apps": (200, #"{"ok":true,"data":{"apps":[{"id":"photos","url":"https://photos.example.com"},{"id":"files","url":"https://files.example.com"}]}}"#),
        "POST /api/auth/phone": (200, #"{"token":"fs1","person":{"sub":"u1","username":"alice","name":"Alice"}}"#),
    ])
    let s = fake.server
    try await s.check()
    let attempt = Attempt(pkce: PKCE(verifier: "v"), state: "st")
    let url = s.authorizeURL(redirect: "http://127.0.0.1:53682/auth/callback", attempt: attempt)
    let q = URLComponents(url: url, resolvingAgainstBaseURL: false)!.queryItems!
    #expect(q.first { $0.name == "client_id" }?.value == "ownwing-drive")
    #expect(q.first { $0.name == "max_age" } == nil)
    #expect(url.absoluteString.hasPrefix("https://ownwing.example.com/oauth/authorize?"))
    // a proxy blocks `=http://` in a query: the loopback address goes fully encoded
    #expect(!url.absoluteString.contains("=http://"))
    #expect(url.absoluteString.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A53682%2Fauth%2Fcallback"))
    #expect(q.first { $0.name == "redirect_uri" }?.value == "http://127.0.0.1:53682/auth/callback")
    // the browser's return: our state and issuer only
    let back = { (s2: String) in URL(string: "http://127.0.0.1:53682/auth/callback?code=c1&state=\(s2)&iss=https%3A%2F%2Fownwing.example.com")! }
    #expect(s.code(from: back("st"), attempt: attempt) == "c1")
    #expect(s.code(from: back("other"), attempt: attempt) == nil)
    #expect(s.code(from: URL(string: "http://127.0.0.1:1/auth/callback?code=c1&state=st&iss=https%3A%2F%2Fevil.example.com")!, attempt: attempt) == nil)
    #expect(s.code(from: URL(string: "http://127.0.0.1:1/auth/callback?error=access_denied&state=st")!, attempt: attempt) == nil)

    let tokens = try await s.redeem(code: "c1", redirect: "http://127.0.0.1:53682/auth/callback", attempt: attempt, deviceName: "Alice's Mac")
    #expect(tokens == Tokens(access: "at", refresh: "rt"))
    let form = String(data: fake.asked.last!.httpBody!, encoding: .utf8)!
    #expect(form.contains("device_kind=mac") && form.contains("device_name=Alice%27s%20Mac") && form.contains("code_verifier=v"))
    #expect(try await s.filesURL(access: "at").absoluteString == "https://files.example.com")
    #expect(fake.asked.last!.value(forHTTPHeaderField: "Authorization") == "Bearer at")
    // Files' session, as the iPhone gets one: OwnWing's token exchanged, then Files' /api/auth/phone
    let ft = try await s.exchange(access: "at")
    #expect(ft == "at")
    let ex = String(data: fake.asked.last!.httpBody!, encoding: .utf8)!
    #expect(ex.contains("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Atoken-exchange") && ex.contains("subject_token=at") && ex.contains("audience=files"))
    let session = try await s.filesSession(at: URL(string: "https://files.example.com")!, ownwingToken: ft, replacing: "fs0")
    #expect(session == FilesSession(token: "fs1", sub: "u1", username: "alice"))
    #expect(fake.asked.last!.url!.absoluteString == "https://files.example.com/api/auth/phone")
    #expect(fake.asked.last!.value(forHTTPHeaderField: "Authorization") == "Bearer fs0")
    let body = try JSONSerialization.jsonObject(with: fake.asked.last!.httpBody!) as! [String: Any]
    #expect(body["token"] as? String == "at")
}

@Test func whatGoesWrongIsSaidPlainly() async {
    let fake = Fake([
        "GET /.well-known/openid-configuration": (404, "nope"),
        "POST /oauth/token": (400, #"{"error":"invalid_grant"}"#),
        "GET /api/apps": (200, #"{"ok":true,"data":{"apps":[]}}"#),
        "POST /api/auth/phone": (401, #"{"error":"expired"}"#),
    ])
    let s = fake.server
    await #expect(throws: DriveError(.notOwnWing, "ownwing.example.com doesn't look like an OwnWing server. Use the address you sign in at in a browser, like ownwing.example.com.")) { try await s.check() }
    await #expect(throws: DriveError(.signedOut, "You're signed out. Sign in again in Settings.")) { try await s.refresh("rt") }
    await #expect(throws: DriveError(.noFiles, "Files isn't on for your account.")) { try await s.filesURL(access: "at") }
    await #expect(throws: DriveError(.signedOut, "You're signed out. Sign in again in Settings.")) {
        try await s.filesSession(at: URL(string: "https://files.example.com")!, ownwingToken: "x")
    }
    let offline = Server(address: URL(string: "https://ownwing.example.com")!) { _ in throw URLError(.cannotConnectToHost) }
    await #expect(throws: DriveError(.unreachable, "Can't reach ownwing.example.com.")) { try await offline.check() }
}
