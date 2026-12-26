import { api } from './api.ts';
import type { Report } from './bindings/Report';
import { version } from './changelog.ts';

const SHOWN = 8;

const two = (n: number) => String(n).padStart(2, '0');
const clock = (d: Date) => [d.getHours(), d.getMinutes(), d.getSeconds()].map(two).join(':');

/** What is written under the picture. Chats differ in whether they take a
 *  text next to a picture, so the text is part of the picture. */
export function reportLines(report: Report, place: string, now: Date): string[] {
  const day = [now.getFullYear(), two(now.getMonth() + 1), two(now.getDate())].join('-');
  const problems = report.problems.slice(0, SHOWN).map((p) => {
    const times = p.times > 1 ? ` (${p.times}번)` : '';
    return `${clock(new Date(p.at))}${times} ${p.text.replace(/\s+/g, ' ')}`;
  });
  return [
    `POE2 Companion ${version}, 화면 ${place}, ${day} ${clock(now)}`,
    ...(report.error ? [`화면 없음: ${report.error}`] : []),
    ...(problems.length ? ['오류 기록 (최근 것부터)', ...problems] : ['오류 기록 없음'])
  ];
}

/** Breaks `text` so that every line fits, at any letter: paths have no spaces. */
export function wrapped(text: string, fits: (line: string) => boolean): string[] {
  const lines: string[] = [];
  let line = '';
  for (const letter of text) {
    if (line && !fits(line + letter)) {
      lines.push(line);
      line = letter.trimStart();
    } else line += letter;
  }
  return line ? [...lines, line] : lines;
}

async function load(address: string): Promise<HTMLImageElement> {
  const image = new Image();
  image.src = address;
  await image.decode();
  return image;
}

async function draw(report: Report): Promise<string> {
  const picture = report.picture ? await load(report.picture) : null;
  const width = Math.max(picture?.width ?? 0, 380 * devicePixelRatio);
  // Chats shrink wide pictures, and the text has to stay legible.
  const size = Math.round(Math.max(13 * devicePixelRatio, width / 90));
  const [gap, row] = [size, Math.round(size * 1.5)];
  const canvas = document.createElement('canvas');
  const pen = canvas.getContext('2d')!;
  const font = `${size}px 'Pretendard Variable', 'Malgun Gothic', sans-serif`;
  pen.font = font;
  const place = location.pathname;
  const lines = reportLines(report, place, new Date()).flatMap((text) =>
    wrapped(text, (line) => pen.measureText(line).width <= width - gap * 2)
  );
  const top = picture?.height ?? 0;
  canvas.width = width;
  canvas.height = top + gap * 2 + lines.length * row;
  pen.fillStyle = '#181410';
  pen.fillRect(0, 0, canvas.width, canvas.height);
  if (picture) pen.drawImage(picture, 0, 0);
  // Changing the size has reset the font.
  pen.font = font;
  pen.fillStyle = '#e2dbce';
  pen.textBaseline = 'middle';
  lines.forEach((line, i) => pen.fillText(line, gap, top + gap + (i + 0.5) * row));
  return canvas.toDataURL('image/png').replace(/^.*,/, '');
}

/** Puts a picture of this window, with the version and the latest failures
 *  under it, on the clipboard. */
export async function copyReport(): Promise<void> {
  await api.copyReport(await draw(await api.takeReport()));
}
