// Forms and controls: form, field, button, menuButton, segmented, tabs (packages/contracts/ui/README.md §
// 4.3). A form keeps its fields' values (`form.<name>` in expressions), validates them before
// `submit` and as the person leaves a field; a field with `bind` writes a state path instead.
import { createContext, useCallback, useContext, useEffect, useId, useMemo, useRef, useState, type ReactNode } from "react";
import type { Block, Json } from "@ownwing/sdk/ui";
import { str } from "@ownwing/sdk/ui";
import { fileKey, fileRegistry } from "../runtime/actions.ts";
import { evDeep, ev, getPath, isMap, truthyJson, type Scope } from "../runtime/values.ts";
import { Frame, useRun } from "./frame.tsx";
import { ChildLayout, Kids, Slot, register, type BlockProps } from "./block.tsx";
import { ScopeContext, ScopeProvider, useApp, useEval, useScreen } from "./context.tsx";
import { Icon } from "./icons.tsx";
import { Menu, resolveMenu, useMenuState } from "./menu.tsx";
import { groupEntries } from "./lists.tsx";
import { registerCapture } from "../runtime/capture.ts";
import { isSearchable, maxItems, suggestionChoices, validToken, type Choice, type TokenKind } from "../runtime/combo.ts";
import { Combobox } from "./combobox.tsx";
import { TokensInput } from "./tokens.tsx";
import { MenuShortcuts, useShortcut } from "./shortcuts.tsx";
import { t } from "../i18n/index.ts";
import { useCompact } from "./compact.ts";
import { createPortal } from "react-dom";
import { PlacesContext, useSlider } from "./places.tsx";
import { Modal } from "./overlays.tsx";
import { useSidebar } from "../runtime/sidebar.ts";

// ---- validation (pure, tested) -------------------------------------------------------------------

export interface FieldRules {
  kind: string;
  required?: boolean;
  min?: number | string;
  max?: number | string;
  minLength?: number;
  maxLength?: number;
}

const codePoints = (s: string) => [...s].length;
const empty = (v: Json) => v === null || v === "" || (Array.isArray(v) && v.length === 0);

/** The built-in rules (README § 4.3): a message, or null when the value passes. `custom` is `validate`'s result. */
export function validateValue(r: FieldRules, v: Json, custom: Json = null): string | null {
  if (r.required && empty(v)) return t("ui.field.required", "This field is required");
  if (typeof v === "string" && v !== "") {
    if (r.minLength !== undefined && codePoints(v) < r.minLength) return t("ui.field.minLength", "At least {n, plural, one {# character} other {# characters}}", { n: r.minLength });
    if (r.maxLength !== undefined && codePoints(v) > r.maxLength) return t("ui.field.maxLength", "At most {n, plural, one {# character} other {# characters}}", { n: r.maxLength });
  }
  if (!empty(v) && (typeof v === "number" || /^(date|time|datetime)$/.test(r.kind))) {
    if (r.min !== undefined && r.min !== null && (v as number | string) < r.min) return t("ui.field.min", "Too low: at least {min}", { min: String(r.min) });
    if (r.max !== undefined && r.max !== null && (v as number | string) > r.max) return t("ui.field.max", "Too high: at most {max}", { max: String(r.max) });
  }
  return typeof custom === "string" && custom ? custom : null;
}

// ---- the form ------------------------------------------------------------------------------------

interface FormValue {
  id: string;
  values: Record<string, Json>;
  errors: Record<string, string>;
  edited: Set<string>;
  setValue(name: string, v: Json, edit: boolean): void;
  setError(name: string, e: string | null): void;
  validators: Map<string, () => string | null>;
}
const FormCtx = createContext<FormValue | null>(null);

