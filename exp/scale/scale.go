package main

import ("fmt"; "os"; "strconv"; "sync"; "time")

type Report struct{ worst float64; over int; sum float64 }
type Clock struct{ last time.Time; worst float64; over int }
func clock() *Clock { return &Clock{last: time.Now()} }
func (c *Clock) tick() {
	now := time.Now(); gap := float64(now.Sub(c.last).Nanoseconds()) / 1e6
	if gap > c.worst { c.worst = gap }
	if gap > 1 { c.over++ }
	c.last = now
}
func compute(from, to, step int) Report {
	c := clock(); sum := 0.0
	for i := from; i < to; i += step {
		n := int32(i); k := int32(0)
		for j := 0; j < 2000; j++ { n = n*1103515245 + 12345; if n&4 != 0 { k++ } else { k ^= int32(uint32(n) >> 28) } }
		sum += float64(k)
		if i&255 == from { c.tick() }
	}
	return Report{c.worst, c.over, sum}
}
type Tree struct{ left, right *Tree }
func mk(d int) *Tree { if d == 0 { return &Tree{} }; return &Tree{mk(d - 1), mk(d - 1)} }
func count(t *Tree) int { if t.left == nil { return 1 }; return 1 + count(t.left) + count(t.right) }
func trees(n int) Report {
	c := clock(); sum := 0
	for i := 0; i < n; i++ { sum += count(mk(8)); c.tick() }
	return Report{c.worst, c.over, float64(sum)}
}
type Item struct{ id, value float64; next *Item }
func list(n int) *Item { var l *Item; for j := 0; j < n; j++ { l = &Item{float64(j), float64(j), l} }; return l }
func live(kept []*Item, n, seed int) Report {
	c := clock(); sum := 0.0; at := seed
	for i := 0; i < n; i++ {
		for k := 0; k < 100; k++ { sum += list(10).value }
		if i%10 == 0 { at = (at*1103 + 12345) % len(kept); kept[at] = list(100) }
		c.tick()
	}
	return Report{c.worst, c.over, sum}
}
type Shard struct{ lock sync.Mutex; m map[int32]float64 }
func shared(shards []*Shard, n, seed int) Report {
	c := clock(); x := int32(seed)
	for i := 0; i < n; i++ {
		x = x*1103515245 + 12345
		key := int32(uint32(x)>>8) & 0xffff; s := shards[key&63]
		s.lock.Lock(); s.m[key]++; s.lock.Unlock()
		if i&255 == 0 { c.tick() }
	}
	return Report{c.worst, c.over, float64(n)}
}
func main() {
	mode := os.Args[1]; threads, _ := strconv.Atoi(os.Args[2]); scale, _ := strconv.Atoi(os.Args[3])
	var kept []*Item; var shards []*Shard
	if mode == "live" { for i := 0; i < 20000; i++ { kept = append(kept, list(100)) } }
	if mode == "map" { for i := 0; i < 64; i++ { shards = append(shards, &Shard{m: map[int32]float64{}}) } }
	start := time.Now(); done := make([]Report, threads); var wg, senders sync.WaitGroup
	ch := make(chan *Item, 256)
	for t := 0; t < threads; t++ {
		if mode == "pipe" {
			senders.Add(1)
			go func() { defer senders.Done(); for i := 0; i < 400000*scale/threads; i++ { ch <- &Item{float64(i), 1, nil} } }()
		}
		wg.Add(1)
		go func() {
			defer wg.Done()
			switch mode {
			case "compute": done[t] = compute(t, 256000*scale, threads)
			case "trees": done[t] = trees(48000 * scale / threads)
			case "live": done[t] = live(kept, 24000*scale/threads, t+1)
			case "map": done[t] = shared(shards, 8000000*scale/threads, t+1)
			case "pipe": c := clock(); sum := 0.0; for m := range ch { sum += m.value; c.tick() }; done[t] = Report{c.worst, c.over, sum}
			}
		}()
	}
	if mode == "pipe" { senders.Wait(); close(ch) }
	wg.Wait(); ms := float64(time.Since(start).Nanoseconds()) / 1e6
	var r Report
	for _, d := range done { r.worst = max(r.worst, d.worst); r.over += d.over; r.sum += d.sum }
	fmt.Printf("ms %.1f worst %.3f over %d sum %.0f\n", ms, r.worst, r.over, r.sum)
}
