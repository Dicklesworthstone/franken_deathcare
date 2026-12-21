declare module "virtual:figures" {
  export const figures: Record<string, undefined | (() => Promise<{ default: (el: HTMLElement) => void | Promise<void> }>)>;
}
declare const COUNTIES_URL: string;
