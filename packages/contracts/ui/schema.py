#!/usr/bin/env python3
"""Writes packages/contracts/ui/schema.json, the JSON Schema of an adaptive screen document (README.md).

Every block allows the common properties (README § Every block) beside its own, so the schema is
generated rather than written by hand: edit the tables here, run `python3 packages/contracts/ui/schema.py`,
then copy it to the SDK (`cp packages/contracts/ui/schema.json packages/sdk/typescript/src/ui/schema.json`; the SDK's
tests fail on a stale copy). `--check` exits 1 when schema.json isn't what this writes.
"""
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def ref(name):
    return {"$ref": f"#/$defs/{name}"}


def enum(*values):
    return {"enum": list(values)}


def either(*schemas):
    return {"anyOf": list(schemas)}


EXPR = ref("expr")
STR = ref("text")
NUM = ref("num")
INT = ref("int")
BOOL = ref("bool")
NODE = ref("node")
NODES = ref("nodes")
ACTIONS = ref("actions")
NAME = ref("name")
STATE_PATH = ref("statePath")
PATH = ref("path")
BASIC = {
    "text": {"type": "string", "maxLength": 20000},
    "num": either({"type": "number"}, EXPR),
    "int": either({"type": "integer"}, EXPR),
    "bool": either({"type": "boolean"}, EXPR),
    "nodes": {"type": "array", "maxItems": 1000, "items": NODE},
    "name": {"type": "string", "pattern": "^[a-z][A-Za-z0-9_]{0,63}$"},
    "statePath": {"type": "string", "pattern": "^[a-z][A-Za-z0-9_]{0,63}(\\.[A-Za-z0-9_]{1,64})*$"},
    "path": either({"type": "string", "pattern": "^/[^\\s]*$", "maxLength": 2000}, EXPR),
}

# --- values ----------------------------------------------------------------------------------------

COLOR_TOKENS = ["accent", "accentSoft", "ink", "ink2", "ink3", "canvas", "surface", "surface2", "surface3", "line", "lineStrong",
                "primary", "primaryInk", "danger", "success", "warning", "clear",
                "red", "orange", "yellow", "green", "mint", "teal", "cyan", "blue", "indigo", "purple", "pink", "brown", "gray"]
SPACE_TOKENS = ["none", "xxs", "xs", "sm", "md", "lg", "xl", "xxl"]
RADIUS_TOKENS = ["none", "small", "control", "card", "sheet", "pill"]
TEXT_STYLES = ["largeTitle", "title", "title2", "title3", "headline", "body", "callout", "subheadline", "footnote", "caption", "caption2"]
ALIGN9 = ["topStart", "top", "topEnd", "start", "center", "end", "bottomStart", "bottom", "bottomEnd"]
SHADOWS = ["none", "sm", "md", "lg"]
DATE_STYLE_NAMES = ["date", "dateLong", "dateShort", "dayMonth", "weekdayDay", "monthYear", "month", "monthShort", "weekday", "weekdayShort", "weekdayNarrow", "time", "hour", "datetime"]
DURATION_FORMATS = ["auto", "hms", "hm", "ms", "compact"]
# the barcode formats a `scanner` reads (revision 5, README § 4.13); the default is the four retail product codes
BARCODE_FORMATS = ["ean13", "ean8", "upca", "upce", "code128", "code39", "code93", "itf", "codabar", "qr", "dataMatrix", "pdf417", "aztec"]
ICONS = json.load(open(os.path.join(HERE, "icons.json"), encoding="utf-8"))["icons"]


# --- the rich text format (README § 4.10): literal data, never expressions, never HTML ---------------------

