import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

/** Joins class names; a later one wins over an earlier one it conflicts with. */
export const cn = (...c: ClassValue[]) => twMerge(clsx(c));
