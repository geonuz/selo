export interface Plural {
  zero?: string
  one: string
  few?: string
  many?: string
  other: string
}

export type MessageValue = string | Plural
export interface MessageTree {
  [key: string]: MessageValue | MessageTree
}

export type Catalogue<T> = {
  [K in keyof T]: T[K] extends string ? string : T[K] extends Plural ? Plural : Catalogue<T[K]>
}

export type MessageKey<T, Prefix extends string = ''> = {
  [K in keyof T & string]: T[K] extends string | Plural ? `${Prefix}${K}` : MessageKey<T[K], `${Prefix}${K}.`>
}[keyof T & string]

export type Vars = Record<string, string | number>
