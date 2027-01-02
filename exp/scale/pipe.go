package main
import ("fmt";"os";"strconv";"sync";"time")
type Item struct{ value float64 }
func main() {
 mode := os.Args[1]; n, _ := strconv.Atoi(os.Args[2]); pairs := 1; if len(os.Args) > 3 { pairs, _ = strconv.Atoi(os.Args[3]) }
 t := time.Now(); sum := 0.0
 switch mode {
 case "same": ch := make(chan *Item, 256); for i := 0; i < n; i += 128 { for j := 0; j < 128; j++ { ch <- &Item{float64(j)} }; for j := 0; j < 128; j++ { sum += (<-ch).value } }
 case "ping": a, b := make(chan *Item), make(chan *Item); go func() { for m := range a { b <- m } }(); for i := 0; i < n; i++ { a <- &Item{float64(i)}; sum += (<-b).value }
 default: ch := make(chan *Item, 256); var s, r sync.WaitGroup; var mu sync.Mutex
  for p := 0; p < pairs; p++ { s.Add(1); r.Add(1); go func() { for i := 0; i < n/pairs; i++ { ch <- &Item{float64(i)} }; s.Done() }(); go func() { x := 0.0; for m := range ch { x += m.value }; mu.Lock(); sum += x; mu.Unlock(); r.Done() }() }
  s.Wait(); close(ch); r.Wait()
 }
 fmt.Printf("%s %.1f ns each, sum %.0f\n", mode, float64(time.Since(t).Nanoseconds())/float64(n), sum)
}