function Form({ block }: BlockProps) {
  const x = useEval();
  const run = useRun();
  const [values, setValues] = useState<Record<string, Json>>({});
  const [errors, setErrors] = useState<Record<string, string>>({});
  const edited = useRef(new Set<string>()).current;
  const validators = useRef(new Map<string, () => string | null>()).current;
  const [submitting, setSubmitting] = useState(false);
  const ref = useRef<HTMLFormElement>(null);
  const form = useMemo<FormValue>(
    () => ({
      id: String(block.id),
      values,
      errors,
      edited,
      validators,
      setValue: (name, v, edit) => {
        if (edit) edited.add(name);
        setValues((o) => (o[name] === v ? o : { ...o, [name]: v }));
      },
      setError: (name, e) =>
        setErrors((o) => {
          if ((o[name] ?? null) === e) return o;
          const n = { ...o };
          if (e) n[name] = e;
          else delete n[name];
          return n;
        }),
    }),
    [block.id, values, errors, edited, validators],
  );
  const scope = useMemo<Scope>(() => ({ ...x.scope, form: values }), [x.scope, values]);
  const submit = block.submit as { label: string; action: unknown; role?: string } | undefined;
  const send = async () => {
    const found: Record<string, string> = {};
    for (const [name, v] of validators) {
      const m = v();
      if (m) found[name] = m;
    }
    setErrors(found);
    if (Object.keys(found).length) {
      ref.current?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
      return;
    }
    if (!submit || submitting) return;
    setSubmitting(true);
    try {
      await run(submit.action, { form: values });
    } finally {
      setSubmitting(false);
    }
  };
  const entries = x.expand(block.children as Block[], scope);
  return (
    <FormCtx.Provider value={form}>
      <ScopeProvider scope={scope}>
        <Frame block={block} as="form" className="ow-form" attrs={{ ref, noValidate: true, onSubmit: (e: React.FormEvent) => { e.preventDefault(); void send(); } }}>
          <ChildLayout axis="col">
            <div className="ow-form-inner">{groupEntries(entries)}</div>
          </ChildLayout>
          {submit ? (
            <div className="ow-form-submit">
              <button type="submit" disabled={submitting} className={`ow-btn ${submit.role === "destructive" ? "is-destructive" : "is-primary"}`}>
                {str(x.val(submit.label))}
              </button>
            </div>
          ) : null}
        </Frame>
      </ScopeProvider>
    </FormCtx.Provider>
  );
}

// ---- fields --------------------------------------------------------------------------------------

type Option = { value: Json; label: string; icon?: string };
const optionsOf = (x: ReturnType<typeof useEval>, v: unknown): Option[] => {
  const l = x.val(v);
  return Array.isArray(l) ? l.filter(isMap).map((o) => ({ value: (o.value ?? null) as Json, label: str(o.label as Json), icon: typeof o.icon === "string" ? o.icon : undefined })) : [];
};

const defaultOf = (kind: string, opts: Option[], style: string, searchableOrRemote = false): Json =>
  kind === "toggle" ? false : kind === "tokens" ? [] : kind === "picker" ? (style === "inline" || style === "wheel" || searchableOrRemote ? null : (opts[0]?.value ?? null)) : kind === "color" ? "#000000" : kind === "file" || kind === "photo" ? [] : /^(number|stepper|slider|date|time|datetime)$/.test(kind) ? null : "";

