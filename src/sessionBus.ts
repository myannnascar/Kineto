// Playback-state bus: Rust reports watch progress to the server (session
// module); this module republishes it so the poster wall / episode rows /
// 继续观看 row refresh the moment playback stops — no manual reload.
// DTO fields stay server-shaped (PascalCase).
import { listen } from "@tauri-apps/api/event";
import { useSyncExternalStore } from "react";
import { api } from "./api";
import type { UserItemData } from "./types";

type Payload = { itemId: string; positionTicks: number };

const overrides = new Map<string, UserItemData>();
const subs = new Set<() => void>();
const stopped = new Set<(itemId: string) => void>();
let started = false;

function publish() {
  subs.forEach((f) => f());
}

/** Call once from the main window root. */
export function startSessionBus(): void {
  if (started) return;
  started = true;

  // 5s progress tick: move the bar immediately, no HTTP.
  listen<Payload>("session-progress", (e) => {
    const { itemId, positionTicks } = e.payload;
    const prev = overrides.get(itemId);
    overrides.set(itemId, {
      Played: prev?.Played ?? false,
      PlaybackPositionTicks: positionTicks,
    });
    publish();
  });

  // PlaybackStopped reached the server → authoritative UserData re-read.
  listen<Payload>("session-changed", async (e) => {
    const { itemId, positionTicks } = e.payload;
    const prev = overrides.get(itemId);
    overrides.set(itemId, {
      Played: prev?.Played ?? false,
      PlaybackPositionTicks: positionTicks,
    });
    publish();
    try {
      const it = await api.item(itemId);
      if (it?.UserData) {
        overrides.set(itemId, it.UserData);
        publish();
      }
    } catch {
      /* keep the client-side value */
    }
    stopped.forEach((f) => f(itemId));
  });
}

/** Subscribe a card to its item's live playback state. */
export function useSessionOverride(itemId: string): UserItemData | undefined {
  return useSyncExternalStore(
    (cb) => {
      subs.add(cb);
      return () => subs.delete(cb);
    },
    () => overrides.get(itemId),
  );
}

/** Merge the live override over the item's server UserData (override wins). */
export function effectiveUserData(
  itemUserData: UserItemData | undefined,
  override: UserItemData | undefined,
): UserItemData | undefined {
  if (!override) return itemUserData;
  return {
    Played: override.Played ?? itemUserData?.Played ?? false,
    PlaybackPositionTicks:
      override.PlaybackPositionTicks ?? itemUserData?.PlaybackPositionTicks ?? 0,
  };
}

/** React to a finished/stopped session (e.g. reload the 继续观看 row). */
export function onPlaybackStopped(cb: (itemId: string) => void): () => void {
  stopped.add(cb);
  return () => stopped.delete(cb);
}
