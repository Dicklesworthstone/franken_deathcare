/** Five attempts to forge a signature, each a test in the repository that passes only if the compiler refuses the code. */
import { $, embedded, esc, picker, reveal } from "./lib";

export interface Attempt {
  id: string;
  name: string;
  code: string;
  rust: string;
  says: string;
}
/** Just enough colour for the Rust in these snippets. */
export const rust = (s: string) =>
  esc(s).replace(/(\/\/.*)|\b(use|fn|let|as|struct|pub|const)\b|\b([A-Z][A-Za-z0-9]*)\b/g, (m, note, word, type) =>
    note ? `<i class="n">${m}</i>` : word ? `<i class="k">${m}</i>` : type ? `<i class="t">${m}</i>` : m,
  );

export const view = (a: Attempt) =>
  `<pre class="code" tabindex="0" aria-label="Rust source"><code>${rust(a.rust)}</code></pre><div class="compiler"><p><b>error[${a.code}]</b> The code doesn’t compile, so the test passes.</p><p>${esc(a.says)}</p></div>`;

export default function mount(root: HTMLElement) {
  const attempts = embedded<Attempt[]>(root, "attempts");
  const out = $(root, "[data-out]");
  picker(root, (id) => {
    out.innerHTML = view(attempts.find((a) => a.id === id)!);
    reveal(out);
  });
}
