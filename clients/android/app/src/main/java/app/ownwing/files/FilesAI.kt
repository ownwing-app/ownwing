package app.ownwing.files

import app.ownwing.core.ApiError
import app.ownwing.core.t
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

// Files phase 4 (packages/contracts/files/README.md § Phase 4), as the iPhone's FilesCore/FilesAI.swift reads
// it: search by meaning, text in scans, document types, duplicates, tips, organise suggestions, the
// sensitive-file guard, and ask your files and summaries (a GPU on the server). Lenient: a field a
// newer server adds is ignored, a missing one defaults.

/** A document type the rules recognise (`doctype`); a type a newer server adds reads as [OTHER]. */
enum class FilesDocType(val code: String) {
    INVOICE("invoice"), RECEIPT("receipt"), CONTRACT("contract"), ID("id"), PAYSLIP("payslip"), TAX("tax"),
    STATEMENT("statement"), LETTER("letter"), MANUAL("manual"), SCREENSHOT("screenshot"), PHOTO("photo"), OTHER("other");

    /** The search chips' words (the web's, in its order). */
    val label: String get() = when (this) {
        INVOICE -> t("android.files.doctype.invoices", "Invoices")
        RECEIPT -> t("android.files.doctype.receipts", "Receipts")
        CONTRACT -> t("android.files.doctype.contracts", "Contracts")
        ID -> t("android.files.doctype.ids", "IDs")
        PAYSLIP -> t("android.files.doctype.payslips", "Payslips")
        TAX -> t("android.files.doctype.taxes", "Taxes")
        STATEMENT -> t("android.files.doctype.statements", "Statements")
        LETTER -> t("android.files.doctype.letters", "Letters")
        MANUAL -> t("android.files.doctype.manuals", "Manuals")
        SCREENSHOT -> t("android.files.doctype.screenshots", "Screenshots")
        PHOTO -> t("android.files.doctype.photos", "Photos")
        OTHER -> t("android.files.doctype.other", "Other")
    }

    /** One of them (the details pane). */
    val single: String get() = when (this) {
        INVOICE -> t("android.files.doctype.invoice", "Invoice")
        RECEIPT -> t("android.files.doctype.receipt", "Receipt")
        CONTRACT -> t("android.files.doctype.contract", "Contract")
        ID -> t("android.files.doctype.id", "Identity document")
        PAYSLIP -> t("android.files.doctype.payslip", "Payslip")
        TAX -> t("android.files.doctype.tax", "Tax document")
        STATEMENT -> t("android.files.doctype.statement", "Statement")
        LETTER -> t("android.files.doctype.letter", "Letter")
        MANUAL -> t("android.files.doctype.manual", "Manual")
        SCREENSHOT -> t("android.files.doctype.screenshot", "Screenshot")
        PHOTO -> t("android.files.doctype.photo", "Photo")
        OTHER -> t("android.files.doctype.document", "Document")
    }

    companion object {
        fun of(code: String?): FilesDocType = entries.firstOrNull { it.code == code } ?: OTHER
        /** The chips search offers, in the web's order (`other` is never a filter). */
        val chips: List<FilesDocType> get() = entries.filter { it != OTHER }
    }
}

/** Why the guard flagged a file, in words. */
object FilesSensitive {
    fun label(code: String): String = when (code) {
        "id" -> t("android.files.sensitive.id", "An identity document")
        "iban" -> t("android.files.sensitive.iban", "A bank account number (IBAN)")
        "card" -> t("android.files.sensitive.card", "A payment card number")
        else -> t("android.files.sensitive.other", "Something sensitive")
    }
}

/** `GET /api/ai` (`ai-status.json`): Settings › Search & AI. */
@Serializable
data class FilesAIStatus(
    val on: Boolean = true,
    /** the server's models answer: meaning, OCR, similar files */
    val ml: Boolean = false,
    /** a GPU with the local language model: ask and summaries */
    val gpu: Boolean = false,
    val total: Int = 0,
    val indexed: Int = 0,
    val running: Boolean = false,
    val types: List<TypeCount> = emptyList(),
    /** files the guard flagged */
    val sensitive: Int = 0,
) {
    @Serializable
    data class TypeCount(val type: String = "other", val count: Int = 0) {
        val docType: FilesDocType get() = FilesDocType.of(type)
    }

    /** How far indexing got, 0..1 (1 when there's nothing to read). */
    val progress: Float get() = if (total == 0) 1f else minOf(1f, indexed.toFloat() / total)
    val done: Boolean get() = indexed >= total
}

