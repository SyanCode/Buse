import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import type { Spool } from "./bridge";
import { Icon, type IconName } from "./icons";
import { useSpeech } from "./text";

interface ButtonProps {
  children: ReactNode;
  onClick: () => void;
  icon?: IconName;
  kind?: "main" | "plain" | "quiet" | "danger";
  disabled?: boolean;
  large?: boolean;
}

export function Button({ children, onClick, icon, kind = "plain", disabled, large }: ButtonProps) {
  return (
    <button
      type="button"
      className={`button ${kind}${large ? " large" : ""}`}
      onClick={onClick}
      disabled={disabled}
    >
      {icon && <Icon name={icon} />}
      {children}
    </button>
  );
}

export function IconButton(props: {
  icon: IconName;
  label: string;
  onClick: () => void;
  pressed?: boolean;
  text?: string;
}) {
  return (
    <button
      type="button"
      className="button quiet square"
      onClick={props.onClick}
      aria-label={props.label}
      aria-pressed={props.pressed}
      title={props.label}
    >
      <Icon name={props.icon} />
      {props.text}
    </button>
  );
}

/** A panel over the window. The browser keeps the focus inside, and Escape closes it. */
export function Sheet(props: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  wide?: boolean;
  center?: boolean;
}) {
  const { t } = useSpeech();
  const dialog = useRef<HTMLDialogElement>(null);
  const title = useId();
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  return (
    <dialog
      ref={dialog}
      className={`sheet${props.wide ? " wide" : ""}${props.center ? " center" : ""}`}
      aria-labelledby={title}
      onCancel={(event) => {
        event.preventDefault();
        props.onClose();
      }}
      onMouseDown={(event) => event.target === event.currentTarget && props.onClose()}
    >
      <header>
        <h2 id={title}>{props.title}</h2>
        {!props.center && <IconButton icon="block" label={t.close} onClick={props.onClose} />}
      </header>
      <div className="sheet-body">{props.children}</div>
    </dialog>
  );
}

export function Field(props: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  hint?: string | undefined;
  type?: "text" | "password" | "number";
  min?: number;
  max?: number;
  placeholder?: string;
  autoFocus?: boolean;
  invalid?: boolean;
}) {
  const id = useId();
  return (
    <div className="field">
      <label htmlFor={id}>{props.label}</label>
      <input
        id={id}
        type={props.type ?? "text"}
        value={props.value}
        min={props.min}
        max={props.max}
        placeholder={props.placeholder}
        autoFocus={props.autoFocus}
        autoComplete="off"
        spellCheck={false}
        aria-invalid={props.invalid}
        aria-describedby={props.hint ? `${id}-hint` : undefined}
        onChange={(event) => props.onChange(event.target.value)}
      />
      {props.hint && (
        <p id={`${id}-hint`} className="hint">
          {props.hint}
        </p>
      )}
    </div>
  );
}

export function Select<T extends string>(props: {
  label: string;
  value: T;
  options: [T, string][];
  onChange: (value: T) => void;
}) {
  const id = useId();
  return (
    <div className="field">
      <label htmlFor={id}>{props.label}</label>
      <select
        id={id}
        value={props.value}
        onChange={(event) => props.onChange(event.target.value as T)}
      >
        {props.options.map(([value, name]) => (
          <option key={value} value={value}>
            {name}
          </option>
        ))}
      </select>
    </div>
  );
}

export function Switch(props: {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  hint?: string;
}) {
  const hint = useId();
  return (
    <div className="switch">
      <label>
        <input
          type="checkbox"
          checked={props.checked}
          aria-describedby={props.hint ? hint : undefined}
          onChange={(event) => props.onChange(event.target.checked)}
        />
        {props.label}
      </label>
      {props.hint && (
        <p id={hint} className="hint">
          {props.hint}
        </p>
      )}
    </div>
  );
}

/** One choice among a few, each said in full. */
export function Choices<T extends string>(props: {
  title: string;
  value: T;
  options: { value: T; name: string; about: string; extra?: string | null }[];
  onChange: (value: T) => void;
}) {
  const name = useId();
  const chosen = props.options.find((option) => option.value === props.value);
  return (
    <fieldset className="choices">
      <legend>{props.title}</legend>
      <div className="options">
        {props.options.map((option) => (
          <label key={option.value}>
            <input
              type="radio"
              name={name}
              checked={option.value === props.value}
              onChange={() => props.onChange(option.value)}
            />
            <span>{option.name}</span>
            {option.extra && <small>{option.extra}</small>}
          </label>
        ))}
      </div>
      <p className="hint">{chosen?.about}</p>
    </fieldset>
  );
}

/** A colour alone says nothing: the name of the spool is always next to it. */
export function Swatch({ spool }: { spool: Pick<Spool, "color" | "transparent"> }) {
  return (
    <span
      className={`swatch${spool.transparent ? " transparent" : ""}`}
      style={spool.transparent ? undefined : { backgroundColor: `#${spool.color}` }}
    />
  );
}

export function Notice(props: {
  level: "ok" | "warn" | "block";
  children: ReactNode;
  action?: ReactNode;
}) {
  const { t } = useSpeech();
  return (
    <div className={`notice ${props.level}`} role={props.level === "block" ? "alert" : "status"}>
      <Icon name={props.level} label={t.check.levels[props.level]} />
      <div>{props.children}</div>
      {props.action}
    </div>
  );
}

export function Progress({ value, label }: { value: number | null; label: string }) {
  return (
    <div className="progress">
      <progress {...(value === null ? {} : { value })} max={1} aria-label={label} />
      <p>{label}</p>
    </div>
  );
}

/** The current time, read again at this pace. Stops when `every` is null. */
export function useNow(every: number | null): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    if (every === null) return;
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), every);
    return () => clearInterval(timer);
  }, [every]);
  return now;
}

export function CopyButton({ text }: { text: string }) {
  const { t } = useSpeech();
  const [copied, setCopied] = useState(false);
  return (
    <Button
      icon={copied ? "ok" : "copy"}
      onClick={() => void navigator.clipboard.writeText(text).then(() => setCopied(true))}
    >
      {copied ? t.prefs.copied : t.prefs.copy}
    </Button>
  );
}
