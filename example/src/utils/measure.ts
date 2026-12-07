import { BOARD_DOCUMENT } from "constants/BOARD_DOCUMENT";

const ROUND_TRIPS = 30;
const RECONNECTS = 5;

/** The pause between probes, in milliseconds, so one probe's traffic doesn't queue behind the last's. */
const PROBE_PAUSE = 200;

/** How long this phone stays offline before each reconnect, in milliseconds: the other phone sees the link go at once. */
const OFFLINE_PAUSE = 2000;

/** How long a probe may take to come back before the measurement gives up, in milliseconds. */
const PROBE_TIMEOUT = 15_000;

const sleep = (milliseconds: number) =>
  new Promise<void>((resolve) => {
    setTimeout(resolve, milliseconds);
  });

const sendProbe = () =>
  BOARD_DOCUMENT.probes.add({
    sender: BOARD_DOCUMENT.network.get().id,
    isEchoed: false,
  });

/** Resolves once another phone has echoed the probe `key`, and deletes it. */
const echoOf = async (key: string) => {
  const probe = BOARD_DOCUMENT.probes.item(key);
  let stop: () => void = () => undefined;
  const echoed = new Promise<void>((resolve) => {
    stop = probe.subscribe(() => {
      if (probe.get()?.isEchoed === true) {
        resolve();
      }
    });
  });
  const timedOut = sleep(PROBE_TIMEOUT).then(() => {
    throw new Error("No other phone echoed the probe. Is one linked?");
  });
  try {
    await Promise.race([echoed, timedOut]);
  } finally {
    stop();
    probe.delete();
  }
};

/** Milliseconds from adding a probe here to seeing another phone's echo of it. */
const roundTrip = async () => {
  const start = performance.now();
  const key = sendProbe();
  await echoOf(key);
  return performance.now() - start;
};

/** Milliseconds from coming back online, with an edit made while offline, to seeing another phone's echo of it. */
const reconnect = async () => {
  const { network } = BOARD_DOCUMENT;
  network.setOnline(false);
  await sleep(OFFLINE_PAUSE);
  const key = sendProbe();
  const start = performance.now();
  network.setOnline(true);
  await echoOf(key);
  return performance.now() - start;
};

/** Runs `step` `count` times, one after another, since each must have the network to itself. */
const repeat = async (
  count: number,
  step: () => Promise<number>,
  pause: number
) => {
  const samples: number[] = [];
  for (let index = 0; index < count; index += 1) {
    samples.push(await step());
    await sleep(pause);
  }
  return samples;
};

const percentile = (samples: number[], share: number) => {
  const sorted = samples.toSorted((first, second) => first - second);
  return (
    sorted[Math.min(sorted.length - 1, Math.ceil(share * sorted.length) - 1)] ??
    0
  );
};

/** The median, the 95th percentile and the slowest, in milliseconds to `digits` decimals. */
const summarize = (samples: number[], digits: number) => {
  const at = (share: number) => percentile(samples, share).toFixed(digits);
  return `${at(0.5)} ms median · ${at(0.95)} p95 · ${at(1)} max`;
};

/**
 * Times what the post reports, with another phone linked: an edit's way to the other phone, as half a round trip of
 * probes, and the way back from offline to merged. Both include each phone's JavaScript taking the edit in; the screen
 * follows within a frame.
 */
export const measure = async () => {
  const halves = (await repeat(ROUND_TRIPS, roundTrip, PROBE_PAUSE)).map(
    (trip) => trip / 2
  );
  const reconnects = await repeat(RECONNECTS, reconnect, PROBE_PAUSE);
  return [
    `Edit → other phone: ${summarize(halves, 1)}`,
    `Offline → merged: ${summarize(reconnects, 0)}`,
  ].join("\n");
};
