import Foundation

/// One audit line in words. **Shared logic** with the web's `describe` (apps/auth/web/src/Activity.tsx):
/// change both together, same words. Each event is one message, so a translator sees the whole sentence.
extension OwnWingID {
    public enum Tone: String, Sendable { case ok, off, admin, plain }

    /// How the reader is named in `describe`'s `names` ("You"): callers use it for their own sub.
    public static var you: String { t("ios.core.you", "You") }

    /// An application id in words: a module this build holds by its name (core ids old and new, an
    /// extension's by its manifest id), the iPhone app itself, else nil.
    static func appName(_ id: String) -> String? {
        id == "ownwing-ios" ? t("ios.core.the_ownwing_app", "the OwnWing app") : ModuleCatalog.module(forAppID: id)?.title
    }

    /// `names`: sub → name (`OwnWingID.you` for the reader); `unknown`: anyone else.
    public static func describe(_ e: AuditEvent, names: [String: String], unknown: String? = nil) -> (text: String, tone: Tone) {
        let someone = t("ios.core.someone", "Someone")
        let unknown = unknown ?? someone
        func who(_ sub: String?) -> String { sub.map { names[$0] ?? unknown } ?? someone }
        let me = you
        let actor = who(e.actor)
        let subjectName = who(e.subject)
        let subjectIsYou = e.subject != nil && subjectName == me
        // after a verb ("invited you") the reader is "you", not "You"
        let subject = subjectIsYou ? t("ios.core.you_object", "you") : subjectName
        let d = e.detail ?? [:]
        let appId = d["app"]?.string ?? ""
        let anApp = t("ios.core.an_app", "an app")
        let app = appName(appId) ?? (appId.isEmpty ? anApp : appId)
        let kind = e.subject == nil ? "none" : subjectIsYou ? "you" : "named"
        let vars: [String: Any] = ["actor": actor, "actorYou": actor == me ? "yes" : "no", "subject": subject, "subjectYou": subjectIsYou ? "yes" : "no", "app": app, "kind": kind]
        func with(_ extra: [String: Any]) -> [String: Any] { vars.merging(extra) { $1 } }
        let host = d["host"]?.string ?? e.subject ?? ""
        let other = appName(e.subject ?? "") ?? e.subject ?? anApp
        switch e.event {
        case "signin.passcode": return (t("ios.core.audit.signin_passcode", "{actor} signed in with a passcode", vars), .ok)
        case "signin.passkey": return (t("ios.core.audit.signin_passkey", "{actor} signed in with a passkey", vars), .ok)
        case "signin.device":
            return (t("ios.core.audit.signin_device", "{actor} signed in the OwnWing app on {device}", with(["device": d["name"]?.string ?? t("ios.core.a_phone", "a phone")])), .ok)
        case "signin.failed":
            if e.subject != nil {
                return (t("ios.core.audit.signin_failed_for", "A wrong {method, select, totp {code} other {passcode}} for {subjectYou, select, yes {your account} other {{subject}}}", with(["method": d["method"]?.string ?? ""])), .off)
            }
            if let u = d["username"]?.string {
                return (t("ios.core.audit.signin_refused_user", "A sign-in was refused (@{username})", ["username": u]), .off)
            }
            return (t("ios.core.audit.signin_refused", "A sign-in was refused"), .off)
        case "signin.paused":
            return (t("ios.core.audit.signin_paused", "{kind, select, you {You tried to sign in while paused} named {{subject} tried to sign in while paused} other {A paused account tried to sign in while paused}}", vars), .off)
        case "app.signin": return (t("ios.core.audit.app_signin", "{actor} opened {app}", vars), .plain)
        case "app.denied": return (t("ios.core.audit.app_denied", "{actor} was turned away from {app}", vars), .off)
        case "setup.owner": return (t("ios.core.audit.setup_owner", "{actor} set up OwnWing", vars), .ok)
        case "setup.done": return (t("ios.core.audit.setup_done", "{actor} chose a passcode from a setup link", vars), .ok)
        case "passkey.add": return (t("ios.core.audit.passkey_add", "{actor} turned on a passkey", vars), .ok)
        case "passkey.remove": return (t("ios.core.audit.passkey_remove", "{actor} removed a passkey", vars), .plain)
        case "device.signout": return (t("ios.core.audit.device_signout", "{actor} signed a device out", vars), .plain)
        case "account.passcode":
            return (t("ios.core.audit.account_passcode", "{actorYou, select, yes {{actor} changed your passcode} other {{actor} changed their passcode}}", vars), .plain)
        case "admin.create": return (t("ios.core.audit.admin_create", "{actor} invited {subject}", vars), .admin)
        case "admin.edit":
            return (t("ios.core.audit.admin_edit", "{subjectYou, select, yes {{actor} changed your account} other {{actor} changed {subject}''s account}}", vars), .admin)
        case "admin.suspend": return (t("ios.core.audit.admin_suspend", "{actor} paused {subject}", vars), .admin)
        case "admin.resume": return (t("ios.core.audit.admin_resume", "{actor} resumed {subject}", vars), .admin)
        case "admin.reset":
            let extra: [String: Any] = ["signOut": d["signOutEverywhere"]?.truthy == true ? "yes" : "no", "totp": d["forgetTotp"]?.truthy == true ? "yes" : "no"]
            return (t("ios.core.audit.admin_reset", "{actor} made a new sign-in link for {subject}{signOut, select, yes { and signed them out everywhere} other {}}{totp, select, yes { (two-step codes off)} other {}}", with(extra)), .admin)
        case "admin.remove":
            return (t("ios.core.audit.admin_remove", "{actor} removed {username}", with(["username": d["username"]?.string ?? t("ios.core.an_account", "an account")])), .admin)
        case "admin.role": return (t("ios.core.audit.admin_role", "{actor} saved the role {name}", with(["name": d["name"]?.string ?? ""])), .admin)
        case "admin.role.delete": return (t("ios.core.audit.admin_role_delete", "{actor} deleted a role", vars), .admin)
        case "cli.reset": return (t("ios.core.audit.cli_reset", "A sign-in link for {subject} was made on your server", vars), .admin)
        case "signin.locked":
            let minutes = Int(((Double(d["seconds"]?.string ?? "") ?? 60) / 60).rounded(.up))
            let user = "@" + (d["username"]?.string ?? t("ios.core.an_account", "an account"))
            return (t("ios.core.audit.signin_locked", "{kind, select, you {Your account was locked for {minutes} min after wrong tries} named {{subject}''s account was locked for {minutes} min after wrong tries} other {{user} was locked for {minutes} min after wrong tries}}", with(["minutes": minutes, "user": user])), .off)
        case "signin.throttled":
            if d["locked"]?.truthy == true {
                if let u = d["username"]?.string { return (t("ios.core.audit.throttled_locked_user", "A sign-in to a locked account was refused (@{username})", ["username": u]), .off) }
                return (t("ios.core.audit.throttled_locked", "A sign-in to a locked account was refused"), .off)
            }
            return (t("ios.core.audit.throttled", "Too many sign-in tries; slowed down"), .off)
        case "account.totp.on": return (t("ios.core.audit.totp_on", "{actor} turned on two-step codes", vars), .ok)
        case "account.totp.off": return (t("ios.core.audit.totp_off", "{actor} turned off two-step codes", vars), .plain)
        case "token.reuse":
            return (t("ios.core.audit.token_reuse", "{kind, select, you {A copied sign-in was caught for your account; that device was signed out} named {A copied sign-in was caught for {subject}; that device was signed out} other {A copied sign-in was caught; that device was signed out}}", vars), .off)
        case "token.upgrade": return (t("ios.core.audit.token_upgrade", "{actor} traded a phone''s device token for refresh tokens", vars), .plain)
        case "token.revoke":
            return (t("ios.core.audit.token_revoke", "{actor} signed {client} out", with(["client": appName(d["client"]?.string ?? "") ?? anApp])), .plain)
        case "stepup":
            return (t("ios.core.audit.stepup", "{method, select, bio {{actor} confirmed with quick sign-in on a phone} other {{actor} confirmed with a passcode on a phone}}", with(["method": d["method"]?.string ?? ""])), .ok)
        case "stepup.failed":
            return (t("ios.core.audit.stepup_failed", "{actorYou, select, yes {A quick sign-in confirmation from your phone was refused} other {A quick sign-in confirmation from {actor}''s phone was refused}}", vars), .off)
        case "device.stepup.key": return (t("ios.core.audit.stepup_key", "{actor} set up quick sign-in confirmation on a phone", vars), .plain)
        case "site.signin": return (t("ios.core.audit.site_signin", "{actor} opened the protected site {host}", with(["host": host])), .plain)
        case "admin.app.create": return (t("ios.core.audit.site_create", "{actor} protected the site {host}", with(["host": host])), .admin)
        case "admin.app.delete": return (t("ios.core.audit.site_delete", "{actor} removed the protected site {host}", with(["host": e.subject ?? ""])), .admin)
        case "consent.give": return (t("ios.core.audit.consent", "{actor} allowed {app}", vars), .plain)
        case "signout": return (t("ios.core.audit.signout", "{actor} signed out", vars), .plain)
        case "oauth.client.failed":
            return (t("ios.core.audit.client_failed", "{client} sent a wrong client secret", ["client": appName(e.subject ?? "") ?? t("ios.core.an_app_cap", "An app")]), .off)
        case "admin.group": return (t("ios.core.audit.group_save", "{actor} saved the group {name}", with(["name": d["name"]?.string ?? ""])), .admin)
        case "admin.group.delete": return (t("ios.core.audit.group_delete", "{actor} deleted a group", vars), .admin)
        case "admin.app":
            return (t("ios.core.audit.app_change", "{actor} changed {client}", with(["client": other])), .admin)
        case "admin.app.secret":
            return (t("ios.core.audit.app_secret", "{remove, select, yes {{actor} removed the client secret for {client}} other {{actor} made a new client secret for {client}}}", with(["remove": d["remove"]?.truthy == true ? "yes" : "no", "client": other])), .admin)
        default: return (e.event, .plain)
        }
    }
}

