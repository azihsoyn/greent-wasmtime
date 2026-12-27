type R = { id: number; d: string }; type Key<T, V> = { [K in keyof T]-?: T[K] extends V ? K : never }[keyof T]; const k: Key<R, number> = "id"; console.log(k.length);
