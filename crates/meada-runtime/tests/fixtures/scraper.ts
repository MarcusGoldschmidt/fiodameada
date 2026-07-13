const doc = await meada.scraper.get("https://example.com");
const links = doc.select("a");
console.log(`links=${links.length}`);
