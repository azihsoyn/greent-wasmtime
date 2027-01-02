package main
import ("fmt";"os";"strconv";"sync";"time")
type Shard struct{ lock sync.Mutex; m map[int32]float64; ints [1024]int32; n float64 }
func work(mode string, s []*Shard, n int, x int32) int {
 step := func(x int32) int32 { return x*1103515245 + 12345 }
 switch mode {
 case "rand": for i := 0; i < n; i++ { x = step(x); s[(uint32(x)>>8)&63].n++ }
 case "lock": for i := 0; i < n; i++ { x = step(x); t := s[(uint32(x)>>8)&63]; t.lock.Lock(); t.n++; t.lock.Unlock() }
 case "get": r := 0; for i := 0; i < n; i++ { x = step(x); k := int32(uint32(x)>>8) & 0xffff; if s[k&63].m[k] > 0 { r++ } }; return r
 case "map": for i := 0; i < n; i++ { x = step(x); k := int32(uint32(x)>>8) & 0xffff; s[k&63].m[k]++ }
 case "array": for i := 0; i < n; i++ { x = step(x); k := int32(uint32(x)>>8) & 0xffff; t := s[k&63]; t.lock.Lock(); t.ints[k>>6]++; t.lock.Unlock() }
 default: for i := 0; i < n; i++ { x = step(x); k := int32(uint32(x)>>8) & 0xffff; t := s[k&63]; t.lock.Lock(); t.m[k]++; t.lock.Unlock() }
 }
 return n
}
func main() {
 mode := os.Args[1]; n, _ := strconv.Atoi(os.Args[2]); th := 1; if len(os.Args) > 3 { th, _ = strconv.Atoi(os.Args[3]) }
 s := []*Shard{}; for i := 0; i < 64; i++ { s = append(s, &Shard{m: map[int32]float64{}}) }
 for k := int32(0); k < 65536; k++ { s[k&63].m[k] = 1 }
 t := time.Now(); var w sync.WaitGroup; r := make([]int, th)
 for i := 0; i < th; i++ { w.Add(1); go func() { r[i] = work(mode, s, n/th, int32(i+1)); w.Done() }() }
 w.Wait(); sum := 0; for _, v := range r { sum += v }
 fmt.Printf("%s %.2f ns each, sum %d\n", mode, float64(time.Since(t).Nanoseconds())/float64(n), sum)
}
