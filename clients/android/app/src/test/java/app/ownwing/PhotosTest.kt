package app.ownwing

import app.ownwing.core.OwnWingJson
import app.ownwing.photos.*
import kotlinx.serialization.builtins.ListSerializer
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Photos' fixtures (packages/contracts/photos/) decode into the Android models; the timeline's binary index, the backup's and Free up space's rules. */
class PhotosTest {
    private fun fixture(name: String): String = File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", "photos/$name").readText()
    private inline fun <reified T> decode(name: String): T = OwnWingJson.decodeFromString(fixture(name))

    @Test fun session_status_and_asset() {
        val s = decode<PhotosSession>("session.json")
        assertTrue(s.signed_in); assertTrue(s.family); assertEquals("alex", s.user?.username)
        assertEquals(226, decode<PhotosStatus>("status.json").photos)
        val a = decode<Asset>("asset.json")
        assertTrue(a.favorite); assertEquals(2, a.faces.size); assertEquals("Test iPhone", a.backup?.device)
        assertEquals("Summer", a.albums.first().name)
        assertEquals("1/125 s", a.shutter)
    }

    /** A photo opened by its id (a hit on Home): its record from its details, as the server writes it (the iPhone's `testRecordFromAsset`). */
    @Test fun record_from_asset() {
        val a = decode<Asset>("asset.json")
        val r = TimelineParser.record(a)
        assertEquals(a.id, r.id)
        assertEquals("00ab12cd34ef5678", r.keyHex)
        assertEquals(1755195725L, r.taken)
        assertEquals(4032, r.width); assertEquals(3024, r.height); assertEquals(0, r.duration)
        assertTrue(r.isLive); assertTrue(r.isFavorite); assertTrue(r.hasThumb)
        assertFalse(r.isVideo || r.isArchived || r.isTrashed || r.isUndated || r.isScreenshot || r.isPrivate)
        assertEquals(0, r.flags and 128)
        val bare = TimelineParser.record(OwnWingJson.decodeFromString<Asset>("""{"id": 9, "kind": "video", "duration_ms": 61500, "status": "trashed", "thumbs_ok": false, "taken_src": "mtime", "width": 0, "files": [{"path": "Screenshots/a.png", "role": "main"}]}"""))
        assertEquals(0L, bare.key)
        assertEquals(4, bare.width); assertEquals(3, bare.height)
        assertEquals(61, bare.duration)
        assertTrue(bare.isVideo && bare.isTrashed && bare.isUndated && bare.isScreenshot)
        assertFalse(bare.hasThumb)
    }

    @Test fun home_people_albums_and_folders() {
        val h = decode<HomeFeed>("home.json")
        assertNotNull(h.categories.favorites); assertTrue(h.categories.favorites!!.covers.isNotEmpty())
        val people = decode<List<Person>>("people.json")
        assertEquals(3, people.size); assertTrue(people[2].hidden); assertNull(people[1].name)
        assertEquals("Summer", decode<Album>("album.json").name)
        assertTrue(decode<FolderList>("folders.json").folders.isNotEmpty())
        assertEquals(2, decode<SharedAlbumList>("shared_albums.json").albums.size)
        val d = decode<SharedAlbumDetail>("shared_album.json")
        assertEquals("Sara", d.name("u_abcdefgh23")); assertEquals(1, d.added["owner"])
        assertTrue(decode<PeopleSuggestions>("people_suggestions.json").pairs.isNotEmpty())
        assertEquals(2, decode<SharingPeople>("sharing_people.json").people.size.coerceAtLeast(2))
    }

    @Test fun memories_featured_is_one_or_a_list_and_ids_are_loose() {
        val f = decode<MemoryFeed>("memories_feed.json")
        assertEquals(1, f.featured.size); assertEquals("season-2025-0", f.featured[0].id)
        assertTrue(f.shelves.isNotEmpty())
        val many = OwnWingJson.decodeFromString<MemoryFeed>("""{"featured":[{"kind":"x","id":7,"title":"A"},{"kind":"x","id":"b","title":"B"}],"shelves":[]}""")
        assertEquals(listOf("7", "b"), many.featured.map { it.id })
        assertTrue(OwnWingJson.decodeFromString<MemoryFeed>("""{"featured":null,"shelves":[]}""").featured.isEmpty())
        assertTrue(decode<List<MapPoint>>("map.json").first().lat > 40)
    }

