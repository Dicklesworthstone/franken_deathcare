import { icon } from "./parts";

export const origin = "https://franken-deathcare.com";
export const repo = "https://github.com/Dicklesworthstone/franken_deathcare";
export const planUrl = `${repo}/blob/main/COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md`;
export const readmeUrl = `${repo}#readme`;
export const escape = (s: string) =>
  s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");

export const flamePath = "M12 2.6c3.5 4.1 5.3 7.1 5.3 10.2a5.3 5.3 0 0 1-10.6 0c0-3.1 1.8-6.1 5.3-10.2z";
/** The mark: a niche with a light in it. */
export const mark = `<svg class="mark" viewBox="0 0 32 32" aria-hidden="true"><path class="niche" d="M5 28.5V15a11 11 0 0 1 22 0v13.5"/><path class="sill" d="M2.5 28.5h27"/><path class="light" d="M16 11.4c2.7 3.2 4 5.5 4 7.9a4 4 0 0 1-8 0c0-2.4 1.3-4.7 4-7.9z"/></svg>`;

export interface Shell {
  title: string;
  path: string;
  body: string;
  description?: string;
  nav?: string;
  head?: string;
  solid?: boolean;
  /** The id the page opens at: a chapter's own page is the whole site, opened at the chapter. */
  start?: string;
  share: { src: string; wide?: string; alt: string };
  version: (file: string) => string;
}

export const tagline =
  "An open-source simulation of funeral homes, crematories and cemeteries, built so AI agents can manage one while people keep every act that needs a signature. Written in Rust. In development, simulation only.";

const site = () =>
  [
    ["/", "Overview"],
    [planUrl, "The plan"],
    [readmeUrl, "README"],
  ]
    .map(([to, label]) => `<a href="${to}">${label}</a>`)
    .join("");

export function shell(o: Shell) {
  const description = o.description ?? tagline;
  const full = o.path === "/" ? o.title : `${o.title} · FrankenDeathcare`;
  const meta = [
    `<meta name="description" content="${escape(description)}">`,
    o.path === "/404/" ? '<meta name="robots" content="noindex">' : `<link rel="canonical" href="${origin + o.path}">`,
    '<meta property="og:type" content="website"><meta property="og:site_name" content="FrankenDeathcare">',
    `<meta property="og:title" content="${escape(full)}"><meta property="og:description" content="${escape(description)}">`,
    `<meta property="og:url" content="${origin + o.path}"><meta property="og:image" content="${origin + o.share.src}">`,
    '<meta property="og:image:type" content="image/jpeg"><meta property="og:image:width" content="1200"><meta property="og:image:height" content="630">',
    `<meta property="og:image:alt" content="${escape(o.share.alt)}"><meta name="twitter:card" content="summary_large_image">`,
    `<meta name="twitter:title" content="${escape(full)}"><meta name="twitter:description" content="${escape(description)}">`,
    `<meta name="twitter:image" content="${origin + (o.share.wide ?? o.share.src)}"><meta name="twitter:image:alt" content="${escape(o.share.alt)}">`,
  ].join("");
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"><meta name="theme-color" content="#0b0c0e"><title>${escape(full)}</title>${meta}<link rel="icon" href="/icon.svg" type="image/svg+xml"><link rel="preload" href="/fonts/serif-latin.woff2" as="font" type="font/woff2" crossorigin><link rel="preload" href="/fonts/inter-latin.woff2" as="font" type="font/woff2" crossorigin><link rel="stylesheet" href="${o.version("/site.css")}">${o.head ?? ""}<noscript><style>.hero-map,.hero-note{display:none}</style></noscript><script type="module" src="${o.version("/site.js")}"></script></head>
<body class="${o.solid ? "solid" : ""}"${o.start ? ` data-start="${o.start}"` : ""}><a class="skip" href="#${o.start ?? "main"}">Skip to content</a><header class="top"><div class="bar"><a href="/" class="brand">${mark}<span>FrankenDeathcare</span></a><nav class="chapters" aria-label="${o.nav ? "Chapters" : "Site"}">${o.nav ?? site()}</nav><div class="tools"><a class="btn sm" href="${planUrl}">The plan</a><a class="btn go sm" href="${repo}">GitHub${icon("out")}</a><details class="menu"><summary aria-label="Menu">${icon("menu")}</summary><nav aria-label="Menu">${(o.nav ?? "") + site()}<a class="btn go" href="${repo}">GitHub${icon("out")}</a></nav></details></div></div><span class="progress" aria-hidden="true"><i></i></span></header>
<main id="main">${o.body}</main>
<footer class="end"><div class="wrap"><div class="end-brand"><a href="/" class="brand">${mark}<span>FrankenDeathcare</span></a><p>A research simulation with synthetic people and cases. It gives no legal, tax, investment or funeral advice, and no company named or measured on this site is affiliated with it.</p></div><nav aria-label="Footer"><a href="${planUrl}">The plan</a><a href="${readmeUrl}">README</a><a href="${repo}">Source code</a><a href="${repo}/blob/main/LICENSE">MIT with the OpenAI/Anthropic rider</a></nav></div></footer></body></html>`;
}