extension OwnWingID {
    /// A core app's own words as the server sends them (its detail, what a scope or a built-in role
    /// lets someone do), in the phone's language. **Shared logic** with the web's `coreText`
    /// (apps/auth/web/src/api.ts): the same list. An extension's words, and a role someone made,
    /// stay as they were written.
    public static func coreText(_ english: String) -> String {
        switch english {
        case "Photos and videos": t("ios.core.text.photos_detail", "Photos and videos")
        case "Your drive": t("ios.core.text.files_detail", "Your drive")
        case "Their own photo library and phone backup": t("ios.core.text.photos_library", "Their own photo library and phone backup")
        case "Delete photos for good": t("ios.core.text.photos_purge", "Delete photos for good")
        case "Make public links": t("ios.core.text.links", "Make public links")
        case "See albums shared with them": t("ios.core.text.photos_shared", "See albums shared with them")
        case "Their own drive": t("ios.core.text.files_files", "Their own drive")
        case "Share with family members": t("ios.core.text.files_share", "Share with family members")
        case "Make public links and file requests": t("ios.core.text.files_links", "Make public links and file requests")
        case "See what others share with them": t("ios.core.text.files_shared", "See what others share with them")
        case "Own library": t("ios.core.text.role_photos_library", "Own library")
        case "Child library": t("ios.core.text.role_photos_child", "Child library")
        case "Shared albums only": t("ios.core.text.role_photos_shared", "Shared albums only")
        case "Own drive": t("ios.core.text.role_files_drive", "Own drive")
        case "Child drive": t("ios.core.text.role_files_child", "Child drive")
        case "Shared files only": t("ios.core.text.role_files_shared", "Shared files only")
        default: english
        }
    }
}