/** `GET /api/nodes/{id}/ai` (`ai-node.json`). */
@Serializable
data class FilesNodeAI(
    val indexed: Boolean = false,
    val sensitive: List<String> = emptyList(),
    /** its words came from OCR (a picture or a scan) */
    val ocr: Boolean = false,
    val doctype: String? = null,
    /** made for this content, when one was */
    val summary: String? = null,
)

/** `GET /api/ai/duplicates` (`duplicates.json`): exact copies and near duplicates, biggest waste first. */
@Serializable
data class FilesDuplicates(val groups: List<Group> = emptyList(), val wasted: Long = 0) {
    @Serializable
    data class Group(val kind: String = "copies", val wasted: Long = 0, val items: List<FilesNode> = emptyList()) {
        val copies: Boolean get() = kind == "copies"
    }
}

/** `GET /api/ai/tips` (`tips.json`): where space goes. */
@Serializable
data class FilesTips(
    val largest: List<FilesNode> = emptyList(),
    val duplicates: Dups = Dups(),
    val oldDownloads: Bunch = Bunch(),
    val installers: Bunch = Bunch(),
    val trash: TrashTip = TrashTip(),
) {
    @Serializable data class Bunch(val items: List<FilesNode> = emptyList(), val bytes: Long = 0)
    @Serializable data class Dups(val groups: Int = 0, val wasted: Long = 0)
    @Serializable data class TrashTip(val items: Int = 0, val bytes: Long = 0)
}

/** An organise suggestion: a file left at the top of My Drive or in Downloads, and where it seems to belong. */
@Serializable
data class FilesSuggestion(val item: FilesNode, val folder: Folder, val why: String = "type") {
    @Serializable
    data class Folder(
        /** none: a new folder by [name], made at the top when accepted */
        val id: Int? = null,
        val name: String = "",
        val path: String = "",
        @SerialName("new") val isNew: Boolean = false,
    )

    val id: Int get() = item.id

    /** "Next to files like it" or "Invoices go here", for the row. */
    val reason: String get() = if (why == "meaning") t("android.files.tidy.why_meaning", "Next to files like it")
    else t("android.files.tidy.why_type", "{type} go here", mapOf("type" to FilesDocType.of(item.doctype).label))
}

@Serializable
internal data class FilesSuggestions(val items: List<FilesSuggestion> = emptyList())

/** A source of an answer (`ask.json` sources). */
@Serializable
data class FilesAskSource(
    /** its number in the answer: `[n]` */
    val n: Int = 0,
    val id: Int,
    val name: String = "",
    val kind: FilesKind = FilesKind.OTHER,
    val folderName: String? = null,
    val passage: String? = null,
)

/** `POST /api/ai/ask`: the answer and the files it came from, or the server has no GPU. */
sealed interface FilesAskAnswer {
    data class Answer(val text: String, val sources: List<FilesAskSource>) : FilesAskAnswer
    data class NeedsGpu(val message: String) : FilesAskAnswer
}

/** `POST /api/nodes/{id}/summary`. */
sealed interface FilesSummaryAnswer {
    data class Summary(val text: String, val cached: Boolean) : FilesSummaryAnswer
    data class NeedsGpu(val message: String) : FilesSummaryAnswer
}

@Serializable internal data class FilesAskBody(val answer: String = "", val sources: List<FilesAskSource> = emptyList())
@Serializable private data class SummaryBody(val summary: String = "", val cached: Boolean = false)

object FilesAIRules {
    /** The answer's `[n]` marks, in order, once each (to list the sources it cites first). */
    fun cited(answer: String): List<Int> {
        val out = mutableListOf<Int>()
        var i = 0
        while (true) {
            val open = answer.indexOf('[', i)
            if (open < 0) break
            val close = answer.indexOf(']', open)
            if (close < 0) break
            answer.substring(open + 1, close).trim().toIntOrNull()?.let { if (it !in out) out += it }
            i = close + 1
        }
        return out
    }

    /** The sources the answer cites first, in its order. */
    fun ordered(sources: List<FilesAskSource>, answer: String): List<FilesAskSource> {
        val cited = cited(answer)
        return sources.sortedWith(compareBy({ cited.indexOf(it.n).let { i -> if (i < 0) 99 else i } }, { it.n }))
    }