    @Test fun settings_family_and_backup() {
        assertEquals(30, decode<SettingsInfo>("settings.json").trash_days)
        val r = decode<FamilyRules>("family_auto.json")
        assertTrue(r.on); assertEquals(listOf(4L, 9L), r.people); assertEquals(200.0, r.home!!.radius_m, 0.0)
        val o = decode<BackupOverview>("backup.json")
        assertEquals(2, o.devices.size); assertTrue(o.devices[1].paused); assertEquals(312, o.devices[0].report?.pending)
        assertEquals(3, decode<BackupCheckAnswer>("backup_check.json").results.size)
        val st = decode<BackupAssetState>("backup_asset.json")
        assertFalse(st.isBackedUp); assertEquals(listOf(1), st.resources[1].missing)
        assertTrue(decode<BackupAssetState>("backup_asset_done.json").isBackedUp)
        assertEquals(listOf(true, false), decode<BackupVerifyAnswer>("backup_verify.json").results[1].held)
        assertTrue(decode<BackupGone>("backup_gone.json").gone.isNotEmpty())
        assertEquals(1, decode<BatchResult>("batch_trash.json").let { if (it.count > 0) 1 else 0 })
    }

    @Test fun timeline_records_round_trip_and_group_by_day() {
        val items = listOf(
            TimelineItem(4242, 0x00ab12cd34ef5678, 1755195725, 4032, 3024, 0, 4, 0, 0x7777aa),
            TimelineItem(4243, 0x00ab12cd34ef5679, 1755195000, 1920, 1080, 12, 1, 1, 0x112233),
            TimelineItem(1, 0x1a2b3c4d5e6f7081, 1700000000, 100, 100, 0, 64, 2, 0),
            TimelineItem(0x80000005L, 7, 1755100000, 10, 10, 0, 0, 0, 0xFFFFFF),
        )
        val bytes = TimelineParser.encode(items)
        assertEquals(128, bytes.size)
        val back = TimelineParser.parse(bytes)
        assertEquals(items, back)
        assertTrue(back[0].isFavorite); assertTrue(back[1].isVideo); assertTrue(back[1].isScreenshot); assertTrue(back[2].isUndated && back[2].isPrivate)
        assertEquals("00ab12cd34ef5678", back[0].keyHex)
        assertTrue(isFamilyId(back[3].id))
        val days = TimelineDay.group(back)
        assertEquals(3, days.size); assertEquals(2, days[0].items.size); assertTrue(days.last().isUndated)
        assertEquals(mapOf("view" to "library", "space" to "both"), TimelineQuery.Space(LibrarySpace.BOTH).params)
        assertEquals(mapOf("view" to "library"), TimelineQuery.Space(LibrarySpace.PERSONAL).params)
    }

    @Test fun search_headers_are_read() {
        val read = java.net.URLEncoder.encode("""{"chips":[{"kind":"when","label":"2024","code":"year","year":2024}],"rest":"beach"}""", "UTF-8")
        val info = PhotosAPI.searchInfo { mapOf("x-search-count" to "3", "x-search-lang" to "fr", "x-search-read" to read)[it] }
        assertEquals(3, info.count); assertEquals("fr", info.lang); assertEquals(2024, info.chips[0].year); assertEquals("beach", info.rest)
    }

    // --- backup rules ---

    private val now = 1_800_000_000_000L
    private fun asset(key: String = "img-1", created: Long? = now - 40 * 86400_000L, favorite: Boolean = false, folder: String = "Camera") =
        LocalAsset(key, LocalAsset.Kind.PHOTO, "IMG_1.jpg", 1000, created, 5, folder, favorite)