function Field({ block }: BlockProps) {
  const x = useEval();
  const form = useContext(FormCtx);
  const { ctrl, snap } = useScreen();
  const run = useRun();
  const id = useId();
  const kind = String(block.kind);
  const name = typeof block.name === "string" ? block.name : undefined;
  const bind = typeof block.bind === "string" ? block.bind : undefined;
  const pickerStyle = String(x.val(block.pickerStyle) ?? "menu");
  const from = isMap(block.optionsFrom as Json) ? (block.optionsFrom as Record<string, Json>) : null;
  const fromSource = from && typeof from.source === "string" ? from.source : null;
  const staticOpts = useMemo(() => optionsOf(x, block.options), [x, block.options]);
  const sourceChoices = useMemo<Choice[]>(() => {
    if (!from || !fromSource) return [];
    const items = getPath(x.scope.data, fromSource);
    const list = Array.isArray(items) ? items : [];
    return list.map((item, index) => {
      const sc = { ...x.scope, item, index };
      const sub = from.subtitle === undefined ? undefined : str(ev(from.subtitle, sc, x.env));
      const icon = from.icon === undefined ? undefined : ev(from.icon, sc, x.env);
      return { value: ev(from.value, sc, x.env), label: str(ev(from.label, sc, x.env)), subtitle: sub || undefined, icon: typeof icon === "string" ? icon : undefined };
    });
  }, [x, from, fromSource]);
  const opts: Option[] = useMemo(() => (from ? sourceChoices : staticOpts), [from, sourceChoices, staticOpts]);
  const searchable = kind === "picker" && pickerStyle === "menu" && (!!from || isSearchable(block.searchable, opts.length)) && block.searchable !== false;
  const initial = block.value === undefined ? defaultOf(kind, opts, pickerStyle, searchable) : x.val(block.value);
  const initialKey = JSON.stringify(initial);
  const [touched, setTouched] = useState(false);
  const label = str(x.val(block.label));
  const help = block.help === undefined ? "" : str(x.val(block.help));

  // the current value: the form's, or the bound state's
  const value: Json = bind ? ((getPath(snap.state, bind) ?? initial) as Json) : name && form ? ((form.values[name] ?? (name in form.values ? null : initial)) as Json) : initial;
  const valueRef = useRef(value);
  valueRef.current = value;

  const set = useCallback(
    (v: Json, edit = true) => {
      if (bind) ctrl.setState(bind, v);
      else if (name && form) form.setValue(name, v, edit);
    },
    [bind, name, form, ctrl],
  );
  // first value; again when its result changes while the person hasn't edited the field
  useEffect(() => {
    if (bind) {
      if (getPath(ctrl.getSnapshot().state, bind) === null && initial !== null) ctrl.setState(bind, initial);
    } else if (name && form && !form.edited.has(name)) form.setValue(name, JSON.parse(initialKey) as Json, false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initialKey, bind, name]);

  const rules: FieldRules = {
    kind,
    required: block.required === undefined ? undefined : truthyJson(x.val(block.required)),
    min: x.val(block.min) as never,
    max: x.val(block.max) as never,
    minLength: block.minLength as number | undefined,
    maxLength: block.maxLength as number | undefined,
  };
  const check = useCallback(
    (v: Json): string | null => {
      const custom = block.validate === undefined ? null : ev(block.validate, { ...x.scope, form: form?.values ?? {}, value: v }, x.env);
      if (kind === "tokens" && Array.isArray(v)) {
        const tk = (typeof block.tokenKind === "string" ? block.tokenKind : "text") as TokenKind;
        if (v.some((q) => !validToken(String(q), tk))) return tk === "email" ? t("ui.tokens.badEmail", "Remove or fix the addresses in red") : tk === "url" ? t("ui.tokens.badUrl", "Remove or fix the links in red") : null;
      }
      return validateValue(rules, v, custom);
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [x, form?.values, block.validate, rules.required, rules.min, rules.max, rules.minLength, rules.maxLength],
  );
  const checkRef = useRef(check);
  checkRef.current = check;
  const fieldName = name ?? bind ?? id;
  // a secret never outlives its screen: a bound one is emptied when the field goes (README § 4.12.1)
  useEffect(() => {
    if (kind !== "secret" || !bind) return;
    return () => ctrl.setState(bind, "");
  }, [kind, bind, ctrl]);
  const searchTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(searchTimer.current), []);
  const libraryInput = useRef<HTMLInputElement>(null);
  const cameraInput = useRef<HTMLInputElement>(null);
  const photoSource = kind === "photo" ? (block.scan === true ? "scan" : typeof block.source === "string" ? block.source : "any") : "any";
  const formId = form?.id;
  useEffect(() => {
    if (kind !== "photo") return;
    const keys = [name && formId ? `${formId}.${name}` : "", bind ?? ""].filter(Boolean);
    if (!keys.length) return;
    // the `capture` action: the camera or scanner at once; a library field opens the library; `any` opens the library
    const open = () => (photoSource === "camera" || photoSource === "scan" ? cameraInput : libraryInput).current?.click();
    return registerCapture(keys, open);
  }, [kind, name, bind, formId, photoSource]);
  useEffect(() => {
    if (!form || !name) return;
    form.validators.set(name, () => checkRef.current(valueRef.current));
    return () => void form.validators.delete(name);
  }, [form, name]);
  const error = (name && form?.errors[name]) || (touched && form ? checkRef.current(value) : null);
  const leave = () => {
    setTouched(true);
    if (form && name) form.setError(name, checkRef.current(valueRef.current));
  };
  const change = (v: Json) => {
    set(v);
    if (block.onChange) void run(block.onChange, { event: { value: v } });
  };
  const inputProps = {
    id,
    "aria-invalid": error ? true : undefined,
    "aria-describedby": error || help ? `${id}-d` : undefined,
    "aria-required": rules.required || undefined,
    onBlur: leave,
    autoFocus: block.autofocus === true,
  };
  const placeholder = block.placeholder === undefined ? undefined : str(x.val(block.placeholder));
  const stack = kind === "multiline" || kind === "tokens" || (kind === "picker" && (pickerStyle === "inline" || pickerStyle === "wheel")) || kind === "file" || kind === "photo" || (kind === "picker" && pickerStyle === "segmented");
  const pickFiles = (e: React.ChangeEvent<HTMLInputElement>, camera: boolean) => {
    const files = [...(e.target.files ?? [])].map((f) => (camera && /^image\/jpeg$/.test(f.type) ? new File([f], `Photo ${new Date().toISOString().slice(0, 19).replace("T", " ").replace(/:/g, ".")}.jpg`, { type: f.type }) : f));
    const list = files.map((f) => ({ name: f.name, size: f.size, type: f.type }));
    files.forEach((f, i) => fileRegistry.set(fileKey(list[i]!), f));
    change(list);
    e.target.value = "";
  };
  const fileNames = Array.isArray(value) ? value.map((f, i) => <span key={i} className="ow-file-name">{isMap(f) ? str(f.name as Json) : ""}</span>) : null;
  let control: ReactNode;
  switch (kind) {
    case "text": case "email": case "url": case "phone":
      control = <input {...inputProps} className="ow-input" type={kind === "email" ? "email" : kind === "url" ? "url" : kind === "phone" ? "tel" : "text"} dir={kind === "text" ? undefined : "ltr"} placeholder={placeholder} value={typeof value === "string" ? value : ""} onChange={(e) => change(e.target.value)} />;
      break;
    case "secret": {
      const ac = typeof block.autocomplete === "string" ? block.autocomplete : "new-password";
      control = <SecretInput {...inputProps} autoComplete={ac} placeholder={placeholder} value={typeof value === "string" ? value : ""} onChange={change} />;
      break;
    }
    case "tokens": {
      const tk = (typeof block.tokenKind === "string" ? block.tokenKind : "text") as TokenKind;
      const sugg = from ? sourceChoices : suggestionChoices(x.deep(block.suggestions));
      control = <TokensInput inputId={id} tokens={Array.isArray(value) ? value.map(String) : []} kind={tk} max={maxItems(block.maxItems)} placeholder={placeholder} suggestions={sugg} onChange={(v) => change(v)} invalid={!!error} describedBy={inputProps["aria-describedby"]} onBlur={leave} autoFocus={block.autofocus === true} />;
      break;
    }
    case "multiline":
      control = <textarea {...inputProps} className="ow-input is-multiline" rows={4} placeholder={placeholder} value={typeof value === "string" ? value : ""} onChange={(e) => change(e.target.value)} />;
      break;
    case "number":
      control = <NumberInput {...inputProps} className="ow-input" dir="ltr" placeholder={placeholder} value={value} min={rules.min as number} max={rules.max as number} step={x.val(block.step) as number} onChange={change} />;
      break;
    case "stepper": {
      const step = (x.val(block.step) as number) || 1;
      const cur = typeof value === "number" ? value : 0;
      const lo = typeof rules.min === "number" ? rules.min : -Infinity;
      const hi = typeof rules.max === "number" ? rules.max : Infinity;
      control = (
        <div className="ow-stepper" role="group" aria-labelledby={`${id}-l`}>
          <button type="button" aria-label={t("ui.field.decrease", "Decrease")} disabled={cur <= lo} onClick={() => change(Math.max(lo, cur - step))}><Icon name="remove" size={18} /></button>
          <output className="ow-stepper-value">{typeof value === "number" ? value : "–"}</output>
          <button type="button" aria-label={t("ui.field.increase", "Increase")} disabled={cur >= hi} onClick={() => change(Math.min(hi, cur + step))}><Icon name="add" size={18} /></button>
        </div>
      );
      break;
    }
    case "slider":
      control = (
        <div className="ow-slider">
          <input {...inputProps} type="range" min={typeof rules.min === "number" ? rules.min : 0} max={typeof rules.max === "number" ? rules.max : 100} step={(x.val(block.step) as number) || 1} value={typeof value === "number" ? value : (rules.min as number) ?? 0} onChange={(e) => change(Number(e.target.value))} />
          <output>{typeof value === "number" ? value : ""}</output>
        </div>
      );
      break;
    case "toggle":
      control = (
        <button {...{ id, onBlur: leave }} type="button" role="switch" aria-checked={value === true} aria-labelledby={`${id}-l`} className={`ow-switch${value === true ? " is-on" : ""}`} onClick={() => change(value !== true)}>
          <span />
        </button>
      );
      break;
    case "picker":
      if (searchable) {
        const status = fromSource ? snap.status[fromSource] : undefined;
        const searchPath = typeof block.search === "string" ? block.search : undefined;
        control = (
          <Combobox
            inputId={id}
            choices={opts as Choice[]}
            value={value}
            placeholder={placeholder}
            remote={!!(from && searchPath)}
            loading={status?.loading}
            invalid={!!error}
            describedBy={inputProps["aria-describedby"]}
            onBlur={leave}
            autoFocus={block.autofocus === true}
            onQuery={searchPath ? (q) => { clearTimeout(searchTimer.current); searchTimer.current = setTimeout(() => ctrl.setState(searchPath, q), 300); } : undefined}
            onPick={(c) => change(c.value)}
            onEnd={fromSource && status?.more ? () => void ctrl.more(fromSource) : undefined}
          />
        );
      } else if (pickerStyle === "segmented") control = <Segmented options={opts} value={value} onChange={change} labelledBy={`${id}-l`} />;
      else if (pickerStyle === "inline" || pickerStyle === "wheel")
        control = (
          <div role="radiogroup" aria-labelledby={`${id}-l`} className="ow-inline-picker">
            {opts.map((o, i) => (
              <button key={i} type="button" role="radio" aria-checked={o.value === value} className="ow-inline-option" onClick={() => change(o.value)}>
                {o.icon ? <Icon name={o.icon} size={20} /> : null}
                <span>{o.label}</span>
                {o.value === value ? <Icon name="check" size={20} style={{ color: "var(--accent)" }} /> : null}
              </button>
            ))}
          </div>
        );
      else
        control = (
          <select {...inputProps} className="ow-input ow-select" value={String(opts.findIndex((o) => o.value === value))} onChange={(e) => change(opts[Number(e.target.value)]?.value ?? null)}>
            {opts.findIndex((o) => o.value === value) < 0 ? <option value="-1" disabled>{placeholder ?? ""}</option> : null}
            {opts.map((o, i) => <option key={i} value={i}>{o.label}</option>)}
          </select>
        );
      break;
    case "date": case "time":
      control = <input {...inputProps} className="ow-input" type={kind} value={typeof value === "string" ? value : ""} onChange={(e) => change(e.target.value || null)} />;
      break;
    case "datetime":
      control = <input {...inputProps} className="ow-input" type="datetime-local" step={60} value={typeof value === "string" ? value.slice(0, 16) : ""} onChange={(e) => change(e.target.value ? `${e.target.value}:00` : null)} />;
      break;
    case "color":
      control = <input {...inputProps} className="ow-color" type="color" value={typeof value === "string" && /^#[0-9a-f]{6}$/i.test(value) ? value : "#000000"} onChange={(e) => change(e.target.value)} />;
      break;
    case "file":
      control = (
        <div className="ow-files">
          <label className="ow-btn is-secondary" htmlFor={id}>{t("ui.field.chooseFile", "Choose file")}</label>
          <input {...inputProps} className="ow-sr" type="file" multiple={block.multiple === true} accept={(block.accept as string[] | undefined)?.join(",")} onChange={(e) => pickFiles(e, false)} />
          {fileNames}
        </div>
      );
      break;
    case "photo": {
      const camera = photoSource === "camera" || photoSource === "scan";
      const lib = photoSource === "library" || photoSource === "any";
      const both = photoSource === "any";
      const accept = ((block.accept as string[] | undefined) ?? ["image/*"]).join(",");
      control = (
        <div className="ow-files">
          {camera || both ? (
            <button type="button" className="ow-btn is-secondary" onClick={() => cameraInput.current?.click()}>
              <Icon name={photoSource === "scan" ? "doc" : "camera"} size={18} />
              <span>{photoSource === "scan" ? t("ui.field.scan", "Scan a document") : t("ui.field.takePhoto", "Take photo")}</span>
            </button>
          ) : null}
          {lib ? (
            <button type="button" className="ow-btn is-secondary" onClick={() => libraryInput.current?.click()}>
              <Icon name="photo" size={18} />
              <span>{both ? t("ui.field.fromLibrary", "Choose from library") : t("ui.field.choosePhoto", "Choose photo")}</span>
            </button>
          ) : null}
          {/* scanFormat (pdf or jpeg) is the phones' choice: the web takes one photo and sends it as it is */}
          <input {...(camera ? {} : inputProps)} ref={libraryInput} className="ow-sr" type="file" tabIndex={-1} aria-hidden={camera ? true : undefined} multiple={block.multiple === true && !camera} accept={accept} onChange={(e) => pickFiles(e, false)} data-source="library" />
          <input {...(camera ? inputProps : {})} ref={cameraInput} className="ow-sr" type="file" tabIndex={-1} accept="image/*" capture="environment" onChange={(e) => pickFiles(e, true)} data-source="camera" />
          {fileNames}
        </div>
      );
      break;
    }
    default:
      control = null;
  }
  return (
    <Frame block={block} className={`ow-field${stack ? " is-stack" : ""}${kind === "toggle" || kind === "stepper" ? " is-compact" : ""}${error ? " has-error" : ""}`}>
      <label className="ow-field-label" id={`${id}-l`} htmlFor={kind === "toggle" || kind === "stepper" ? undefined : id}>{label}{rules.required ? <span aria-hidden className="ow-req"> *</span> : null}</label>
      <div className="ow-field-control" data-field={fieldName}>{control}</div>
      {error || help ? <div id={`${id}-d`} className={error ? "ow-field-error" : "ow-field-help"} role={error ? "alert" : undefined}>{error || help}</div> : null}
    </Frame>
  );
}

function NumberInput({ value, onChange, ...p }: { value: Json; onChange: (v: Json) => void } & Record<string, unknown>) {
  const [text, setText] = useState(typeof value === "number" ? String(value) : "");
  const last = useRef(value);
  useEffect(() => {
    if (value !== last.current) {
      last.current = value;
      setText(typeof value === "number" ? String(value) : "");
    }
  }, [value]);
  return (
    <input {...p} type="number" inputMode="decimal" value={text} onChange={(e) => {
      setText(e.target.value);
      const n = e.target.value === "" ? null : Number(e.target.value);
      last.current = Number.isFinite(n as number) ? n : null;
      onChange(last.current as Json);
    }} />
  );
}

/** A masked input with a show/hide eye (README § 4.12.1): no autocorrect, capitals, suggestions or spell check. */
function SecretInput({ value, onChange, autoComplete, ...p }: { value: string; onChange: (v: Json) => void; autoComplete: string } & Record<string, unknown>) {
  const [shown, setShown] = useState(false);
  return (
    <div className="ow-secret">
      <input {...p} className="ow-input" dir="ltr" type={shown ? "text" : "password"} autoComplete={autoComplete} autoCorrect="off" autoCapitalize="off" spellCheck={false} data-1p-ignore={autoComplete === "off" ? "" : undefined} value={value} onChange={(e) => onChange(e.target.value)} />
      <button type="button" className="ow-secret-eye" aria-pressed={shown} aria-label={shown ? t("ui.secret.hide", "Hide password") : t("ui.secret.show", "Show password")} onClick={() => setShown((v) => !v)}>
        <Icon name={shown ? "eyeOff" : "eye"} size={20} />
      </button>
    </div>
  );
}

// ---- buttons and menus ---------------------------------------------------------------------------

export function Segmented({ options, value, onChange, labelledBy, label }: { options: Option[]; value: Json; onChange: (v: Json) => void; labelledBy?: string; label?: string }) {
  const key = (e: React.KeyboardEvent, i: number) => {
    const d = (getComputedStyle(e.currentTarget).direction === "rtl" ? -1 : 1) * (e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0) || (e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0);
    if (!d) return;
    e.preventDefault();
    const n = options[(i + d + options.length) % options.length];
    if (n) {
      onChange(n.value);
      requestAnimationFrame(() => (e.currentTarget.parentElement?.querySelectorAll("button")[(i + d + options.length) % options.length] as HTMLElement | undefined)?.focus());
    }
  };
  return (
    <div className="ow-segmented" role="radiogroup" aria-labelledby={labelledBy} aria-label={label}>
      {options.map((o, i) => (
        <button key={i} type="button" role="radio" aria-checked={o.value === value} tabIndex={o.value === value || (i === 0 && !options.some((q) => q.value === value)) ? 0 : -1} className={o.value === value ? "is-on" : undefined} onClick={() => onChange(o.value)} onKeyDown={(e) => key(e, i)}>
          {o.icon ? <Icon name={o.icon} size={16} /> : null}
          {o.label}
        </button>
      ))}
    </div>
  );
}

function SegmentedBlock({ block }: BlockProps) {
  const x = useEval();
  const run = useRun();
  const { ctrl, snap } = useScreen();
  const bind = String(block.bind);
  const opts = optionsOf(x, block.options);
  const value = (getPath(snap.state, bind) ?? opts[0]?.value ?? null) as Json;
  return (
    <Frame block={block} className="ow-segmented-block">
      <Segmented options={opts} value={value} label={block.a11y?.label as string | undefined} onChange={(v) => {
        ctrl.setState(bind, v);
        if (block.onChange) void run(block.onChange, { event: { value: v } });
      }} />
    </Frame>
  );
}

function Button({ block }: BlockProps) {
  const x = useEval();
  const run = useRun();
  const [busy, setBusy] = useState(false);
  const style = String(x.val(block.style) ?? "secondary");
  const size = String(x.val(block.size) ?? "regular");
  const label = str(x.val(block.label));
  const icon = x.val(block.icon);
  const iconOnly = block.iconOnly === true;
  const off = block.disabled !== undefined && truthyJson(x.val(block.disabled));
  const sc = useShortcut(typeof block.shortcut === "string" ? block.shortcut : undefined, () => void run(block.action), !off);
  const tip = sc.glyphs ? `${label} (${sc.glyphs})` : iconOnly ? label : undefined;
  return (
    <Frame block={block} as="button" native className={`ow-btn is-${style} is-${size}${iconOnly ? " is-icon" : ""}`} attrs={{
      type: "button",
      title: tip,
      "aria-keyshortcuts": sc.aria,
      "aria-label": iconOnly ? label : undefined,
      "aria-busy": busy || undefined,
      onClick: async () => {
        if (busy) return;
        setBusy(true);
        try { await run(block.action); } finally { setBusy(false); }
      },
    }}>
      {typeof icon === "string" ? <Icon name={icon} size={iconOnly ? 20 : size === "small" ? 16 : 18} /> : null}
      {iconOnly ? null : <span>{label}</span>}
    </Frame>
  );
}

function MenuButton({ block }: BlockProps) {
  const x = useEval();
  const run = useRun();
  const menu = useMenuState();
  const style = String(x.val(block.style) ?? "secondary");
  const label = str(x.val(block.label));
  const icon = x.val(block.icon);
  const iconOnly = block.iconOnly === true;
  const items = resolveMenu(block.items as never, x.val);
  return (
    <Frame block={block} as="button" native className={`ow-btn is-${style}${iconOnly ? " is-icon" : ""}`} attrs={{
      type: "button",
      title: iconOnly ? label : undefined,
      "aria-label": iconOnly ? label : undefined,
      "aria-haspopup": "menu",
      "aria-expanded": !!menu.anchor,
      onClick: (e: React.MouseEvent<HTMLElement>) => menu.openAt({ el: e.currentTarget }),
    }}>
      {typeof icon === "string" ? <Icon name={icon} size={18} /> : null}
      {iconOnly ? null : <span>{label}</span>}
      <MenuShortcuts items={items} run={(a) => void run(a)} />
      {menu.anchor ? <Menu items={items} anchor={menu.anchor} onClose={menu.close} onPick={(a) => { menu.close(); void run(a); }} /> : null}
    </Frame>
  );
}

// ---- tabs: the shell's places (the sidebar from 768 × 500, the phone's floating tab bar below) ------------

type TabItem = { id: string; label: string; icon: string; body: Block; badge?: string };

function Tabs({ block }: BlockProps) {
  const x = useEval();
  const { ctrl, snap } = useScreen();
  const tabs = ((block.tabs as TabItem[]) ?? []).slice(0, 12);
  const narrow = useCompact();
  const [moreOpen, setMoreOpen] = useState(false);
  const places = useContext(PlacesContext);
  const side = useSidebar();
  // the first page's places go to the shell's sidebar (app-shell.md); a tabs block anywhere else draws its own list
  const inSide = !!places?.slot && !narrow;
  // phone width: the first four and a "More" tab listing the rest (README § 4.3)
  const shownTabs = !inSide && narrow && tabs.length > 5 ? tabs.slice(0, 4) : tabs;
  const rest = tabs.slice(shownTabs.length);
  const bind = typeof block.bind === "string" ? block.bind : undefined;
  const [local, setLocal] = useState(tabs[0]?.id);
  const current = (bind ? str(getPath(snap.state, bind) as Json) : local) || tabs[0]?.id;
  const select = (id: string) => {
    if (bind) ctrl.setState(bind, id);
    else setLocal(id);
    if (places?.covered) places.toRoot();
  };
  const selectRef = useRef(select);
  selectRef.current = select;
  const active = tabs.find((tb) => tb.id === current) ?? tabs[0];
  const baseId = useId();
  const hasSettings = tabs.some((tb) => tb.id === "settings");
  useEffect(() => {
    if (!places) return;
    places.claim(inSide, hasSettings ? () => selectRef.current("settings") : undefined);
    return () => places.claim(false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [places?.claim, inSide, hasSettings]);
  const moreOn = rest.some((tb) => tb.id === active?.id);
  const { list, ind } = useSlider(moreOn ? "more" : active?.id, inSide ? "y" : "x");
  // env.width/height: the page's own space, without the tab bar or the side list (README § 5.6)
  const [panel, setPanel] = useState<HTMLDivElement | null>(null);
  useTabPageSize(panel);
  const key = (e: React.KeyboardEvent, i: number) => {
    const next = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
    if (!next) return;
    e.preventDefault();
    const n = shownTabs[(i + next + shownTabs.length) % shownTabs.length]!;
    select(n.id);
    requestAnimationFrame(() => document.getElementById(`${baseId}-${n.id}`)?.focus());
  };
  const closed = inSide && side === "closed";
  const tablist = (
    <div ref={list} className={inSide ? "ow-side-list" : "ow-tablist"} role="tablist" aria-orientation={inSide ? "vertical" : "horizontal"} aria-label={t("ui.places", "Places")}>
      <span ref={ind} className="ow-slide-ind" aria-hidden />
      {shownTabs.map((tb, i) => {
        const on = tb.id === active?.id;
        const label = str(x.val(tb.label));
        const badge = tb.badge !== undefined ? str(x.val(tb.badge)) : "";
        return (
          <button key={tb.id} id={`${baseId}-${tb.id}`} type="button" role="tab" aria-selected={on} aria-controls={`${baseId}-panel`} aria-label={inSide ? undefined : label} title={closed ? label : undefined} tabIndex={on ? 0 : -1} data-active={on} className={on ? "is-on" : undefined} onClick={() => select(tb.id)} onKeyDown={(e) => key(e, i)}>
            <Icon name={tb.icon} size={inSide ? 20 : 22} />
            <span className="ow-place-label">{label}</span>
            {badge ? <span className="ow-count">{badge}</span> : null}
          </button>
        );
      })}
      {rest.length ? (
        <button type="button" role="tab" aria-selected={moreOn} aria-label={t("ui.more", "More")} aria-haspopup="dialog" aria-expanded={moreOpen} tabIndex={moreOn ? 0 : -1} data-active={moreOn} className={moreOn ? "is-on" : undefined} onClick={() => setMoreOpen(true)}>
          <Icon name="more" size={22} />
          <span className="ow-place-label">{t("ui.more", "More")}</span>
        </button>
      ) : null}
    </div>
  );
  // the phone's More (brand.md § Phone): a bottom sheet with every other place, the open one black
  const moreSheet = rest.length ? (
    <Modal open={moreOpen} onClose={() => setMoreOpen(false)} className="ow-sheet ow-more-sheet" labelledBy={`${baseId}-more`}>
      <div className="ow-more-head">
        <h2 id={`${baseId}-more`}>{t("ui.more", "More")}</h2>
        <button type="button" className="ow-more-close" aria-label={t("ui.close", "Close")} onClick={() => setMoreOpen(false)}>
          <Icon name="close" size={18} />
        </button>
      </div>
      <div className="ow-more-list">
        {rest.map((tb) => (
          <button key={tb.id} type="button" className={tb.id === active?.id ? "is-on" : undefined} aria-current={tb.id === active?.id ? "page" : undefined} onClick={() => { setMoreOpen(false); select(tb.id); }}>
            <Icon name={tb.icon} size={22} />
            <span>{str(x.val(tb.label))}</span>
            <Icon name="chevronEnd" size={16} />
          </button>
        ))}
      </div>
    </Modal>
  ) : null;
  return (
    <Frame block={block} className={`ow-tabs${inSide ? " is-in-side" : ""}`}>
      {inSide ? createPortal(tablist, places!.slot!) : tablist}
      {inSide ? null : moreSheet}
      <div ref={setPanel} className="ow-tabpanel" id={`${baseId}-panel`} role="tabpanel" aria-labelledby={active ? `${baseId}-${active.id}` : undefined}>
        <PlacesContext.Provider value={null}>{active ? <Slot key={active.id} block={active.body} /> : null}</PlacesContext.Provider>
      </div>
    </Frame>
  );
}

/** Reports a tabs block's page as the body's space while it is drawn (EnvStore `setTabPage`): its content box, so
 * above the phone's floating tab bar and accessory (the panel's bottom padding reserves them), as on the iPhone. */
function useTabPageSize(el: HTMLElement | null) {
  const { env } = useApp();
  useEffect(() => {
    if (!el) return;
    const measure = () => {
      const r = el.getBoundingClientRect();
      const pad = parseFloat(getComputedStyle(el).paddingBlockEnd) || 0;
      // a screen under another one is hidden (0 × 0): the one in front's size is the body's then
      env.setTabPage(r.width > 0 || r.height > 0 ? [r.width, Math.max(0, r.height - pad)] : null);
    };
    measure();
    const ro = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
    ro?.observe(el);
    return () => {
      ro?.disconnect();
      env.setTabPage(null);
    };
  }, [el, env]);
}

register({ form: Form, field: Field, button: Button, menuButton: MenuButton, segmented: SegmentedBlock, tabs: Tabs });
void evDeep; void Kids; void ScopeContext;