    /** A 409 `{needs: "gpu"}` body's sentence (maybe empty), or null when it isn't one. */
    fun needsGpu(body: String): String? = try {
        val o = app.ownwing.core.OwnWingJson.parseToJsonElement(body) as? JsonObject
        if (o?.get("needs")?.jsonPrimitive?.contentOrNull == "gpu") o["error"]?.jsonPrimitive?.contentOrNull ?: "" else null
    } catch (_: Exception) { null }
}

private suspend fun <T> io(block: suspend () -> T): T = withContext(Dispatchers.IO) { block() }

/** Search with phase 4's filters: [meaning] false is the words search alone; a [doctype]; only files the guard flagged. */
suspend fun FilesAPI.search(
    q: String, type: String? = null, after: Long? = null, starred: Boolean = false, tag: String? = null,
    doctype: FilesDocType? = null, sensitive: Boolean = false, meaning: Boolean = true,
): List<FilesNode> = io {
    val query = linkedMapOf("q" to q)
    type?.let { query["type"] = it }
    after?.let { query["after"] = it.toString() }
    if (starred) query["starred"] = "true"
    tag?.let { query["tag"] = it }
    if (doctype != null && doctype != FilesDocType.OTHER) query["doctype"] = doctype.code
    if (sensitive) query["sensitive"] = "true"
    if (!meaning) query["meaning"] = "false"
    client.get<FilesItems>("/api/search", query).items
}

suspend fun FilesAPI.aiStatus(): FilesAIStatus = io { client.get("/api/ai") }
/** Settings › Search & AI: on or off for this person. */
suspend fun FilesAPI.setAI(on: Boolean): FilesAIStatus = io { client.send("PUT", "/api/ai", buildJsonObject { put("on", on) }) }
/** Forgets every vector, type and flag; the server reads everything again. */
suspend fun FilesAPI.rebuildAI(): FilesAIStatus = io { client.send("POST", "/api/ai/rebuild") }
suspend fun FilesAPI.nodeAI(id: Int): FilesNodeAI = io { client.get("/api/nodes/$id/ai") }
suspend fun FilesAPI.similar(id: Int): List<FilesNode> = io { client.get<FilesItems>("/api/nodes/$id/similar").items }
suspend fun FilesAPI.duplicates(): FilesDuplicates = io { client.get("/api/ai/duplicates") }
suspend fun FilesAPI.tips(): FilesTips = io { client.get("/api/ai/tips") }
suspend fun FilesAPI.suggestions(): List<FilesSuggestion> = io { client.get<FilesSuggestions>("/api/ai/suggestions").items }

/** Moves the file where it was suggested (a new folder by that name at the top when `folder.id` is null). */
suspend fun FilesAPI.accept(s: FilesSuggestion): FilesNode? = io {
    client.send<FilesNodeAnswerOrNone>("POST", "/api/ai/suggestions/${s.item.id}/accept", buildJsonObject {
        if (s.folder.id != null) put("folder", s.folder.id) else put("name", s.folder.name)
    }).node
}

suspend fun FilesAPI.dismiss(s: FilesSuggestion) = io { client.call("POST", "/api/ai/suggestions/${s.item.id}/dismiss"); Unit }

/** A question about the person's own files (the server's local model; 409 without a GPU). */
suspend fun FilesAPI.ask(question: String): FilesAskAnswer = io {
    val r = client.raw("POST", "/api/ai/ask", body = app.ownwing.core.Http.jsonBody(buildJsonObject { put("question", question) }), allow = setOf(409))
    val text = String(r.body)
    if (r.status == 409) FilesAIRules.needsGpu(text)?.let { return@io FilesAskAnswer.NeedsGpu(it) }
    if (r.status == 409) throw ApiError.Server(409, app.ownwing.core.Http.message(text) ?: "", text)
    val a = app.ownwing.core.ApiClient.decode<FilesAskBody>(text)
    FilesAskAnswer.Answer(a.answer, a.sources)
}

/** A file's summary, kept by the server for this content (409 without a GPU). */
suspend fun FilesAPI.summary(id: Int): FilesSummaryAnswer = io {
    val r = client.raw("POST", "/api/nodes/$id/summary", allow = setOf(409))
    val text = String(r.body)
    if (r.status == 409) FilesAIRules.needsGpu(text)?.let { return@io FilesSummaryAnswer.NeedsGpu(it) }
    if (r.status == 409) throw ApiError.Server(409, app.ownwing.core.Http.message(text) ?: "", text)
    val a = app.ownwing.core.ApiClient.decode<SummaryBody>(text)
    FilesSummaryAnswer.Summary(a.summary, a.cached)
}

@Serializable private data class FilesNodeAnswerOrNone(val node: FilesNode? = null)