    @Test fun the_gate_gives_the_first_reason() {
        val on = BackupSettings(enabled = true)
        assertEquals(BackupGate.Off, BackupGate.of(BackupSettings(), BackupConditions(), now))
        assertEquals(BackupGate.NoAccess, BackupGate.of(on, BackupConditions(access = false), now))
        assertEquals(BackupGate.WaitingForWifi, BackupGate.of(on, BackupConditions(network = BackupConditions.Network.CELLULAR), now))
        assertEquals(BackupGate.LowPowerMode, BackupGate.of(on, BackupConditions(powerSave = true), now))
        assertEquals(BackupGate.WaitingForPower, BackupGate.of(on.copy(chargingOnly = true), BackupConditions(), now))
        assertTrue(BackupGate.of(on.copy(pausedUntil = now + 1), BackupConditions(), now) is BackupGate.Paused)
        val go = BackupGate.of(on.copy(cellular = true), BackupConditions(network = BackupConditions.Network.CELLULAR), now) as BackupGate.Go
        assertFalse(go.videosToo)
        assertTrue((BackupGate.of(on, BackupConditions(), now) as BackupGate.Go).videosToo)
    }

    private val onSettings = BackupSettings(enabled = true)
    private val go = BackupGate.Go(cellular = false, videosToo = true)
    private fun alert(gate: BackupGate, error: String? = null, last: Long? = now - 3600_000, s: BackupSettings = onSettings) = BackupAlert.of(s, gate, error, last, now)

    @Test fun the_alert_says_backup_is_off() {
        val a = alert(BackupGate.Off, s = BackupSettings())!!
        assertEquals("Backup is off", a.title)
        assertEquals("Photos on this phone aren't on your server. Turn on backup to keep them safe.", a.detail)
        assertEquals(BackupFix.TURN_ON, a.fix)
    }

    @Test fun the_alert_says_the_session_ended() {
        val plain = alert(BackupGate.SignedOut)!!
        assertEquals("Backup stopped", plain.title); assertEquals(BackupFix.SIGN_IN, plain.fix)
        assertEquals("Your session with Photos ended. Sign in again to keep backing up.", plain.detail)
        assertEquals("nope", alert(BackupGate.SignedOut, "nope")!!.detail)
    }

    @Test fun the_alert_names_access_library_and_a_full_server() {
        val access = alert(BackupGate.NoAccess)!!
        assertEquals("Backup can't see your photos", access.title); assertEquals(BackupFix.ALLOW_ACCESS, access.fix)
        assertEquals("Allow access to your photos to back them up.", access.detail)
        val library = alert(BackupGate.NoLibrary)!!
        assertEquals("Backup stopped", library.title); assertEquals(BackupGate.NoLibrary.reason(), library.detail); assertEquals(BackupFix.OPEN, library.fix)
        assertEquals(BackupGate.ServerFull.reason(), alert(BackupGate.ServerFull)!!.detail)
    }

    @Test fun an_unreachable_server_is_quiet_for_a_day() {
        assertNull(alert(BackupGate.Unreachable, last = now - 23 * 3600_000))
        val late = alert(BackupGate.Unreachable, last = now - 25 * 3600_000)!!
        assertEquals("Backup can't reach your server", late.title); assertEquals(BackupFix.RETRY, late.fix)
        assertEquals(BackupGate.Unreachable.reason(), late.detail)
        assertEquals("timeout", alert(BackupGate.Unreachable, "timeout", last = null)!!.detail)
        assertNull(alert(BackupGate.Offline, "timeout", last = null))
    }

    @Test fun a_running_backup_with_an_error_ran_into_a_problem() {
        val a = alert(go, "disk full")!!
        assertEquals("Backup ran into a problem", a.title); assertEquals("disk full", a.detail); assertEquals(BackupFix.RETRY, a.fix)
        assertNull(alert(go))
    }

    @Test fun waiting_for_good_reasons_is_not_an_alert() {
        for (g in listOf(BackupGate.Paused(now + 1), BackupGate.PausedInPhotos, BackupGate.WaitingForWifi, BackupGate.LowPowerMode, BackupGate.WaitingForPower)) assertNull(alert(g, "old error"))
    }

    @Test fun the_prompt_asks_only_when_backup_is_off() {
        assertTrue(BackupPrompt.shouldAsk(BackupSettings(), true))
        assertFalse(BackupPrompt.shouldAsk(onSettings, true))
        assertFalse(BackupPrompt.shouldAsk(BackupSettings(), false))
    }

