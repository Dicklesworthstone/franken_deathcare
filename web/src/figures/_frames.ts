/** Long work done a slice per frame, so that the page goes on drawing and answering while it runs. */

const later = (globalThis as { scheduler?: { yield?: () => Promise<void> } }).scheduler;

/** Resolves as soon as the page has drawn its next frame. Called in the frame callback, `scheduler.yield()` resumes
 *  after the drawing and ahead of the other figures' waiting work; where there is none, a message resumes as a task
 *  in its turn (a nested timeout would wait at least 4 ms each time). */
export function afterFrame(): Promise<void> {
  return new Promise<void>((go) =>
    requestAnimationFrame(() => {
      if (later?.yield) return void later.yield().then(go);
      const { port1, port2 } = new MessageChannel();
      port1.onmessage = () => {
        port1.close();
        go();
      };
      port2.postMessage(0);
    }),
  );
}

/** Steps `work` for about `slice` ms a frame until it is done, and gives what it returns. */
export async function spread<T>(work: Iterator<unknown, T>, slice = 6): Promise<T> {
  for (;;) {
    const due = performance.now() + slice;
    for (;;) {
      const step = work.next();
      if (step.done) return step.value;
      if (performance.now() >= due) break;
    }
    await afterFrame();
  }
}
