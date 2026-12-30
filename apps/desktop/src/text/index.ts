import { createContext, useContext } from "react";
import { typography, type Language } from "../format";
import { en } from "./en";
import { fr, type Text } from "./fr";

/** Applies French typography to every text, the ones made by functions included. */
function typeset<T>(value: T): T {
  if (typeof value === "string") return typography(value) as T;
  if (typeof value === "function") {
    return ((...args: unknown[]) => typeset(value(...args))) as T;
  }
  if (Array.isArray(value)) return value.map(typeset) as T;
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, typeset(item)])) as T;
  }
  return value;
}

const TEXTS: Record<Language, Text> = { fr: typeset(fr), en: typeset(en) };

export interface Speech {
  t: Text;
  language: Language;
}

export const speech = (language: Language): Speech => ({ t: TEXTS[language], language });

/** English for everyone whose system is not in French. */
export const systemLanguage = (): Language => (navigator.language.startsWith("fr") ? "fr" : "en");

export const SpeechContext = createContext<Speech>(speech("fr"));
export const useSpeech = () => useContext(SpeechContext);