    @Test fun what_to_back_up_and_how_it_is_cut() {
        val s = BackupSettings(enabled = true, folders = listOf("Camera"), startDate = now - 100 * 86400_000L)
        assertTrue(BackupPlanner.wants(asset(), s))
        assertFalse(BackupPlanner.wants(asset(folder = "Downloads"), s))
        assertFalse(BackupPlanner.wants(asset(created = now - 200 * 86400_000L), s))
        assertFalse(BackupPlanner.wants(asset().copy(kind = LocalAsset.Kind.VIDEO), s.copy(videos = false)))
        assertEquals("photo", BackupPlanner.picks(asset()).single().role)
        assertEquals(3, ChunkPlan.count(40, 16)); assertEquals(32L..39L, ChunkPlan.range(2, 40, 16))
        assertEquals(30L, BackupRetry.delay(1)); assertEquals(6 * 3600L, BackupRetry.delay(9))
        assertTrue(BackupRetry.isTransient(429)); assertFalse(BackupRetry.isTransient(413))
        assertEquals("sha-256=:AQID:", BackupDigest.header(byteArrayOf(1, 2, 3)))
        val (secs, off) = BackupPlanner.localSeconds(1_700_000_000_000L, java.util.TimeZone.getTimeZone("GMT+02:00"))
        assertEquals(1_700_007_200L, secs); assertEquals(120, off)
    }

    @Test fun free_up_space_deletes_only_what_the_server_confirms() {
        val s = BackupSettings(enabled = true)
        val o = FreeUpOptions()
        val a = asset()
        val hash = FileHash(1000, "ab", 5)
        val done = FreeUpCandidate(a, BackupItemState.DONE, hash)
        val q = FreeUpRules.question(done)!!
        assertEquals(listOf(BackupHeldFile("photo", 1000, "ab")), q.files)
        // the server says yes
        assertEquals(FreeUpVerdict.Delete, FreeUpRules.verdict(done, listOf(true), s, o, now))
        // not confirmed, missing, or the wrong shape: kept
        assertEquals(FreeUpVerdict.Keep(FreeUpReason.NOT_CONFIRMED), FreeUpRules.verdict(done, listOf(false), s, o, now))
        assertEquals(FreeUpVerdict.Keep(FreeUpReason.NOT_CONFIRMED), FreeUpRules.verdict(done, null, s, o, now))
        assertEquals(FreeUpVerdict.Keep(FreeUpReason.NOT_CONFIRMED), FreeUpRules.verdict(done, listOf(true, true), s, o, now))
        // the file changed since it was hashed: no question can be asked
        assertNull(FreeUpRules.question(done.copy(hash = hash.copy(modified = 6))))
        assertEquals(FreeUpVerdict.Keep(FreeUpReason.NOT_CONFIRMED), FreeUpRules.verdict(done.copy(hash = hash.copy(modified = 6)), listOf(true), s, o, now))
        // never backed up, deleted in Photos, recent, favourite
        assertEquals(FreeUpVerdict.Keep(FreeUpReason.NOT_BACKED_UP), FreeUpRules.verdict(done.copy(state = BackupItemState.UPLOADING), listOf(true), s, o, now))
        assertEquals(FreeUpVerdict.Keep(FreeUpReason.NOT_BACKED_UP), FreeUpRules.verdict(done.copy(state = null), listOf(true), s, o, now))
        assertEquals(FreeUpVerdict.Keep(FreeUpReason.DELETED_IN_PHOTOS), FreeUpRules.verdict(done.copy(deletedInPhotos = true), listOf(true), s, o, now))
        assertEquals(FreeUpVerdict.Keep(FreeUpReason.RECENT), FreeUpRules.verdict(done, listOf(true), s, FreeUpOptions(keepDays = 90), now))
        assertEquals(FreeUpVerdict.Keep(FreeUpReason.FAVORITE), FreeUpRules.verdict(done.copy(asset = a.copy(favorite = true)), listOf(true), s, FreeUpOptions(keepFavorites = true), now))
        // the plan adds up what goes and counts why the rest stays
        val other = FreeUpCandidate(asset("img-2"), BackupItemState.DONE, hash)
        val plan = FreeUpRules.plan(listOf(done, other), mapOf("img-1" to listOf(true), "img-2" to listOf(false)), s, o, now)
        assertEquals(listOf("img-1"), plan.keys); assertEquals(1, plan.photos); assertEquals(1000L, plan.bytes)
        assertEquals(1, plan.kept[FreeUpReason.NOT_CONFIRMED])
    }
}
