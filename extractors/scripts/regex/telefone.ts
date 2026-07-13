export default function normalize(raw: string): string {
  return raw.replace(/\D/g, "");
}
