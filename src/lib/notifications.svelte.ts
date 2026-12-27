import { alertTone, notificationTone } from "./sounds.svelte";

// What the bell in the title bar lists. Only things that really happened are added.
export type Notice = {
  id: string;
  icon: string;
  title: string;
  text: string;
  at: number;
  read: boolean;
  page?: string;
};

const KEY = "notifications";
const KEPT = 30;

function load(): Notice[] {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(saved) ? saved : [];
  } catch {
    return [];
  }
}

export const notices = $state({ list: load() });

const save = () => localStorage.setItem(KEY, JSON.stringify(notices.list));

/** The same id replaces its earlier entry, so one thing is never listed twice. */
export function notify(notice: Omit<Notice, "at" | "read">, sound: "notification" | "alert" | "none" = "notification") {
  if (sound === "alert") alertTone();
  else if (sound === "notification") notificationTone();
  notices.list = [{ ...notice, at: Date.now(), read: false }, ...notices.list.filter((item) => item.id !== notice.id)].slice(0, KEPT);
  save();
}

export function markAllRead() {
  if (!notices.list.some((item) => !item.read)) return;
  notices.list = notices.list.map((item) => ({ ...item, read: true }));
  save();
}

export function clearNotices() {
  notices.list = [];
  save();
}
