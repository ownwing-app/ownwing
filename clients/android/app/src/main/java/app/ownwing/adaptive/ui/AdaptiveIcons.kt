package app.ownwing.adaptive.ui

import androidx.compose.ui.graphics.vector.ImageVector
import app.ownwing.ui.symbols.Sym

/** The glyph set (`packages/contracts/ui/icons.json`): each name's Material Symbol (Rounded), filled where its SF Symbol is (`….fill`:
 * play, pause, stop, skip, addCircle, checkCircle, starFill, heartFill) as on the iPhone and the web. An unknown name (a newer document) draws `circle`. */
object AdaptiveIcons {
    private val fallback: ImageVector get() = Sym.RadioButtonUnchecked

    fun of(name: String?): ImageVector = when (name) {
        "remove" -> Sym.Remove
        "circle" -> Sym.RadioButtonUnchecked
        "chevronStart" -> Sym.ChevronLeft
        "chevronEnd" -> Sym.ChevronRight
        "chevronUp" -> Sym.ExpandLess
        "chevronDown" -> Sym.ExpandMore
        "arrowUp" -> Sym.ArrowUpward
        "arrowDown" -> Sym.ArrowDownward
        "more" -> Sym.MoreHoriz
        "filter" -> Sym.FilterList
        "sort" -> Sym.Sort
        "copy" -> Sym.ContentCopy
        "link" -> Sym.Link
        "external" -> Sym.OpenInNew
        "download" -> Sym.Download
        "upload" -> Sym.Upload
        "error" -> Sym.Error
        "help" -> Sym.Help
        "unlock" -> Sym.LockOpen
        "key" -> Sym.Key
        "people" -> Sym.Group
        "star" -> Sym.Star
        "bookmark" -> Sym.Bookmark
        "flag" -> Sym.Flag
        "tag" -> Sym.Sell
        "pin" -> Sym.PushPin
        "calendar" -> Sym.CalendarMonth
        "clock" -> Sym.Schedule
        "alarm" -> Sym.Alarm
        "timer" -> Sym.Timer
        "today" -> Sym.Today
        "checklist" -> Sym.Checklist
        "grid" -> Sym.GridView
        "board" -> Sym.ViewKanban
        "chart" -> Sym.BarChart
        "chartLine" -> Sym.ShowChart
        "chartPie" -> Sym.PieChart
        "doc" -> Sym.Description
        "folder" -> Sym.Folder
        "photo" -> Sym.Image
        "camera" -> Sym.PhotoCamera
        "video" -> Sym.Videocam
        "music" -> Sym.MusicNote
        "mic" -> Sym.Mic
        "pause" -> Sym.PauseFill
        "stop" -> Sym.StopFill
        "map" -> Sym.Map
        "globe" -> Sym.Public
        "mail" -> Sym.Mail
        "message" -> Sym.ChatBubble
        "bag" -> Sym.ShoppingBag
        "creditCard" -> Sym.CreditCard
        "money" -> Sym.Payments
        "gift" -> Sym.Redeem
        "book" -> Sym.MenuBook
        "note" -> Sym.StickyNote2
        "pencil" -> Sym.Draw
        "lightbulb" -> Sym.Lightbulb
        "bolt" -> Sym.Bolt
        "leaf" -> Sym.Eco
        "sun" -> Sym.LightMode
        "moon" -> Sym.DarkMode
        "cloud" -> Sym.Cloud
        "drop" -> Sym.WaterDrop
        "flame" -> Sym.LocalFireDepartment
        "car" -> Sym.DirectionsCar
        "airplane" -> Sym.Flight
        "fork" -> Sym.Restaurant
        "cup" -> Sym.LocalCafe
        "dumbbell" -> Sym.FitnessCenter
        "pill" -> Sym.Medication
        "paw" -> Sym.Pets
        "eye" -> Sym.Visibility
        "eyeOff" -> Sym.VisibilityOff
        "server" -> Sym.Dns
        "terminal" -> Sym.Terminal
        "power" -> Sym.PowerSettingsNew
        "wifi" -> Sym.Wifi
        "battery" -> Sym.Battery5Bar
        "archive" -> Sym.Archive
        "inbox" -> Sym.Inbox
        "undo" -> Sym.Undo
        "redo" -> Sym.Redo
        "drag" -> Sym.DragHandle
        "skip" -> Sym.SkipNextFill
        "replay" -> Sym.Replay
        "fullscreen" -> Sym.OpenInFull
        "waveform" -> Sym.GraphicEq
        "target" -> Sym.TrackChanges
        "hourglass" -> Sym.HourglassEmpty
        "add" -> Sym.Add
        "addCircle" -> Sym.AddCircleFill
        "close" -> Sym.Close
        "check" -> Sym.Check
        "checkCircle" -> Sym.CheckCircleFill
        "arrowStart" -> Sym.ArrowBack
        "arrowEnd" -> Sym.ArrowForward
        "menu" -> Sym.Menu
        "search" -> Sym.Search
        "edit" -> Sym.Edit
        "trash" -> Sym.Delete
        "share" -> Sym.Share
        "refresh" -> Sym.Refresh
        "settings" -> Sym.Settings
        "info" -> Sym.Info
        "warning" -> Sym.Warning
        "lock" -> Sym.Lock
        "person" -> Sym.Person
        "home" -> Sym.Home
        "starFill" -> Sym.StarFill
        "heart" -> Sym.Favorite
        "heartFill" -> Sym.FavoriteFill
        "bell" -> Sym.Notifications
        "list" -> Sym.List
        "play" -> Sym.PlayArrowFill
        "location" -> Sym.LocationOn
        "phone" -> Sym.Call
        "cart" -> Sym.ShoppingCart
        "send" -> Sym.Send
        "barcode" -> Sym.BarcodeScanner
        "scale" -> Sym.Scale
        else -> fallback
    }

    /**
     * The glyph in its selected or toggled state: the Material Symbol's filled twin (a selected navigation item, a toggled flag or pin);
     * a name with no twin draws its outline.
     */
    fun filled(name: String?): ImageVector = when (name) {
        "star", "starFill" -> Sym.StarFill
        "heart", "heartFill" -> Sym.FavoriteFill
        "bookmark" -> Sym.BookmarkFill
        "flag" -> Sym.FlagFill
        "pin" -> Sym.PushPinFill
        "bell" -> Sym.NotificationsFill
        "calendar" -> Sym.CalendarMonthFill
        "today" -> Sym.TodayFill
        "clock" -> Sym.ScheduleFill
        "person" -> Sym.PersonFill
        "people" -> Sym.GroupFill
        "home" -> Sym.HomeFill
        "photo" -> Sym.ImageFill
        "doc" -> Sym.DescriptionFill
        "folder" -> Sym.FolderFill
        "note" -> Sym.StickyNote2Fill
        "settings" -> Sym.SettingsFill
        "mail" -> Sym.MailFill
        "message" -> Sym.ChatBubbleFill
        "chart" -> Sym.BarChartFill
        "chartPie" -> Sym.PieChartFill
        "cart" -> Sym.ShoppingCartFill
        "grid" -> Sym.GridViewFill
        "board" -> Sym.ViewKanbanFill
        "lock" -> Sym.LockFill
        "map" -> Sym.MapFill
        "cloud" -> Sym.CloudFill
        "list" -> Sym.ListFill
        "search" -> Sym.SearchFill
        "trash" -> Sym.DeleteFill
        else -> of(name)
    }

    /** Whether the glyph points along the reading direction (it mirrors in right-to-left). */
    fun mirrors(name: String?) = name == "chevronStart" || name == "chevronEnd"
}
