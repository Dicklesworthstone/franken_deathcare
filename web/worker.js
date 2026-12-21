// Runs before the static assets: one canonical address, over HTTPS.
const HOST = "franken-deathcare.com";
export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const www = url.hostname === `www.${HOST}`;
    if (www || (url.hostname === HOST && url.protocol === "http:")) {
      url.hostname = HOST;
      url.protocol = "https:";
      return Response.redirect(url.href, 308);
    }
    // The last chapter used to live at /progress/.
    if (/^\/progress\/?$/.test(url.pathname)) return Response.redirect(new URL("/inside/", url).href, 301);
    return env.ASSETS.fetch(request);
  },
};