RT_COLOR = either(enum(*COLOR_TOKENS), {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}([0-9A-Fa-f]{2})?$"})
RT_ALIGN = enum("start", "center", "end", "justify")
RT_INLINES = {"type": "array", "maxItems": 1000, "items": ref("rtInline")}
RT_BLOCKS = {"type": "array", "maxItems": 2000, "items": ref("rtBlock")}
RT_TEXT_PROPS = {"type": {"const": "text"}, "text": {"type": "string", "maxLength": 100000}, "bold": {"type": "boolean"}, "italic": {"type": "boolean"},
                 "underline": {"type": "boolean"}, "strike": {"type": "boolean"}, "code": {"type": "boolean"}, "color": RT_COLOR}
RT_HREF = either({"type": "string", "pattern": "^https?://[^\\s]{1,2000}$"}, {"type": "string", "pattern": "^mailto:[^\\s]{1,2000}$"})
RT_SRC = either({"type": "string", "pattern": "^/([^/\\s][^\\s]*)?$", "maxLength": 2000}, {"type": "string", "pattern": "^data:image/[a-z]+;base64,[A-Za-z0-9+/=]+$", "maxLength": 350000})
RT_CELL = {"type": "object", "additionalProperties": False, "properties": {"inline": RT_INLINES, "align": RT_ALIGN}}
RT_BLOCK_TYPES = {
    "paragraph": {"inline": RT_INLINES, "align": RT_ALIGN},
    "heading": {"level": enum(1, 2, 3), "inline": RT_INLINES, "align": RT_ALIGN},
    "bulletList": {"items": {"type": "array", "maxItems": 500, "items": ref("rtItem")}},
    "numberedList": {"items": {"type": "array", "maxItems": 500, "items": ref("rtItem")}, "start": {"type": "integer", "minimum": 0, "maximum": 1000000}},
    "quote": {"blocks": RT_BLOCKS},
    "divider": {},
    "image": {"src": RT_SRC, "alt": {"type": "string", "maxLength": 500}, "decorative": {"type": "boolean"},
              "width": {"type": "number", "minimum": 1, "maximum": 4000}, "align": enum("start", "center", "end")},
    "table": {"header": {"type": "array", "maxItems": 20, "items": ref("rtCell")}, "rows": {"type": "array", "maxItems": 200, "items": {"type": "array", "maxItems": 20, "items": ref("rtCell")}}},
    "spacer": {"size": {"type": "number", "minimum": 1, "maximum": 200}},
}
RT_REQUIRED = {"heading": ["level"], "bulletList": ["items"], "numberedList": ["items"], "quote": ["blocks"], "image": ["src"], "table": ["rows"], "spacer": ["size"]}


def rt_block_def():
    n = {"type": "object", "required": ["type"], "properties": {"type": enum(*RT_BLOCK_TYPES)}, "allOf": []}
    for t, props in RT_BLOCK_TYPES.items():
        n["allOf"].append({"if": {"properties": {"type": {"const": t}}, "required": ["type"]},
                           "then": {"properties": {"type": {"const": t}, **props}, "required": ["type", *RT_REQUIRED.get(t, [])], "additionalProperties": False}})
    return n


def rt_inline_def():
    n = {"type": "object", "required": ["type"], "properties": {"type": enum("text", "link", "br")}, "allOf": [
        {"if": {"properties": {"type": {"const": "text"}}, "required": ["type"]}, "then": {"properties": RT_TEXT_PROPS, "required": ["type", "text"], "additionalProperties": False}},
        {"if": {"properties": {"type": {"const": "link"}}, "required": ["type"]},
         "then": {"properties": {"type": {"const": "link"}, "href": RT_HREF, "inline": {"type": "array", "maxItems": 200, "items": ref("rtInline")}}, "required": ["type", "href"], "additionalProperties": False}},
        {"if": {"properties": {"type": {"const": "br"}}, "required": ["type"]}, "then": {"properties": {"type": {"const": "br"}}, "additionalProperties": False}}]}
    return n


RICHTEXT_DEFS = {
    "rtDoc": {"type": "object", "required": ["blocks"], "additionalProperties": False, "properties": {"blocks": RT_BLOCKS}},
    "rtBlock": rt_block_def(),
    "rtItem": {"type": "object", "required": ["blocks"], "additionalProperties": False, "properties": {"blocks": RT_BLOCKS}},
    "rtCell": RT_CELL,
    "rtInline": either({"type": "string", "maxLength": 100000}, ref("rtInlineNode")),
}
RICHTEXT_DEFS["rtInlineNode"] = rt_inline_def()

DEFS = {
    **BASIC,
    "expr": {"description": "An expression (README § Expressions): a string starting with =.", "type": "string", "pattern": "^=", "maxLength": 4001},
    "color": either(enum(*COLOR_TOKENS), {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}([0-9A-Fa-f]{2})?$"}, EXPR),
    "space": either(enum(*SPACE_TOKENS), {"type": "number", "minimum": 0, "maximum": 1000}, EXPR),
    "size": either({"const": "fill"}, {"type": "number", "minimum": 0, "maximum": 100000}, EXPR),
    "radius": either(enum(*RADIUS_TOKENS), {"type": "number", "minimum": 0, "maximum": 1000}, EXPR),
    "icon": either(enum(*sorted(ICONS)), EXPR),
    "padding": either(ref("space"), {"type": "object", "additionalProperties": False, "minProperties": 1,
                                     "properties": {k: ref("space") for k in ["all", "horizontal", "vertical", "top", "bottom", "start", "end"]}}),
    "animation": {"type": "object", "additionalProperties": False, "properties": {
        "type": enum("spring", "ease", "linear", "none"),
        "duration": {"type": "number", "minimum": 0, "maximum": 2000},
        "bounce": {"type": "number", "minimum": 0, "maximum": 1}}},
    "a11y": {"type": "object", "additionalProperties": False, "properties": {
        "label": STR, "hint": STR, "value": STR, "hidden": BOOL,
        "role": enum("button", "header", "link", "image", "toggle", "adjustable", "none")}},
    "frame": {"type": "object", "additionalProperties": False, "properties": {"x": NUM, "y": NUM, "width": NUM, "height": NUM}},
    "option": {"type": "object", "required": ["value", "label"], "additionalProperties": False,
               "properties": {"value": {}, "label": STR, "icon": ref("icon")}},
    "options": either({"type": "array", "maxItems": 500, "items": ref("option")}, EXPR),
    "menuItem": {"type": "object", "additionalProperties": False, "properties": {
        "label": STR, "icon": ref("icon"), "role": enum("default", "destructive"), "action": ACTIONS, "if": EXPR, "disabled": BOOL,
        "divider": {"const": True}, "items": {"type": "array", "maxItems": 50, "items": ref("menuItem")}, "shortcut": ref("shortcut")}},
    "swipe": {"type": "object", "required": ["label", "action"], "additionalProperties": False, "properties": {
        "label": STR, "icon": ref("icon"), "role": enum("default", "destructive"), "tint": ref("color"), "action": ACTIONS, "if": EXPR}},
    "drag": {"type": "object", "additionalProperties": False, "minProperties": 1, "properties": {
        "start": ACTIONS, "change": ACTIONS, "end": ACTIONS, "cancel": ACTIONS,
        "axis": enum("x", "y", "both"), "minDistance": {"type": "number", "minimum": 0, "maximum": 100},
        "activation": enum("immediate", "longPress")}},
    "pinch": {"type": "object", "additionalProperties": False, "minProperties": 1, "properties": {"change": ACTIONS, "end": ACTIONS}},
    "toolbarItem": {"type": "object", "required": ["label"], "additionalProperties": False, "properties": {
        "id": NAME, "label": STR, "icon": ref("icon"), "placement": enum("primary", "secondary"), "role": enum("default", "destructive"),
        "action": ACTIONS, "menu": {"type": "array", "maxItems": 50, "items": ref("menuItem")}, "if": EXPR, "disabled": BOOL,
        "badge": ref("badge"), "shortcut": ref("shortcut")}},
    "gradient": {"type": "object", "required": ["gradient"], "additionalProperties": False, "properties": {"gradient": {
        "type": "object", "required": ["kind", "stops"],
        "properties": {"kind": enum("linear", "radial"), "angle": {"type": "number", "minimum": -3600, "maximum": 3600},
                       "center": {"type": "object", "additionalProperties": False, "properties": {"x": {"type": "number", "minimum": 0, "maximum": 1}, "y": {"type": "number", "minimum": 0, "maximum": 1}}},
                       "radius": {"type": "number", "exclusiveMinimum": 0, "maximum": 4},
                       "stops": {"type": "array", "minItems": 2, "maxItems": 8, "items": ref("stop")}},
        "allOf": [
            {"if": {"properties": {"kind": {"const": "linear"}}, "required": ["kind"]},
             "then": {"properties": {"kind": {"const": "linear"}, "angle": {"type": "number", "minimum": -3600, "maximum": 3600}, "stops": {"type": "array", "minItems": 2, "maxItems": 8, "items": ref("stop")}}, "additionalProperties": False},
             "else": {"properties": {"kind": {"const": "radial"}, "center": {"type": "object", "additionalProperties": False, "properties": {"x": {"type": "number", "minimum": 0, "maximum": 1}, "y": {"type": "number", "minimum": 0, "maximum": 1}}},
                                     "radius": {"type": "number", "exclusiveMinimum": 0, "maximum": 4}, "stops": {"type": "array", "minItems": 2, "maxItems": 8, "items": ref("stop")}}, "additionalProperties": False}}]}}},
    "stop": {"type": "object", "required": ["color", "at"], "additionalProperties": False, "properties": {"color": ref("color"), "at": {"type": "number", "minimum": 0, "maximum": 1}}},
    "pattern": {"type": "object", "required": ["pattern"], "additionalProperties": False, "properties": {"pattern": {
        "type": "object", "required": ["kind", "color"], "additionalProperties": False,
        "properties": {"kind": enum("stripes", "dots", "grid"), "color": ref("color"), "background": ref("color"),
                       "angle": {"type": "number", "minimum": -3600, "maximum": 3600},
                       "gap": {"type": "number", "minimum": 2, "maximum": 64},
                       "width": {"type": "number", "minimum": 0.5, "maximum": 64}}}}},
    "fill": either(ref("color"), ref("gradient"), ref("pattern")),
    "shortcut": {"type": "string", "minLength": 1, "maxLength": 40},
    "badge": either({"type": "number"}, {"type": "boolean"}, {"type": "null"}, {"type": "string", "maxLength": 3}, EXPR),
    "optionsFrom": {"type": "object", "required": ["source", "value", "label"], "additionalProperties": False, "properties": {
        "source": NAME, "value": EXPR, "label": EXPR, "subtitle": EXPR, "icon": EXPR}},
    "request": {"type": "object", "required": ["path"], "additionalProperties": False, "properties": {
        "path": PATH, "method": either(enum("GET", "POST", "PUT", "PATCH", "DELETE"), EXPR), "body": {}}},
    "instant": either({"type": "number"}, EXPR, {"type": "string", "pattern": "^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:.Z+-]{4,20}$"}),
    "column": {"type": "object", "required": ["id", "title", "value"], "additionalProperties": False, "properties": {
        "id": NAME, "title": STR, "value": EXPR,
        "width": either({"const": "fill"}, {"type": "number", "minimum": 20, "maximum": 2000}),
        "minWidth": {"type": "number", "minimum": 20, "maximum": 2000},
        "align": enum("start", "center", "end"),
        "format": enum("text", "number", "currency", "percent", "date", "datetime", "duration"),
        "currency": STR, "decimals": {"type": "integer", "minimum": 0, "maximum": 10}, "sign": enum("auto", "always"),
        "dateStyle": enum(*DATE_STYLE_NAMES), "durationFormat": enum(*DURATION_FORMATS),
        "sortable": {"type": "boolean"}, "sortValue": EXPR}},
    **RICHTEXT_DEFS,
    "source": {"type": "object", "additionalProperties": False, "properties": {
        "url": PATH, "value": {}, "select": {"type": "string", "pattern": "^[A-Za-z0-9_]+(\\.[A-Za-z0-9_]+)*$"},
        "page": {"type": "object", "required": ["items", "next", "param"], "additionalProperties": False, "properties": {
            "items": {"type": "string", "pattern": "^[A-Za-z0-9_]+(\\.[A-Za-z0-9_]+)*$"},
            "next": {"type": "string", "pattern": "^[A-Za-z0-9_]+(\\.[A-Za-z0-9_]+)*$"},
            "param": {"type": "string", "pattern": "^[A-Za-z0-9_.-]{1,64}$"}}},
        "interval": {"type": "number", "minimum": 15, "maximum": 86400},
        "on": {"type": "array", "maxItems": 32, "items": {"type": "string", "pattern": "^[A-Za-z0-9_.:-]{1,64}$"}},
        "cache": {"type": "boolean"}},
        "anyOf": [{"required": ["url"]}, {"required": ["value"]}]},
}

# --- actions ---------------------------------------------------------------------------------------

ACTION_TYPES = {
    "http": ({"method": either(enum("GET", "POST", "PUT", "PATCH", "DELETE"), EXPR), "path": PATH, "body": {}, "encoding": enum("json", "multipart"),
              "stepUp": BOOL, "reason": STR, "then": ACTIONS, "catch": ACTIONS, "refresh": either({"type": "boolean"}, {"type": "array", "items": NAME}),
              "busy": STATE_PATH, "replace": {"type": "boolean"}, "progress": STATE_PATH}, ["path"]),
    "navigate": ({"to": PATH, "present": enum("push", "sheet", "fullScreen", "replace")}, ["to"]),
    "back": ({}, []),
    "set": ({"state": STATE_PATH, "value": {}, "values": {"type": "object", "propertyNames": STATE_PATH, "maxProperties": 64}, "animate": ref("animation")}, []),
    "refresh": ({"sources": {"type": "array", "items": NAME}}, []),
    "more": ({"source": NAME}, ["source"]),
    "open": ({"url": either({"type": "string", "pattern": "^https://", "maxLength": 4000}, EXPR)}, ["url"]),
    "share": ({"text": STR, "url": STR, "title": STR}, []),
    "copy": ({"text": STR, "toast": STR}, ["text"]),
    "haptic": ({"style": enum("success", "warning", "error", "selection", "light", "medium", "heavy")}, []),
    "confirm": ({"title": STR, "message": STR, "confirm": STR, "cancel": STR, "role": enum("default", "destructive"), "stepUp": BOOL, "reason": STR, "then": ACTIONS}, ["title", "then"]),
    "toast": ({"message": STR, "style": enum("info", "success", "error"),
               "action": {"type": "object", "required": ["label", "action"], "additionalProperties": False, "properties": {"label": STR, "action": ACTIONS}},
               "duration": either({"type": "number", "minimum": 2000, "maximum": 10000}, EXPR)}, ["message"]),
    # revision 3 (README § 4.5)
    "download": ({"method": either(enum("GET", "POST", "PUT", "PATCH", "DELETE"), EXPR), "path": PATH, "body": {}, "stepUp": BOOL, "reason": STR, "filename": STR,
                  "mode": enum("save", "share"), "progress": STATE_PATH, "then": ACTIONS, "catch": ACTIONS}, ["path"]),
    "capture": ({"field": STR}, ["field"]),
    "scroll": ({"to": STR, "anchor": enum("start", "center", "end"), "animate": BOOL}, ["to"]),
    # revision 4 (README § 4.5)
    "allowNotifications": ({"then": ACTIONS, "catch": ACTIONS}, []),
}


def action_defs():
    one = {"type": "object", "required": ["do"], "properties": {"do": enum(*ACTION_TYPES)}, "allOf": []}
    for t, (props, req) in ACTION_TYPES.items():
        p = {"do": {"const": t}, "if": EXPR, **props}
        one["allOf"].append({"if": {"properties": {"do": {"const": t}}, "required": ["do"]},
                             "then": {"properties": p, "required": ["do", *req], "additionalProperties": False}})
    return {"action": one, "actions": either(ref("action"), {"type": "array", "maxItems": 50, "items": ref("action")})}


# --- blocks ----------------------------------------------------------------------------------------

COMMON = {
    "type": {"type": "string"}, "id": NAME, "if": EXPR, "key": {},
    "a11y": ref("a11y"), "padding": ref("padding"),
    "width": ref("size"), "height": ref("size"), "minWidth": NUM, "maxWidth": either(ref("size"), {"const": "readable"}), "minHeight": NUM, "maxHeight": ref("size"),
    "aspectRatio": NUM, "grow": NUM, "alignSelf": enum("start", "center", "end", "stretch"),
    "background": ref("fill"), "cornerRadius": ref("radius"),
    "border": {"type": "object", "additionalProperties": False, "properties": {"color": ref("color"), "width": NUM}},
    "opacity": NUM, "offset": {"type": "object", "additionalProperties": False, "properties": {"x": NUM, "y": NUM}},
    "rotation": NUM, "scale": NUM, "clip": BOOL, "shadow": either(enum(*SHADOWS), EXPR), "zIndex": NUM,
    "frame": ref("frame"), "span": INT,
    "onTap": ACTIONS, "onLongPress": ACTIONS, "onDrag": ref("drag"), "onPinch": ref("pinch"), "menu": {"type": "array", "maxItems": 50, "items": ref("menuItem")},
    "animate": ref("animation"), "transition": enum("opacity", "scale", "slide", "none"),
    "fallback": NODE, "disabled": BOOL,
}

SECTION_CHILDREN = NODES
BLOCKS = {
    # primitives
    "vstack": ({"children": NODES, "spacing": ref("space"), "align": enum("start", "center", "end", "stretch"), "lazy": {"type": "boolean"}}, []),
    "hstack": ({"children": NODES, "spacing": ref("space"), "align": enum("top", "center", "bottom", "baseline"), "lazy": {"type": "boolean"}}, []),
    "zstack": ({"children": NODES, "align": enum(*ALIGN9)}, []),
    "overlay": ({"children": NODES, "align": enum(*ALIGN9)}, ["children"]),
    "absolute": ({"children": NODES}, []),
    "grid": ({"children": NODES, "columns": either({"type": "integer", "minimum": 1, "maximum": 24}, {"const": "adaptive"}, EXPR), "minColumnWidth": NUM,
              "spacing": ref("space"), "rowSpacing": ref("space"), "lazy": {"type": "boolean"}}, []),
    "scroll": ({"children": NODES, "axis": enum("vertical", "horizontal", "both"), "paged": {"type": "boolean"}, "lazy": {"type": "boolean"},
                "spacing": ref("space"), "indicators": {"type": "boolean"},
                "start": {"type": "object", "additionalProperties": False, "properties": {"id": STR, "x": NUM, "y": NUM}},
                "onRefresh": ACTIONS, "onEnd": ACTIONS}, []),
    "spacer": ({"min": ref("space")}, []),
    "divider": ({"color": ref("color"), "inset": ref("space")}, []),
    "text": ({"text": STR, "style": either(enum(*TEXT_STYLES), EXPR), "weight": either(enum("regular", "medium", "semibold", "bold"), EXPR), "color": ref("color"),
              "align": enum("start", "center", "end"), "lines": INT, "truncate": enum("end", "middle", "start"), "italic": BOOL, "strike": BOOL,
              "monospacedDigits": BOOL, "selectable": BOOL,
              "count": {"type": "object", "required": ["value"], "additionalProperties": False, "properties": {
                  "value": EXPR, "format": {"type": "object"}, "duration": {"type": "number", "minimum": 0, "maximum": 2000}}}}, ["text"]),
    "image": ({"src": STR, "alt": STR, "decorative": {"type": "boolean"}, "fit": enum("fill", "fit"), "placeholder": ref("icon")}, ["src"]),
    "icon": ({"name": ref("icon"), "size": NUM, "color": ref("color"), "weight": enum("regular", "medium", "semibold", "bold"), "label": STR}, ["name"]),
    "shape": ({"shape": enum("rect", "rounded", "circle", "capsule"), "fill": ref("fill"), "stroke": ref("color"), "strokeWidth": NUM, "radius": ref("radius"),
               "dash": {"type": "array", "maxItems": 8, "items": {"type": "number", "minimum": 0}}}, ["shape"]),
    "path": ({"d": STR, "viewBox": {"type": "array", "minItems": 2, "maxItems": 2, "items": {"type": "number", "exclusiveMinimum": 0}},
              "fill": ref("fill"), "stroke": ref("color"), "strokeWidth": NUM}, ["d", "viewBox"]),
    "repeat": ({"items": EXPR, "key": EXPR, "as": NAME, "indexAs": NAME, "template": NODE}, ["items", "key", "template"]),
    "if": ({"cond": EXPR, "then": NODE, "else": NODE}, ["cond", "then"]),
    "switch": ({"value": EXPR, "cases": {"type": "object", "maxProperties": 64, "additionalProperties": NODE}, "default": NODE}, ["value", "cases"]),
    # ready-made blocks
    "list": ({"children": NODES, "style": enum("insetGrouped", "grouped", "plain"), "onRefresh": ACTIONS, "onEnd": ACTIONS}, []),
    "settings": ({"children": NODES, "onRefresh": ACTIONS}, []),
    "section": ({"header": STR, "footer": STR, "children": NODES}, []),
    "row": ({"title": STR, "subtitle": STR, "value": STR, "icon": ref("icon"), "iconColor": ref("color"), "image": STR, "badge": STR,
             "accessory": enum("chevron", "check", "info", "none"), "role": enum("default", "destructive"), "content": NODE,
             "trailing": NODE, "swipe": {"type": "array", "maxItems": 4, "items": ref("swipe")}, "leadingSwipe": {"type": "array", "maxItems": 4, "items": ref("swipe")}, "leading": NODE}, []),
    "detail": ({"title": STR, "subtitle": STR, "image": STR, "icon": ref("icon"), "iconColor": ref("color"),
                "fields": {"type": "array", "maxItems": 200, "items": {"type": "object", "required": ["label"], "additionalProperties": False,
                                                                       "properties": {"label": STR, "value": STR, "copyable": {"type": "boolean"}, "onTap": ACTIONS, "if": EXPR}}},
                "children": NODES}, []),
    "form": ({"children": NODES, "submit": {"type": "object", "required": ["label", "action"], "additionalProperties": False,
                                            "properties": {"label": STR, "action": ACTIONS, "role": enum("default", "destructive")}}}, ["id"]),
    "field": ({"kind": enum("text", "multiline", "number", "email", "url", "phone", "toggle", "picker", "date", "time", "datetime", "color", "file", "photo", "stepper", "slider", "secret", "tokens"),
               "name": NAME, "bind": STATE_PATH, "label": STR, "placeholder": STR, "help": STR, "value": {}, "options": ref("options"),
               "pickerStyle": enum("menu", "inline", "segmented", "wheel"), "required": BOOL, "min": NUM, "max": NUM, "step": NUM,
               "minLength": INT, "maxLength": INT, "validate": EXPR, "onChange": ACTIONS, "accept": {"type": "array", "maxItems": 20, "items": {"type": "string", "pattern": "^[a-z]+/[a-z0-9.+*-]+$"}},
               "multiple": {"type": "boolean"}, "autofocus": {"type": "boolean"},
               "autocomplete": enum("new-password", "current-password", "one-time-code", "off"), "tokenKind": enum("text", "email", "url"),
               "suggestions": ref("options"), "maxItems": {"type": "integer", "minimum": 1, "maximum": 100}, "searchable": BOOL,
               "optionsFrom": ref("optionsFrom"), "search": STATE_PATH, "source": enum("any", "camera", "library"), "scan": BOOL,
               "scanFormat": enum("pdf", "jpeg")}, ["kind", "label"]),
    "button": ({"label": STR, "icon": ref("icon"), "iconOnly": {"type": "boolean"}, "style": enum("primary", "secondary", "plain", "destructive", "link"),
                "size": enum("small", "regular", "large"), "action": ACTIONS, "shortcut": ref("shortcut")}, ["label", "action"]),
    "tabs": ({"bind": STATE_PATH, "tabs": {"type": "array", "minItems": 2, "maxItems": 12, "items": {"type": "object", "required": ["id", "label", "icon", "body"], "additionalProperties": False,
                                                                                                    "properties": {"id": NAME, "label": STR, "icon": ref("icon"), "body": NODE, "badge": STR}}}}, ["tabs"]),
    "segmented": ({"bind": STATE_PATH, "options": ref("options"), "onChange": ACTIONS}, ["bind", "options"]),
    "chart": ({"kind": enum("line", "bar", "area", "pie", "donut", "gauge"), "compact": BOOL, "data": EXPR, "x": EXPR, "y": EXPR, "series": EXPR, "xType": enum("category", "date", "number"),
               "yFormat": {"type": "object"}, "stacked": {"type": "boolean"}, "colors": {"type": "array", "maxItems": 12, "items": ref("fill")}, "legend": {"type": "boolean"},
               "yMin": NUM, "yMax": NUM,
               "innerRadius": {"type": "number", "minimum": 0, "maximum": 0.9}, "centerText": STR, "value": EXPR, "min": NUM, "max": NUM,
               "arc": enum(180, 270, 360), "color": ref("fill"), "lineWidth": NUM, "label": STR}, ["kind"]),
    "map": ({"pins": EXPR, "lat": EXPR, "lon": EXPR, "title": EXPR, "color": ref("color"), "center": {"type": "object", "required": ["lat", "lon"], "additionalProperties": False, "properties": {"lat": NUM, "lon": NUM}},
             "zoom": NUM, "onPin": ACTIONS}, []),
    "media": ({"kind": enum("image", "video", "audio", "file"), "src": STR, "poster": STR, "title": STR, "alt": STR, "autoplay": {"type": "boolean"}, "loop": {"type": "boolean"}, "controls": {"type": "boolean"}}, ["kind", "src"]),
    "empty": ({"icon": ref("icon"), "title": STR, "message": STR, "button": {"type": "object", "required": ["label", "action"], "additionalProperties": False, "properties": {"label": STR, "action": ACTIONS}}}, ["title"]),
    "sheet": ({"presented": EXPR, "title": STR, "detents": {"type": "array", "minItems": 1, "maxItems": 2, "uniqueItems": True, "items": enum("medium", "large")},
               "body": NODE, "onDismiss": ACTIONS, "toolbar": {"type": "array", "maxItems": 4, "items": ref("toolbarItem")}}, ["presented", "body", "onDismiss"]),
    "alert": ({"presented": EXPR, "title": STR, "message": STR, "onDismiss": ACTIONS,
               "buttons": {"type": "array", "minItems": 1, "maxItems": 3, "items": {"type": "object", "required": ["label"], "additionalProperties": False,
                                                                                   "properties": {"label": STR, "role": enum("default", "cancel", "destructive"), "action": ACTIONS}}}}, ["presented", "title", "onDismiss"]),
    "menuButton": ({"label": STR, "icon": ref("icon"), "iconOnly": {"type": "boolean"}, "style": enum("primary", "secondary", "plain"), "items": {"type": "array", "minItems": 1, "maxItems": 50, "items": ref("menuItem")}}, ["label", "items"]),
    "progress": ({"value": NUM, "label": STR, "style": enum("bar", "spinner")}, []),
    # revision 2 (README § 4.7–4.10)
    "timer": ({"since": ref("instant"), "until": ref("instant"), "running": BOOL, "base": NUM, "format": either(enum(*DURATION_FORMATS), EXPR),
               "style": either(enum(*TEXT_STYLES), EXPR), "weight": either(enum("regular", "medium", "semibold", "bold"), EXPR), "color": ref("color"),
               "align": enum("start", "center", "end"), "size": NUM,
               # revision 4 (README § 4.7)
               "ring": {"type": "object", "required": ["total"], "additionalProperties": False, "properties": {
                   "total": NUM, "width": NUM, "color": ref("fill"), "track": ref("color"), "show": either(enum("remaining", "elapsed"), EXPR)}}}, []),
    "document": ({"src": either(PATH, ref("request")), "stepUp": BOOL, "reason": STR, "kind": enum("pdf", "image"), "title": STR, "height": either({"const": "fit"}, ref("size")), "page": STATE_PATH,
                  "toolbar": either({"const": False}, {"type": "object", "additionalProperties": False, "properties": {k: BOOL for k in ["zoom", "pages", "download", "share", "print"]}})}, ["src", "kind", "title"]),
    "table": ({"rows": EXPR, "key": EXPR, "columns": {"type": "array", "minItems": 1, "maxItems": 50, "items": ref("column")}, "sort": STATE_PATH,
               "stickyHeader": BOOL, "resizable": BOOL, "density": enum("compact", "regular"), "onRowTap": ACTIONS,
               "selection": enum("none", "single", "multi"), "selected": STATE_PATH,
               "rowActions": {"type": "array", "maxItems": 20, "items": ref("menuItem")},
               "footer": {"type": "object", "additionalProperties": False, "properties": {"label": STR, "cells": {"type": "object", "maxProperties": 50, "propertyNames": NAME, "additionalProperties": STR}}},
               "empty": NODE, "compact": NODE}, ["rows", "key", "columns"]),
    "richtext": ({"content": either(ref("rtDoc"), EXPR), "selectable": {"type": "boolean"}}, ["content"]),
    # revision 5 (README § 4.13)
    "scanner": ({"formats": {"type": "array", "minItems": 1, "maxItems": len(BARCODE_FORMATS), "uniqueItems": True, "items": enum(*BARCODE_FORMATS)},
                 "bind": STATE_PATH, "onScan": ACTIONS, "paused": BOOL, "torch": {"type": "boolean"}, "hint": STR}, []),
}

# what a block needs beyond its required properties (merged into its `then`)
BLOCK_EXTRA = {
    "timer": {"anyOf": [{"required": ["since"]}, {"required": ["until"]}]},
    # a gauge reads `value`; every other chart reads `data` and `y`
    "chart": {"allOf": [{"if": {"properties": {"kind": {"const": "gauge"}}, "required": ["kind"]}, "then": {"required": ["value"]}, "else": {"required": ["data", "y"]}}]},
}


def node_def():
    n = {"type": "object", "required": ["type"], "properties": {"type": enum(*BLOCKS)}, "allOf": []}
    for t, (props, req) in BLOCKS.items():
        p = {**COMMON, **props, "type": {"const": t}}
        n["allOf"].append({"if": {"properties": {"type": {"const": t}}, "required": ["type"]},
                           "then": {"properties": p, "required": ["type", *req], "additionalProperties": False, **BLOCK_EXTRA.get(t, {})}})
    return n


DOC_PROPS = {
    "$schema": {"type": "string"},
    "version": {"const": 1},
    "title": STR,
    "subtitle": STR,
    "largeTitle": {"type": "boolean"},
    "toolbar": {"type": "array", "maxItems": 8, "items": ref("toolbarItem")},
    "state": {"type": "object", "maxProperties": 256, "propertyNames": NAME},
    "data": {"type": "object", "maxProperties": 32, "propertyNames": NAME, "additionalProperties": ref("source")},
    "events": {"type": "object", "required": ["url"], "additionalProperties": False, "properties": {"url": PATH}},
    "search": {"type": "object", "required": ["bind"], "additionalProperties": False, "properties": {"bind": STATE_PATH, "placeholder": STR, "onSubmit": ACTIONS}},
    "onAppear": ACTIONS,
    "cache": {"type": "boolean"},
    "accent": ref("color"),
    "persist": {"type": "object", "maxProperties": 64, "propertyNames": STATE_PATH, "additionalProperties": enum("screen", "app")},
    "shortcuts": {"type": "array", "maxItems": 50, "items": ref("docShortcut")},
    # revision 4 (README § 2.3)
    "ambient": {"type": "object", "additionalProperties": False, "properties": {
        "keepAwake": BOOL, "dim": NUM, "shift": BOOL}},
    "body": NODE,
}


def schema():
    defs = dict(DEFS)
    defs.update(action_defs())
    defs["node"] = node_def()
    defs["docShortcut"] = {"type": "object", "required": ["keys", "action", "label"], "additionalProperties": False,
                           "properties": {"keys": ref("shortcut"), "action": ACTIONS, "label": STR, "if": EXPR}}
    defs["accessory"] = {"description": "The accessory document (README § 2.1): a screen document without title, toolbar, search, persist, shortcuts or accent.",
                         "type": "object", "required": ["version", "body"], "additionalProperties": False, "properties": {
                             k: v for k, v in DOC_PROPS.items() if k in ("$schema", "version", "state", "data", "events", "onAppear", "cache", "body")}}
    return {
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://ownwing.org/schema/ui.schema.json",
        "title": "OwnWing adaptive screen document",
        "$comment": "Specification version 1, revision 5 (packages/contracts/ui/README.md § 17).",
        "description": "What an extension's GET <screen path> answers: one screen, drawn natively by the web, iPhone and Android renderers (packages/contracts/ui/README.md). Generated by packages/contracts/ui/schema.py; beyond this schema the validator checks every expression parses, ids are unique, interactive blocks have a label, and the limits (README § Limits).",
        "type": "object",
        "required": ["version", "body"],
        "additionalProperties": False,
        "properties": DOC_PROPS,
        "$defs": defs,
    }


LIVE_ID = "^[A-Za-z][A-Za-z0-9_-]{0,63}$"


def live_schema():
    """The live document (README § 2.2): plain data, never expressions, so a text starting with `=` is text."""
    ms = {"type": "number"}
    action = {"type": "object", "required": ["id", "label", "path"], "additionalProperties": False, "properties": {
        "id": {"type": "string", "pattern": LIVE_ID}, "label": {"type": "string", "minLength": 1, "maxLength": 80},
        "icon": enum(*sorted(ICONS)), "path": {"type": "string", "pattern": "^/[^\\s]*$", "maxLength": 2000},
        "method": enum("POST", "PUT", "PATCH", "DELETE"), "body": {}}}
    timer = {"type": "object", "additionalProperties": False, "properties": {"since": ms, "until": ms, "running": {"type": "boolean"}, "base": ms, "total": ms},
             "oneOf": [{"required": ["since"]}, {"required": ["until"]}]}
    activity = {"type": "object", "required": ["id", "title"], "additionalProperties": False, "properties": {
        "id": {"type": "string", "pattern": LIVE_ID}, "title": {"type": "string", "maxLength": 80}, "subtitle": {"type": "string", "maxLength": 120},
        "icon": enum(*sorted(ICONS)), "color": {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$"}, "timer": timer,
        "actions": {"type": "array", "maxItems": 3, "items": action},
        "open": {"type": "string", "pattern": "^/[^\\s]*$", "maxLength": 2000},
        "sound": {"enum": ["white", "pink", "brown", "tick", None]}, "volume": {"type": "number", "minimum": 0, "maximum": 1}}}
    alert = {"type": "object", "required": ["id", "at", "title"], "additionalProperties": False, "properties": {
        "id": {"type": "string", "pattern": "^[A-Za-z0-9_.:-]{1,64}$"}, "at": ms, "title": {"type": "string", "maxLength": 80}, "body": {"type": "string", "maxLength": 240},
        "sound": {"type": "boolean"}, "actions": {"type": "boolean"}}}
    return {
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://ownwing.org/schema/live.schema.json",
        "title": "OwnWing live document",
        "$comment": "Specification version 1, revision 4 (packages/contracts/ui/README.md § 2.2, § 17).",
        "description": "What an extension's manifest `ui.live` path answers: the activity the platforms show outside the app and its alerts. Plain data: no expressions. The activity's JSON is at most 4096 bytes, which a schema can't say. Generated by packages/contracts/ui/schema.py.",
        "type": "object", "required": ["version"], "additionalProperties": False,
        "properties": {"$schema": {"type": "string"}, "version": {"const": 1}, "activity": {"anyOf": [activity, {"type": "null"}]},
                       "alerts": {"type": "array", "maxItems": 16, "items": alert}, "refreshAt": ms},
    }


def dump(v, ind=0):
    """JSON with short values on one line, so the file reads block by block."""
    flat = json.dumps(v, ensure_ascii=False)
    if len(flat) + ind <= 110 or not isinstance(v, (dict, list)) or not v:
        return flat
    pad = " " * (ind + 2)
    if isinstance(v, list):
        return "[\n" + ",\n".join(pad + dump(x, ind + 2) for x in v) + "\n" + " " * ind + "]"
    return "{\n" + ",\n".join(pad + json.dumps(k) + ": " + dump(x, ind + 2) for k, x in v.items()) + "\n" + " " * ind + "}"


# --- the TypeScript SDK's property types, from the same tables ----------------------------------------

TS_REFS = {
    "expr": "Expr", "text": "string", "num": "Num", "int": "Num", "bool": "Bool", "nodes": "Block[]", "node": "Block", "actions": "Actions",
    "name": "string", "statePath": "string", "path": "string", "color": "Color", "space": "Space", "size": "Size", "radius": "Radius",
    "icon": "IconName | Expr", "padding": "Padding", "animation": "Animation", "a11y": "A11y", "frame": "Frame", "option": "Option",
    "options": "Option[] | Expr", "menuItem": "MenuItem", "swipe": "Swipe", "drag": "Drag", "pinch": "Pinch", "toolbarItem": "ToolbarItem",
    "source": "Source", "action": "Action", "fill": "Fill", "gradient": "Gradient", "stop": "GradientStop", "instant": "Num | string",
    "column": "TableColumn", "rtDoc": "RichText", "pattern": "PatternFill", "shortcut": "string",
    "badge": "number | boolean | string | null | Expr", "optionsFrom": "OptionsFrom", "request": "RequestSpec",
}


def ts_type(s, ind=0):
    """The TypeScript type of a schema fragment of this file's tables."""
    if "$ref" in s:
        return TS_REFS[s["$ref"].split("/")[-1]]
    if "enum" in s:
        return " | ".join(json.dumps(v) for v in s["enum"])
    if "const" in s:
        return json.dumps(s["const"])
    if "anyOf" in s:
        seen = []
        for a in s["anyOf"]:
            t = ts_type(a, ind)
            if t not in seen:
                seen.append(t)
        return " | ".join(seen)
    t = s.get("type")
    if t == "string":
        return "string"
    if t in ("number", "integer"):
        return "number"
    if t == "boolean":
        return "boolean"
    if t == "array":
        item = ts_type(s["items"], ind) if "items" in s else "Json"
        return f"({item})[]" if " | " in item or " " in item else f"{item}[]"
    if t == "object" and "properties" in s:
        req = set(s.get("required", []))
        return "{ " + "; ".join(f"{k}{'' if k in req else '?'}: {ts_type(v, ind)}" for k, v in s["properties"].items()) + " }"
    if t == "object":
        extra = s.get("additionalProperties")
        return f"Record<string, {ts_type(extra, ind)}>" if isinstance(extra, dict) else "Record<string, Json>"
    return "Json"


def camel_type(name):
    return name[0].upper() + name[1:] + "Props"


def ts_sdk():
    """packages/sdk/typescript/src/ui/blocks.generated.ts: a props interface for every block, action and shared shape."""
    L = ["// GENERATED by packages/contracts/ui/schema.py from the schema's tables: never edit by hand (python3 packages/contracts/ui/schema.py).",
         "// What each block, action and shared shape takes, exactly as schema.json says. Build with builders.ts.",
         'import type { Json } from "./expr.js";',
         'import type { Action, Actions, Animation, Bool, Color, Common, Expr, Fill, MenuItem, Num, Radius, RichText, Size, Source, Space, ToolbarItem } from "./types.js";',
         "", 'import type { Block } from "./types.js";', ""]
    L.append("export type IconName = " + " | ".join(json.dumps(i) for i in sorted(ICONS)) + ";")
    L.append("")
    shared = {
        "Padding": DEFS["padding"], "A11y": DEFS["a11y"], "Frame": DEFS["frame"], "Option": DEFS["option"], "Swipe": DEFS["swipe"],
        "Drag": DEFS["drag"], "Pinch": DEFS["pinch"], "TableColumn": DEFS["column"],
        "OptionsFrom": DEFS["optionsFrom"], "RequestSpec": DEFS["request"],
    }
    for name, d in shared.items():
        L.append(f"export type {name} = {ts_type(d)};")
    L.append("")
    L.append("export interface BlockProps {")
    for t, (props, req) in BLOCKS.items():
        L.append(f"  {t}: {camel_type(t)};")
    L.append("}")
    L.append("")
    for t, (props, req) in BLOCKS.items():
        L.append(f"/** `{t}`: README § 4. */")
        over = [k for k, v in props.items() if k in COMMON and k != "id" and COMMON[k] != v]
        omit = " | ".join(json.dumps(k) for k in ["id", *over])
        L.append(f"export interface {camel_type(t)} extends Omit<Common, {omit}> {{")
        L.append(f"  id{'' if 'id' in req else '?'}: string;")
        for k, v in props.items():
            if k not in COMMON or COMMON[k] != v or (k in req and k != "id"):
                L.append(f"  {k}{'' if k in req else '?'}: {ts_type(v)};")
        L.append("}")
        L.append("")
    L.append("export interface ActionProps {")
    for t, (props, req) in ACTION_TYPES.items():
        fields = "; ".join([f"if?: Expr"] + [f"{k}{'' if k in req else '?'}: {ts_type(v)}" for k, v in props.items()])
        L.append(f"  {t}: {{ {fields} }};")
    L.append("}")
    L.append("")
    # import only what the file uses (the web renderer compiles it with noUnusedLocals)
    names = ["Action", "Actions", "Animation", "Bool", "Color", "Common", "Expr", "Fill", "MenuItem", "Num", "Radius", "RichText", "Size", "Source", "Space", "ToolbarItem"]
    body = "\n".join(L[4:])
    used = [n for n in names if re.search(r"\b" + n + r"\b", body)]
    L[3] = f'import type {{ {", ".join(used)} }} from "./types.js";'
    return "\n".join(L) + "\n"


def main():
    out = dump(schema()) + "\n"
    path = os.path.join(HERE, "schema.json")
    sdk_ts = os.path.join(HERE, "..", "..", "sdk", "typescript", "src", "ui", "blocks.generated.ts")
    ts = ts_sdk()
    live_path = os.path.join(HERE, "live.schema.json")
    live = dump(live_schema()) + "\n"
    if "--check" in sys.argv:
        if not os.path.exists(live_path) or open(live_path, encoding="utf-8").read() != live:
            print("packages/contracts/ui/live.schema.json is stale: run python3 packages/contracts/ui/schema.py")
            sys.exit(1)
        if not os.path.exists(path) or open(path, encoding="utf-8").read() != out:
            print("packages/contracts/ui/schema.json is stale: run python3 packages/contracts/ui/schema.py")
            sys.exit(1)
        if not os.path.exists(sdk_ts) or open(sdk_ts, encoding="utf-8").read() != ts:
            print("packages/sdk/typescript/src/ui/blocks.generated.ts is stale: run python3 packages/contracts/ui/schema.py")
            sys.exit(1)
        return
    open(path, "w", encoding="utf-8").write(out)
    open(live_path, "w", encoding="utf-8").write(live)
    open(sdk_ts, "w", encoding="utf-8").write(ts)


if __name__ == "__main__":
    main()
